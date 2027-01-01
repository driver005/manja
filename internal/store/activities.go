package store

import (
	"context"
	"database/sql"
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

func (s *Store) ListRecentImportActivities(ctx context.Context, workspaceID string, limit int) ([]Activity, error) {
	return s.ListRecentImportActivitiesByType(ctx, workspaceID, "", limit)
}

func (s *Store) ListRecentImportActivitiesByType(ctx context.Context, workspaceID, entityType string, limit int) ([]Activity, error) {
	if limit <= 0 { limit = 10 }
	types := []string{"companies_imported","people_imported","opportunities_imported"}
	switch entityType {
	case "company":
		types = []string{"companies_imported"}
	case "person":
		types = []string{"people_imported"}
	case "opportunity":
		types = []string{"opportunities_imported"}
	}
	rows, err := s.pool.Query(ctx, `
		SELECT a.id::text, a.type, a.summary, COALESCE(u.name, 'System'), a.created_at
		FROM activities a LEFT JOIN users u ON u.id = a.actor_id
		WHERE a.workspace_id = $1 AND a.type = ANY($2)
		ORDER BY a.created_at DESC LIMIT $3`, workspaceID, types, limit)
	if err != nil { return nil, fmt.Errorf("list import activities: %w", err) }
	defer rows.Close()
	out := make([]Activity, 0)
	for rows.Next() {
		var a Activity
		if err := rows.Scan(&a.ID, &a.Type, &a.Summary, &a.ActorName, &a.CreatedAt); err != nil { return nil, err }
		out = append(out, a)
	}
	return out, rows.Err()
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

type NoteFilter struct {
	CompanyID     string
	PersonID      string
	OpportunityID string
	Search        string
	Limit         int
	Offset        int
}

const noteSelect = `
	SELECT n.id::text, n.body, COALESCE(n.author_id::text, ''), COALESCE(u.name, 'System'),
	       n.company_id::text, n.person_id::text, n.opportunity_id::text, n.created_at
	FROM notes n LEFT JOIN users u ON u.id = n.author_id
	WHERE n.workspace_id = $1`

func (s *Store) ListNotesPaginated(ctx context.Context, workspaceID string, filter NoteFilter) ([]Note, int, error) {
	query := noteSelect
	args := []any{workspaceID}
	conditions := []string{}

	if filter.CompanyID != "" {
		args = append(args, filter.CompanyID)
		conditions = append(conditions, fmt.Sprintf("n.company_id = $%d", len(args)))
	}
	if filter.PersonID != "" {
		args = append(args, filter.PersonID)
		conditions = append(conditions, fmt.Sprintf("n.person_id = $%d", len(args)))
	}
	if filter.OpportunityID != "" {
		args = append(args, filter.OpportunityID)
		conditions = append(conditions, fmt.Sprintf("n.opportunity_id = $%d", len(args)))
	}
	if search := strings.TrimSpace(filter.Search); search != "" {
		args = append(args, "%"+search+"%")
		p := fmt.Sprintf("$%d", len(args))
		conditions = append(conditions, fmt.Sprintf("n.body ILIKE %s", p))
	}

	if len(conditions) > 0 {
		query += " AND " + strings.Join(conditions, " AND ")
	}

	countQuery := "SELECT COUNT(*) FROM (" + query + ") sub"
	var total int
	err := s.pool.QueryRow(ctx, countQuery, args...).Scan(&total)
	if err != nil {
		return nil, 0, fmt.Errorf("count notes: %w", err)
	}

	query += ` ORDER BY n.created_at DESC`
	if filter.Limit > 0 {
		args = append(args, filter.Limit)
		query += fmt.Sprintf(` LIMIT $%d`, len(args))
	}
	if filter.Offset > 0 {
		args = append(args, filter.Offset)
		query += fmt.Sprintf(` OFFSET $%d`, len(args))
	}

	rows, err := s.pool.Query(ctx, query, args...)
	if err != nil {
		return nil, 0, fmt.Errorf("list notes: %w", err)
	}
	defer rows.Close()

	notes := make([]Note, 0)
	for rows.Next() {
		var n Note
		var personID sql.NullString
		var companyID sql.NullString
		var opportunityID sql.NullString
		if err := rows.Scan(&n.ID, &n.Body, &n.AuthorID, &n.AuthorName,
			&companyID, &personID, &opportunityID, &n.CreatedAt); err != nil {
			return nil, 0, err
		}
		if companyID.Valid {
			n.CompanyID = companyID.String
		}
		if personID.Valid {
			n.PersonID = personID.String
		}
		if opportunityID.Valid {
			n.OpportunityID = opportunityID.String
		}
		notes = append(notes, n)
	}
	return notes, total, rows.Err()
}

func (s *Store) GetNoteByID(ctx context.Context, workspaceID, id string) (Note, error) {
	var n Note
	var companyID, personID, opportunityID sql.NullString
	err := s.pool.QueryRow(ctx, noteSelect+` AND n.id = $2`, workspaceID, id).Scan(
		&n.ID, &n.Body, &n.AuthorID, &n.AuthorName,
		&companyID, &personID, &opportunityID, &n.CreatedAt)
	if err == nil {
		if companyID.Valid {
			n.CompanyID = companyID.String
		}
		if personID.Valid {
			n.PersonID = personID.String
		}
		if opportunityID.Valid {
			n.OpportunityID = opportunityID.String
		}
	}
	if errors.Is(err, pgx.ErrNoRows) {
		return Note{}, ErrNotFound
	}
	if err != nil {
		return Note{}, fmt.Errorf("get note: %w", err)
	}
	return n, nil
}

func (s *Store) UpdateNote(ctx context.Context, workspaceID, actorID, id string, fields map[string]any) (Note, error) {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return Note{}, err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	body, ok := fields["body"].(string)
	if !ok || strings.TrimSpace(body) == "" {
		return Note{}, fmt.Errorf("%w: body is required", errors.New("invalid input"))
	}
	if len([]rune(body)) > 10000 {
		return Note{}, fmt.Errorf("%w: body is too long", errors.New("invalid input"))
	}

	var note Note
	var personID, companyID, opportunityID sql.NullString
	err = tx.QueryRow(ctx, `
		UPDATE notes
		SET body = $3
		WHERE id = $1 AND workspace_id = $2
		RETURNING id::text, body, COALESCE(author_id::text, ''),
		       company_id::text, person_id::text, opportunity_id::text, created_at`, id, workspaceID, body).Scan(
		&note.ID, &note.Body, &note.AuthorID,
		&companyID, &personID, &opportunityID, &note.CreatedAt)
	if err == nil {
		if companyID.Valid {
			note.CompanyID = companyID.String
		}
		if personID.Valid {
			note.PersonID = personID.String
		}
		if opportunityID.Valid {
			note.OpportunityID = opportunityID.String
		}
		// Get author name
		if note.AuthorID != "" {
			var name string
			if qerr := tx.QueryRow(ctx, `SELECT COALESCE(name, 'System') FROM users WHERE id = $1`, note.AuthorID).Scan(&name); qerr == nil {
				note.AuthorName = name
			}
		} else {
			note.AuthorName = "System"
		}
	}
	if errors.Is(err, pgx.ErrNoRows) {
		return Note{}, ErrNotFound
	}
	if err != nil {
		return Note{}, fmt.Errorf("update note: %w", err)
	}

	if err := enqueueEvent(ctx, tx, workspaceID, actorID, "note.updated", "note", id, map[string]any{"body": body}); err != nil {
		return Note{}, err
	}
	if err := tx.Commit(ctx); err != nil {
		return Note{}, err
	}
	return note, nil
}

func (s *Store) DeleteNote(ctx context.Context, workspaceID, actorID, id string) error {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	var body string
	var companyID, personID, opportunityID string
	err = tx.QueryRow(ctx, `
		SELECT body, COALESCE(company_id::text, ''), COALESCE(person_id::text, ''), COALESCE(opportunity_id::text, '')
		FROM notes WHERE id = $1 AND workspace_id = $2 FOR UPDATE`, id, workspaceID).
		Scan(&body, &companyID, &personID, &opportunityID)
	if errors.Is(err, pgx.ErrNoRows) {
		return ErrNotFound
	}
	if err != nil {
		return fmt.Errorf("load note: %w", err)
	}

	tag, err := tx.Exec(ctx, `DELETE FROM notes WHERE id = $1 AND workspace_id = $2`, id, workspaceID)
	if err != nil {
		return fmt.Errorf("delete note: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}

	if err := logActivity(ctx, tx, workspaceID, actorID, "note_deleted", "deleted a note", companyID, personID, opportunityID); err != nil {
		return err
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, "note.deleted", "note", id, map[string]any{"body": body}); err != nil {
		return err
	}
	return tx.Commit(ctx)
}

func parseRecordKind(raw string) (string, bool) {
	switch strings.ToLower(strings.TrimSpace(raw)) {
	case "company", "companies":
		return "company", true
	case "person", "people":
		return "person", true
	case "opportunity", "opportunities":
		return "opportunity", true
	default:
		return "", false
	}
}

type TaskFilterExtended struct {
	Status      string
	Search      string
	RelatedType string
	RelatedID   string
	Limit       int
	Offset      int
}

func (s *Store) ListTasksPaginated(ctx context.Context, workspaceID string, filter TaskFilterExtended) ([]Task, int, error) {
	query := taskSelect + ` WHERE t.workspace_id = $1`
	args := []any{workspaceID}
	if filter.Status == "open" || filter.Status == "done" {
		args = append(args, filter.Status)
		query += fmt.Sprintf(` AND t.status = $%d`, len(args))
	}
	if filter.RelatedType != "" && filter.RelatedID != "" {
		column, err := relationColumn(filter.RelatedType)
		if err != nil {
			return nil, 0, err
		}
		args = append(args, filter.RelatedID)
		query += fmt.Sprintf(` AND t.%s = $%d`, column, len(args))
	}
	if search := strings.TrimSpace(filter.Search); search != "" {
		args = append(args, "%"+search+"%")
		p := fmt.Sprintf("$%d", len(args))
		query += fmt.Sprintf(` AND (t.title ILIKE %s OR t.description ILIKE %s)`, p, p)
	}

	countQuery := "SELECT COUNT(*) FROM (" + query + ") sub"
	var total int
	err := s.pool.QueryRow(ctx, countQuery, args...).Scan(&total)
	if err != nil {
		return nil, 0, fmt.Errorf("count tasks: %w", err)
	}

	query += ` ORDER BY CASE WHEN t.status = 'open' THEN 0 ELSE 1 END,
		CASE WHEN t.status = 'open' THEN t.due_date END ASC NULLS LAST,
		t.completed_at DESC NULLS LAST, t.created_at DESC`
	if filter.Limit > 0 {
		args = append(args, filter.Limit)
		query += fmt.Sprintf(` LIMIT $%d`, len(args))
	}
	if filter.Offset > 0 {
		args = append(args, filter.Offset)
		query += fmt.Sprintf(` OFFSET $%d`, len(args))
	}

	rows, err := s.pool.Query(ctx, query, args...)
	if err != nil {
		return nil, 0, fmt.Errorf("list tasks: %w", err)
	}
	defer rows.Close()
	tasks := make([]Task, 0)
	for rows.Next() {
		task, err := scanTask(rows)
		if err != nil {
			return nil, 0, err
		}
		tasks = append(tasks, task)
	}
	return tasks, total, rows.Err()
}

func (s *Store) GetTaskByID(ctx context.Context, workspaceID, id string) (Task, error) {
	var t Task
	err := s.pool.QueryRow(ctx, taskSelect+` WHERE t.workspace_id = $1 AND t.id = $2`,
		workspaceID, id).Scan(
		&t.ID, &t.Title, &t.Description, &t.Status, &t.DueDate,
		&t.AssigneeID, &t.AssigneeName, &t.RelatedType, &t.RelatedID, &t.RelatedName,
		&t.CreatedAt, &t.CompletedAt)
	if errors.Is(err, pgx.ErrNoRows) {
		return Task{}, ErrNotFound
	}
	if err != nil {
		return Task{}, fmt.Errorf("get task: %w", err)
	}
	return t, nil
}

func (s *Store) UpdateTask(ctx context.Context, workspaceID, actorID, id string, fields map[string]any) (Task, error) {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return Task{}, err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	var current Task
	err = tx.QueryRow(ctx, `SELECT t.id::text, t.title, t.description, t.status, t.due_date,
		COALESCE(t.assignee_id::text, ''), COALESCE(u.name, ''),
		CASE WHEN t.company_id IS NOT NULL THEN 'company' WHEN t.person_id IS NOT NULL THEN 'person' WHEN t.opportunity_id IS NOT NULL THEN 'opportunity' ELSE '' END,
		COALESCE(t.company_id::text, t.person_id::text, t.opportunity_id::text, ''),
		COALESCE(c.name, NULLIF(TRIM(p.first_name || ' ' || p.last_name), ''), o.name, ''),
		t.created_at, t.completed_at
		FROM tasks t
		LEFT JOIN users u ON u.id = t.assignee_id
		LEFT JOIN companies c ON c.id = t.company_id
		LEFT JOIN people p ON p.id = t.person_id
		LEFT JOIN opportunities o ON o.id = t.opportunity_id
		WHERE t.workspace_id = $1 AND t.id = $2 FOR UPDATE OF t`,
		workspaceID, id).Scan(
		&current.ID, &current.Title, &current.Description, &current.Status, &current.DueDate,
		&current.AssigneeID, &current.AssigneeName, &current.RelatedType, &current.RelatedID, &current.RelatedName,
		&current.CreatedAt, &current.CompletedAt)
	if errors.Is(err, pgx.ErrNoRows) {
		return Task{}, ErrNotFound
	}
	if err != nil {
		return Task{}, fmt.Errorf("load task: %w", err)
	}

	title := current.Title
	if v, ok := fields["title"]; ok {
		text, ok := v.(string)
		if !ok || strings.TrimSpace(text) == "" {
			return Task{}, fmt.Errorf("%w: title is required", errors.New("invalid input"))
		}
		if len([]rune(text)) > 200 {
			return Task{}, fmt.Errorf("%w: title is too long", errors.New("invalid input"))
		}
		title = strings.TrimSpace(text)
	}

	description := current.Description
	if v, ok := fields["description"]; ok {
		if v != nil {
			text, ok := v.(string)
			if !ok {
				return Task{}, fmt.Errorf("%w: description must be a string", errors.New("invalid input"))
			}
			if len([]rune(text)) > 2000 {
				return Task{}, fmt.Errorf("%w: description is too long", errors.New("invalid input"))
			}
			description = strings.TrimSpace(text)
		} else {
			description = ""
		}
	}

	dueDate := current.DueDate
	if v, ok := fields["due_date"]; ok {
		if v == nil {
			dueDate = nil
		} else {
			text, ok := v.(string)
			if !ok {
				return Task{}, fmt.Errorf("%w: due_date must be a string", errors.New("invalid input"))
			}
			text = strings.TrimSpace(text)
			if text == "" {
				dueDate = nil
			} else {
				parsed, err := time.Parse("2006-01-02", text)
				if err != nil {
					return Task{}, fmt.Errorf("%w: due_date must be formatted YYYY-MM-DD", errors.New("invalid input"))
				}
				date := time.Date(parsed.Year(), parsed.Month(), parsed.Day(), 0, 0, 0, 0, time.UTC)
				dueDate = &date
			}
		}
	}

	var completedAt *time.Time
	if v, ok := fields["completed"]; ok {
		completed, ok := v.(bool)
		if !ok {
			return Task{}, fmt.Errorf("%w: completed must be a boolean", errors.New("invalid input"))
		}
		if completed && current.Status != "done" {
			now := time.Now().UTC()
			completedAt = &now
		} else if !completed && current.Status == "done" {
			completedAt = nil
		} else {
			completedAt = current.CompletedAt
		}
	} else {
		completedAt = current.CompletedAt
	}

	status := current.Status
	if completedAt != nil {
		status = "done"
	} else {
		status = "open"
	}

	var companyID, personID, opportunityID string
	if v, ok := fields["related_type"]; ok && v != nil {
		if v2, ok := fields["related_id"]; ok && v2 != nil {
			rt := strings.ToLower(strings.TrimSpace(v.(string)))
			rid := strings.TrimSpace(v2.(string))
			if rt != "" && rid != "" {
				if _, ok := parseRecordKind(rt); !ok {
					return Task{}, fmt.Errorf("%w: related_type must be company, person, or opportunity", errors.New("invalid input"))
				}
				var err error
				companyID, personID, opportunityID, err = relationTargets(ctx, tx, workspaceID, rt, rid)
				if err != nil {
					return Task{}, err
				}
			}
		}
	} else if v, ok := fields["related_id"]; ok && v != nil {
		if v2, ok := fields["related_type"]; ok && v2 != nil {
			rt := strings.ToLower(strings.TrimSpace(v2.(string)))
			rid := strings.TrimSpace(v.(string))
			if rt != "" && rid != "" {
				if _, ok := parseRecordKind(rt); !ok {
					return Task{}, fmt.Errorf("%w: related_type must be company, person, or opportunity", errors.New("invalid input"))
				}
				var err error
				companyID, personID, opportunityID, err = relationTargets(ctx, tx, workspaceID, rt, rid)
				if err != nil {
					return Task{}, err
				}
			}
		}
	}

	var updated Task
	err = tx.QueryRow(ctx, `
		UPDATE tasks
		SET title = $3, description = $4, due_date = $5, status = $6, completed_at = $7,
		    company_id = $8, person_id = $9, opportunity_id = $10
		WHERE id = $1 AND workspace_id = $2
		RETURNING id::text, title, description, status, due_date,
		       COALESCE(assignee_id::text, ''),
		       CASE
		         WHEN company_id IS NOT NULL THEN 'company'
		         WHEN person_id IS NOT NULL THEN 'person'
		         WHEN opportunity_id IS NOT NULL THEN 'opportunity'
		         ELSE ''
		       END,
		       COALESCE(company_id::text, person_id::text, opportunity_id::text, ''),
		       created_at, completed_at`,
		id, workspaceID, title, description, dueDate, status, completedAt,
		nullableID(companyID), nullableID(personID), nullableID(opportunityID)).
		Scan(&updated.ID, &updated.Title, &updated.Description, &updated.Status, &updated.DueDate,
			&updated.AssigneeID, &updated.RelatedType, &updated.RelatedID,
			&updated.CreatedAt, &updated.CompletedAt)
	if err != nil {
		return Task{}, fmt.Errorf("update task: %w", err)
	}
	updated.CompletedAt = completedAt
	updated.DueDate = dueDate

	eventName := "task.updated"
	payload := map[string]any{"title": title}
	if fields["completed"] != nil {
		if v, _ := fields["completed"].(bool); v {
			eventName = "task.completed"
		} else {
			eventName = "task.reopened"
		}
		payload["status"] = status
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, eventName, "task", id, payload); err != nil {
		return Task{}, err
	}
	if err := tx.Commit(ctx); err != nil {
		return Task{}, err
	}
	return updated, nil
}

func (s *Store) DeleteTaskByID(ctx context.Context, workspaceID, actorID, id string) error {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	var title, companyID, personID, opportunityID string
	err = tx.QueryRow(ctx, `
		SELECT title, COALESCE(company_id::text, ''), COALESCE(person_id::text, ''), COALESCE(opportunity_id::text, '')
		FROM tasks WHERE id = $1 AND workspace_id = $2 FOR UPDATE`, id, workspaceID).
		Scan(&title, &companyID, &personID, &opportunityID)
	if errors.Is(err, pgx.ErrNoRows) {
		return ErrNotFound
	}
	if err != nil {
		return fmt.Errorf("load task: %w", err)
	}

	tag, err := tx.Exec(ctx, `DELETE FROM tasks WHERE id = $1 AND workspace_id = $2`, id, workspaceID)
	if err != nil {
		return fmt.Errorf("delete task: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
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
