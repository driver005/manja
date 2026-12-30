package store

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
)

func (s *Store) CreateNote(ctx context.Context, workspaceID, actorID, relationType, relationID, body string) (string, error) {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return "", err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	companyID, personID, opportunityID, err := relationTargets(ctx, tx, workspaceID, relationType, relationID)
	if err != nil {
		return "", err
	}
	var id string
	err = tx.QueryRow(ctx, `
		INSERT INTO notes (workspace_id, author_id, body, company_id, person_id, opportunity_id)
		VALUES ($1, $2, $3, $4, $5, $6)
		RETURNING id::text`,
		workspaceID, actorID, body, nullableID(companyID), nullableID(personID), nullableID(opportunityID),
	).Scan(&id)
	if err != nil {
		return "", fmt.Errorf("create note: %w", err)
	}
	if err := logActivity(ctx, tx, workspaceID, actorID, "note_added", "added a note", companyID, personID, opportunityID); err != nil {
		return "", err
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, "note.added", "note", id, map[string]any{
		"opportunity_id": opportunityID, "company_id": companyID, "person_id": personID, "body": body,
	}); err != nil {
		return "", err
	}
	if err := tx.Commit(ctx); err != nil {
		return "", err
	}
	return id, nil
}

func (s *Store) ListNotes(ctx context.Context, workspaceID, relationType, relationID string) ([]Note, error) {
	column, err := relationColumn(relationType)
	if err != nil {
		return nil, err
	}
	rows, err := s.pool.Query(ctx, `
		SELECT n.id::text, n.body, COALESCE(n.author_id::text, ''), COALESCE(u.name, 'System'), n.created_at
		FROM notes n LEFT JOIN users u ON u.id = n.author_id
		WHERE n.workspace_id = $1 AND n.`+column+` = $2
		ORDER BY n.created_at DESC`, workspaceID, relationID)
	if err != nil {
		return nil, fmt.Errorf("list notes: %w", err)
	}
	defer rows.Close()

	notes := make([]Note, 0)
	for rows.Next() {
		var n Note
		if err := rows.Scan(&n.ID, &n.Body, &n.AuthorID, &n.AuthorName, &n.CreatedAt); err != nil {
			return nil, err
		}
		notes = append(notes, n)
	}
	return notes, rows.Err()
}

func (s *Store) ListActivities(ctx context.Context, workspaceID, relationType, relationID string, limit int) ([]Activity, error) {
	if limit <= 0 {
		limit = 10
	}
	query := `
		SELECT a.id::text, a.type, a.summary, COALESCE(u.name, 'System'), a.created_at
		FROM activities a LEFT JOIN users u ON u.id = a.actor_id
		WHERE a.workspace_id = $1`
	args := []any{workspaceID}
	if relationType != "" {
		column, err := relationColumn(relationType)
		if err != nil {
			return nil, err
		}
		args = append(args, relationID)
		query += fmt.Sprintf(` AND a.%s = $%d`, column, len(args))
	}
	args = append(args, limit)
	query += fmt.Sprintf(` ORDER BY a.created_at DESC LIMIT $%d`, len(args))

	rows, err := s.pool.Query(ctx, query, args...)
	if err != nil {
		return nil, fmt.Errorf("list activities: %w", err)
	}
	defer rows.Close()

	activities := make([]Activity, 0)
	for rows.Next() {
		var a Activity
		if err := rows.Scan(&a.ID, &a.Type, &a.Summary, &a.ActorName, &a.CreatedAt); err != nil {
			return nil, err
		}
		activities = append(activities, a)
	}
	return activities, rows.Err()
}

type TaskInput struct {
	Title       string
	Description string
	DueDate     *time.Time
	RelatedType string
	RelatedID   string
}

type TaskFilter struct {
	Status string
	Search string
}

type TaskCounts struct {
	Open    int
	Done    int
	Overdue int
}

const taskSelect = `
	SELECT t.id::text, t.title, t.description, t.status, t.due_date,
	       COALESCE(t.assignee_id::text, ''), COALESCE(u.name, ''),
	       CASE
	         WHEN t.company_id IS NOT NULL THEN 'company'
	         WHEN t.person_id IS NOT NULL THEN 'person'
	         WHEN t.opportunity_id IS NOT NULL THEN 'opportunity'
	         ELSE ''
	       END,
	       COALESCE(t.company_id::text, t.person_id::text, t.opportunity_id::text, ''),
	       COALESCE(c.name, NULLIF(TRIM(p.first_name || ' ' || p.last_name), ''), o.name, ''),
	       t.created_at, t.completed_at
	FROM tasks t
	LEFT JOIN users u ON u.id = t.assignee_id
	LEFT JOIN companies c ON c.id = t.company_id
	LEFT JOIN people p ON p.id = t.person_id
	LEFT JOIN opportunities o ON o.id = t.opportunity_id`

func scanTask(row rowScanner) (Task, error) {
	var t Task
	err := row.Scan(
		&t.ID, &t.Title, &t.Description, &t.Status, &t.DueDate,
		&t.AssigneeID, &t.AssigneeName, &t.RelatedType, &t.RelatedID, &t.RelatedName,
		&t.CreatedAt, &t.CompletedAt,
	)
	return t, err
}

func (s *Store) ListTasks(ctx context.Context, workspaceID string, filter TaskFilter) ([]Task, TaskCounts, error) {
	query := taskSelect + ` WHERE t.workspace_id = $1`
	args := []any{workspaceID}
	switch filter.Status {
	case "open", "done":
		args = append(args, filter.Status)
		query += fmt.Sprintf(` AND t.status = $%d`, len(args))
	}
	if search := strings.TrimSpace(filter.Search); search != "" {
		args = append(args, "%"+search+"%")
		p := fmt.Sprintf("$%d", len(args))
		query += fmt.Sprintf(` AND (t.title ILIKE %s OR t.description ILIKE %s)`, p, p)
	}
	query += ` ORDER BY CASE WHEN t.status = 'open' THEN 0 ELSE 1 END,
		CASE WHEN t.status = 'open' THEN t.due_date END ASC NULLS LAST,
		t.completed_at DESC NULLS LAST, t.created_at DESC`

	rows, err := s.pool.Query(ctx, query, args...)
	if err != nil {
		return nil, TaskCounts{}, fmt.Errorf("list tasks: %w", err)
	}
	defer rows.Close()
	tasks := make([]Task, 0)
	for rows.Next() {
		task, err := scanTask(rows)
		if err != nil {
			return nil, TaskCounts{}, err
		}
		tasks = append(tasks, task)
	}
	if err := rows.Err(); err != nil {
		return nil, TaskCounts{}, err
	}

	var counts TaskCounts
	err = s.pool.QueryRow(ctx, `
		SELECT COUNT(*) FILTER (WHERE status = 'open')::int,
		       COUNT(*) FILTER (WHERE status = 'done')::int,
		       COUNT(*) FILTER (WHERE status = 'open' AND due_date < CURRENT_DATE)::int
		FROM tasks WHERE workspace_id = $1`, workspaceID,
	).Scan(&counts.Open, &counts.Done, &counts.Overdue)
	if err != nil {
		return nil, TaskCounts{}, fmt.Errorf("count tasks: %w", err)
	}
	return tasks, counts, nil
}

func (s *Store) CreateTask(ctx context.Context, workspaceID, actorID string, in TaskInput) (string, error) {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return "", err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	var companyID, personID, opportunityID string
	if in.RelatedType != "" || in.RelatedID != "" {
		companyID, personID, opportunityID, err = relationTargets(ctx, tx, workspaceID, in.RelatedType, in.RelatedID)
		if err != nil {
			return "", err
		}
	}

	var id string
	err = tx.QueryRow(ctx, `
		INSERT INTO tasks (workspace_id, title, description, due_date, assignee_id, company_id, person_id, opportunity_id, created_by)
		VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $5)
		RETURNING id::text`,
		workspaceID, in.Title, in.Description, in.DueDate, actorID,
		nullableID(companyID), nullableID(personID), nullableID(opportunityID),
	).Scan(&id)
	if err != nil {
		return "", fmt.Errorf("create task: %w", err)
	}
	if err := logActivity(ctx, tx, workspaceID, actorID, "task_created", "created task: "+in.Title, companyID, personID, opportunityID); err != nil {
		return "", err
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, "task.created", "task", id, map[string]any{"title": in.Title, "status": "open"}); err != nil {
		return "", err
	}
	if err := tx.Commit(ctx); err != nil {
		return "", err
	}
	return id, nil
}

func (s *Store) ToggleTask(ctx context.Context, workspaceID, actorID, id string) (string, error) {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return "", err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	var title, status, companyID, personID, opportunityID string
	err = tx.QueryRow(ctx, `
		SELECT title, status, COALESCE(company_id::text, ''), COALESCE(person_id::text, ''), COALESCE(opportunity_id::text, '')
		FROM tasks WHERE id = $1 AND workspace_id = $2 FOR UPDATE`, id, workspaceID,
	).Scan(&title, &status, &companyID, &personID, &opportunityID)
	if errors.Is(err, pgx.ErrNoRows) {
		return "", ErrNotFound
	}
	if err != nil {
		return "", fmt.Errorf("load task: %w", err)
	}

	newStatus := "done"
	activityType := "task_completed"
	summary := "completed task: " + title
	if status == "done" {
		newStatus = "open"
		activityType = "task_reopened"
		summary = "reopened task: " + title
	}
	_, err = tx.Exec(ctx, `
		UPDATE tasks
		SET status = $3, completed_at = CASE WHEN $3 = 'done' THEN now() ELSE NULL END
		WHERE id = $1 AND workspace_id = $2`, id, workspaceID, newStatus)
	if err != nil {
		return "", fmt.Errorf("toggle task: %w", err)
	}
	if err := logActivity(ctx, tx, workspaceID, actorID, activityType, summary, companyID, personID, opportunityID); err != nil {
		return "", err
	}
	eventName := "task.completed"
	if newStatus == "open" {
		eventName = "task.reopened"
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, eventName, "task", id, map[string]any{"title": title, "status": newStatus}); err != nil {
		return "", err
	}
	if err := tx.Commit(ctx); err != nil {
		return "", err
	}
	return newStatus, nil
}

func (s *Store) DeleteTask(ctx context.Context, workspaceID, actorID, id string) error {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	var title, companyID, personID, opportunityID string
	err = tx.QueryRow(ctx, `
		SELECT title, COALESCE(company_id::text, ''), COALESCE(person_id::text, ''), COALESCE(opportunity_id::text, '')
		FROM tasks WHERE id = $1 AND workspace_id = $2 FOR UPDATE`, id, workspaceID,
	).Scan(&title, &companyID, &personID, &opportunityID)
	if errors.Is(err, pgx.ErrNoRows) {
		return ErrNotFound
	}
	if err != nil {
		return fmt.Errorf("load task: %w", err)
	}
	if _, err := tx.Exec(ctx, `DELETE FROM tasks WHERE id = $1 AND workspace_id = $2`, id, workspaceID); err != nil {
		return fmt.Errorf("delete task: %w", err)
	}
	if err := logActivity(ctx, tx, workspaceID, actorID, "task_deleted", "deleted task: "+title, companyID, personID, opportunityID); err != nil {
		return err
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, "task.deleted", "task", id, map[string]any{"title": title}); err != nil {
		return err
	}
	return tx.Commit(ctx)
}

func (s *Store) LoadDashboard(ctx context.Context, workspaceID string) (Dashboard, error) {
	var dashboard Dashboard
	err := s.pool.QueryRow(ctx, `
		SELECT
		  COALESCE(SUM(o.amount) FILTER (WHERE NOT s.is_won AND NOT s.is_lost), 0)::float8,
		  COALESCE(SUM(o.amount) FILTER (WHERE s.is_won AND o.closed_at >= date_trunc('quarter', now())), 0)::float8,
		  (SELECT COUNT(*) FROM companies c WHERE c.workspace_id = $1 AND c.archived_at IS NULL)::int,
		  (SELECT COUNT(*) FROM people p WHERE p.workspace_id = $1 AND p.archived_at IS NULL)::int,
		  COUNT(o.id) FILTER (WHERE NOT s.is_won AND NOT s.is_lost)::int,
		  (SELECT COUNT(*) FROM tasks t WHERE t.workspace_id = $1 AND t.status = 'open')::int,
		  (SELECT COUNT(*) FROM tasks t WHERE t.workspace_id = $1 AND t.status = 'open' AND t.due_date < CURRENT_DATE)::int
		FROM opportunities o
		JOIN pipeline_stages s ON s.id = o.stage_id
		WHERE o.workspace_id = $1 AND o.archived_at IS NULL`, workspaceID,
	).Scan(
		&dashboard.Stats.OpenPipeline, &dashboard.Stats.WonThisQuarter,
		&dashboard.Stats.Companies, &dashboard.Stats.People,
		&dashboard.Stats.OpenOpportunities, &dashboard.Stats.OpenTasks, &dashboard.Stats.OverdueTasks,
	)
	if err != nil {
		return Dashboard{}, fmt.Errorf("load dashboard stats: %w", err)
	}

	if dashboard.Stages, err = s.ListStages(ctx, workspaceID); err != nil {
		return Dashboard{}, err
	}
	opportunities, err := s.ListOpportunities(ctx, workspaceID, OpportunityFilter{})
	if err != nil {
		return Dashboard{}, err
	}
	if len(opportunities) > 5 {
		opportunities = opportunities[:5]
	}
	dashboard.RecentOpps = opportunities

	if dashboard.RecentActivity, err = s.ListActivities(ctx, workspaceID, "", "", 6); err != nil {
		return Dashboard{}, err
	}
	tasks, _, err := s.ListTasks(ctx, workspaceID, TaskFilter{Status: "open"})
	if err != nil {
		return Dashboard{}, err
	}
	if len(tasks) > 5 {
		tasks = tasks[:5]
	}
	dashboard.UpcomingTasks = tasks
	return dashboard, nil
}
