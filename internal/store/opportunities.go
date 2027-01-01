package store

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
)

type OpportunityInput struct {
	Name         string
	CompanyID    string
	ContactID    string
	StageID      string
	Amount       float64
	Currency     string
	CloseDate    *time.Time
	Description  string
	CustomFields map[string]any
}

type OpportunityFilter struct {
	Search        string
	CompanyID     string
	ContactID     string
	StageID       string
	OwnerID       string
	Status        string
	MinAmount     *float64
	MaxAmount     *float64
	CloseDateFrom string
	CloseDateTo   string
}

const opportunityColumns = `
	o.id::text, o.name,
	COALESCE(o.company_id::text, ''), COALESCE(c.name, ''),
	COALESCE(o.contact_id::text, ''), COALESCE(NULLIF(TRIM(p.first_name || ' ' || p.last_name), ''), ''),
	o.stage_id::text, s.name, s.color, s.is_won, s.is_lost,
	COALESCE(o.owner_id::text, ''), COALESCE(u.name, ''),
	o.amount::float8, o.currency, o.close_date, o.description,
	o.created_at, o.updated_at, o.closed_at, o.custom_fields`

const opportunityFrom = `
	FROM opportunities o
	JOIN pipeline_stages s ON s.id = o.stage_id
	LEFT JOIN companies c ON c.id = o.company_id
	LEFT JOIN people p ON p.id = o.contact_id
	LEFT JOIN users u ON u.id = o.owner_id`

func scanOpportunity(row rowScanner) (Opportunity, error) {
	var o Opportunity
	var rawFields []byte
	err := row.Scan(
		&o.ID, &o.Name,
		&o.CompanyID, &o.CompanyName,
		&o.ContactID, &o.ContactName,
		&o.StageID, &o.StageName, &o.StageColor, &o.StageIsWon, &o.StageIsLost,
		&o.OwnerID, &o.OwnerName,
		&o.Amount, &o.Currency, &o.CloseDate, &o.Description,
		&o.CreatedAt, &o.UpdatedAt, &o.ClosedAt, &rawFields,
	)
	if err != nil {
		return o, err
	}
	o.CustomFields, err = decodeCustomFields(rawFields)
	return o, err
}

func (s *Store) ListOpportunities(ctx context.Context, workspaceID string, filter OpportunityFilter) ([]Opportunity, error) {
	query := `SELECT ` + opportunityColumns + opportunityFrom + `
		WHERE o.workspace_id = $1 AND o.archived_at IS NULL`
	args := []any{workspaceID}
	if filter.CompanyID != "" {
		args = append(args, filter.CompanyID)
		query += fmt.Sprintf(` AND o.company_id = $%d`, len(args))
	}
	if filter.ContactID != "" {
		args = append(args, filter.ContactID)
		query += fmt.Sprintf(` AND o.contact_id = $%d`, len(args))
	}
	if filter.StageID != "" {
		args = append(args, filter.StageID)
		query += fmt.Sprintf(` AND o.stage_id = $%d`, len(args))
	}
	if search := strings.TrimSpace(filter.Search); search != "" {
		args = append(args, "%"+search+"%")
		p := fmt.Sprintf("$%d", len(args))
		query += fmt.Sprintf(` AND (o.name ILIKE %s OR COALESCE(c.name, '') ILIKE %s OR COALESCE(p.first_name || ' ' || p.last_name, '') ILIKE %s)`, p, p, p)
	}
	switch strings.ToLower(strings.TrimSpace(filter.Status)) {
	case "open":
		query += ` AND NOT s.is_won AND NOT s.is_lost`
	case "won":
		query += ` AND s.is_won`
	case "lost":
		query += ` AND s.is_lost`
	}
	query += ` ORDER BY o.updated_at DESC, o.created_at DESC`

	rows, err := s.pool.Query(ctx, query, args...)
	if err != nil {
		return nil, fmt.Errorf("list opportunities: %w", err)
	}
	defer rows.Close()

	opportunities := make([]Opportunity, 0)
	for rows.Next() {
		opportunity, err := scanOpportunity(rows)
		if err != nil {
			return nil, err
		}
		opportunities = append(opportunities, opportunity)
	}
	return opportunities, rows.Err()
}

func (s *Store) GetOpportunity(ctx context.Context, workspaceID, id string) (Opportunity, error) {
	row := s.pool.QueryRow(ctx, `SELECT `+opportunityColumns+opportunityFrom+`
		WHERE o.id = $1 AND o.workspace_id = $2 AND o.archived_at IS NULL`, id, workspaceID)
	opportunity, err := scanOpportunity(row)
	if errors.Is(err, pgx.ErrNoRows) {
		return Opportunity{}, ErrNotFound
	}
	return opportunity, err
}

type stageInfo struct {
	ID     string
	Name   string
	IsWon  bool
	IsLost bool
}

func stageInWorkspace(ctx context.Context, q querier, workspaceID, stageID string) (stageInfo, error) {
	var stage stageInfo
	err := q.QueryRow(ctx, `
		SELECT id::text, name, is_won, is_lost
		FROM pipeline_stages WHERE id = $1 AND workspace_id = $2`, stageID, workspaceID,
	).Scan(&stage.ID, &stage.Name, &stage.IsWon, &stage.IsLost)
	if errors.Is(err, pgx.ErrNoRows) {
		return stageInfo{}, ErrNotFound
	}
	return stage, err
}

func validateOpportunityRelations(ctx context.Context, q querier, workspaceID string, in OpportunityInput) (stageInfo, error) {
	stage, err := stageInWorkspace(ctx, q, workspaceID, in.StageID)
	if err != nil {
		return stageInfo{}, err
	}
	if in.CompanyID != "" {
		if _, _, _, err := relationTargets(ctx, q, workspaceID, "company", in.CompanyID); err != nil {
			return stageInfo{}, err
		}
	}
	if in.ContactID != "" {
		if _, _, _, err := relationTargets(ctx, q, workspaceID, "person", in.ContactID); err != nil {
			return stageInfo{}, err
		}
	}
	return stage, nil
}

func (s *Store) CreateOpportunity(ctx context.Context, workspaceID, actorID string, in OpportunityInput) (string, error) {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return "", err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	stage, err := validateOpportunityRelations(ctx, tx, workspaceID, in)
	if err != nil {
		return "", err
	}
	if in.Currency == "" {
		in.Currency = "USD"
	}

	customFields, err := customFieldsParam(in.CustomFields)
	if err != nil {
		return "", err
	}
	var id string
	err = tx.QueryRow(ctx, `
		INSERT INTO opportunities (workspace_id, name, company_id, contact_id, stage_id, owner_id, amount, currency, close_date, description, custom_fields, created_by, closed_at)
		VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11::jsonb, $6, CASE WHEN $12 OR $13 THEN now() ELSE NULL END)
		RETURNING id::text`,
		workspaceID, in.Name, nullableID(in.CompanyID), nullableID(in.ContactID), in.StageID, actorID,
		in.Amount, in.Currency, in.CloseDate, in.Description, string(customFields), stage.IsWon, stage.IsLost,
	).Scan(&id)
	if err != nil {
		return "", fmt.Errorf("create opportunity: %w", err)
	}
	if err := logActivity(ctx, tx, workspaceID, actorID, "opportunity_created", "created opportunity "+in.Name, in.CompanyID, in.ContactID, id); err != nil {
		return "", err
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, "opportunity.created", "opportunity", id, map[string]any{
		"name": in.Name, "stage_id": in.StageID, "company_id": in.CompanyID, "contact_id": in.ContactID,
		"is_won": stage.IsWon, "is_lost": stage.IsLost,
	}); err != nil {
		return "", err
	}
	if err := tx.Commit(ctx); err != nil {
		return "", err
	}
	return id, nil
}

type lockedOpportunity struct {
	Name        string
	CompanyID   string
	ContactID   string
	StageID     string
	StageName   string
	StageIsWon  bool
	StageIsLost bool
}

func lockOpportunity(ctx context.Context, tx pgx.Tx, workspaceID, id string) (lockedOpportunity, error) {
	var o lockedOpportunity
	err := tx.QueryRow(ctx, `
		SELECT o.name, COALESCE(o.company_id::text, ''), COALESCE(o.contact_id::text, ''),
		       o.stage_id::text, s.name, s.is_won, s.is_lost
		FROM opportunities o JOIN pipeline_stages s ON s.id = o.stage_id
		WHERE o.id = $1 AND o.workspace_id = $2 AND o.archived_at IS NULL
		FOR UPDATE OF o`, id, workspaceID,
	).Scan(&o.Name, &o.CompanyID, &o.ContactID, &o.StageID, &o.StageName, &o.StageIsWon, &o.StageIsLost)
	if errors.Is(err, pgx.ErrNoRows) {
		return lockedOpportunity{}, ErrNotFound
	}
	return o, err
}

func (s *Store) UpdateOpportunity(ctx context.Context, workspaceID, actorID, id string, in OpportunityInput) error {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	current, err := lockOpportunity(ctx, tx, workspaceID, id)
	if err != nil {
		return err
	}
	stage, err := validateOpportunityRelations(ctx, tx, workspaceID, in)
	if err != nil {
		return err
	}
	if in.Currency == "" {
		in.Currency = "USD"
	}

	customFields, err := customFieldsParam(in.CustomFields)
	if err != nil {
		return err
	}
	_, err = tx.Exec(ctx, `
		UPDATE opportunities
		SET name = $3, company_id = $4, contact_id = $5, stage_id = $6, amount = $7, currency = $8,
		    close_date = $9, description = $10, custom_fields = $11::jsonb, updated_at = now(),
		    closed_at = CASE WHEN $12 OR $13 THEN COALESCE(closed_at, now()) ELSE NULL END
		WHERE id = $1 AND workspace_id = $2`,
		id, workspaceID, in.Name, nullableID(in.CompanyID), nullableID(in.ContactID), in.StageID,
		in.Amount, in.Currency, in.CloseDate, in.Description, string(customFields), stage.IsWon, stage.IsLost,
	)
	if err != nil {
		return fmt.Errorf("update opportunity: %w", err)
	}

	summary := "updated opportunity " + in.Name
	activityType := "opportunity_updated"
	if current.StageID != in.StageID {
		summary = fmt.Sprintf("moved opportunity %s from %s to %s", in.Name, current.StageName, stage.Name)
		activityType = "stage_changed"
	}
	if err := logActivity(ctx, tx, workspaceID, actorID, activityType, summary, in.CompanyID, in.ContactID, id); err != nil {
		return err
	}
	eventName := "opportunity.updated"
	payload := map[string]any{"name": in.Name, "stage_id": in.StageID, "is_won": stage.IsWon, "is_lost": stage.IsLost}
	if current.StageID != in.StageID {
		eventName = "opportunity.stage_changed"
		payload["from_stage_id"] = current.StageID
		payload["from_stage_name"] = current.StageName
		payload["to_stage_id"] = in.StageID
		payload["to_stage_name"] = stage.Name
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, eventName, "opportunity", id, payload); err != nil {
		return err
	}
	return tx.Commit(ctx)
}

// MoveOpportunity changes only the pipeline stage and is used by the Kanban board.
func (s *Store) MoveOpportunity(ctx context.Context, workspaceID, actorID, id, stageID string) error {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	current, err := lockOpportunity(ctx, tx, workspaceID, id)
	if err != nil {
		return err
	}
	target, err := stageInWorkspace(ctx, tx, workspaceID, stageID)
	if err != nil {
		return err
	}
	if current.StageID == target.ID {
		return tx.Commit(ctx)
	}
	_, err = tx.Exec(ctx, `
		UPDATE opportunities
		SET stage_id = $3, updated_at = now(),
		    closed_at = CASE WHEN $4 OR $5 THEN COALESCE(closed_at, now()) ELSE NULL END
		WHERE id = $1 AND workspace_id = $2`,
		id, workspaceID, target.ID, target.IsWon, target.IsLost,
	)
	if err != nil {
		return fmt.Errorf("move opportunity: %w", err)
	}
	summary := fmt.Sprintf("moved opportunity %s from %s to %s", current.Name, current.StageName, target.Name)
	if err := logActivity(ctx, tx, workspaceID, actorID, "stage_changed", summary, current.CompanyID, current.ContactID, id); err != nil {
		return err
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, "opportunity.stage_changed", "opportunity", id, map[string]any{
		"name": current.Name, "from_stage_id": current.StageID, "from_stage_name": current.StageName,
		"to_stage_id": target.ID, "to_stage_name": target.Name, "is_won": target.IsWon, "is_lost": target.IsLost,
	}); err != nil {
		return err
	}
	return tx.Commit(ctx)
}

func (s *Store) ArchiveOpportunity(ctx context.Context, workspaceID, actorID, id string) error {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	current, err := lockOpportunity(ctx, tx, workspaceID, id)
	if err != nil {
		return err
	}
	if _, err := tx.Exec(ctx, `
		UPDATE opportunities SET archived_at = now(), updated_at = now()
		WHERE id = $1 AND workspace_id = $2`, id, workspaceID); err != nil {
		return fmt.Errorf("archive opportunity: %w", err)
	}
	if err := logActivity(ctx, tx, workspaceID, actorID, "opportunity_archived", "archived opportunity "+current.Name, current.CompanyID, current.ContactID, id); err != nil {
		return err
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, "opportunity.archived", "opportunity", id, map[string]any{"name": current.Name}); err != nil {
		return err
	}
	return tx.Commit(ctx)
}

func (s *Store) ListPersonOptions(ctx context.Context, workspaceID string) ([]Option, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT id::text, TRIM(first_name || ' ' || last_name)
		FROM people WHERE workspace_id = $1 AND archived_at IS NULL
		ORDER BY lower(first_name), lower(last_name)`, workspaceID)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	options := make([]Option, 0)
	for rows.Next() {
		var o Option
		if err := rows.Scan(&o.ID, &o.Name); err != nil {
			return nil, err
		}
		options = append(options, o)
	}
	return options, rows.Err()
}

func (s *Store) ListOpportunityOptions(ctx context.Context, workspaceID string) ([]Option, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT id::text, name FROM opportunities
		WHERE workspace_id = $1 AND archived_at IS NULL
		ORDER BY lower(name)`, workspaceID)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	options := make([]Option, 0)
	for rows.Next() {
		var o Option
		if err := rows.Scan(&o.ID, &o.Name); err != nil {
			return nil, err
		}
		options = append(options, o)
	}
	return options, rows.Err()
}
