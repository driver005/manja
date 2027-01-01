package store

import (
	"context"
	"errors"
	"fmt"
	"strings"

	"github.com/jackc/pgx/v5"
)

type CompanyInput struct {
	Name         string
	Domain       string
	Industry     string
	Employees    int
	City         string
	Country      string
	Description  string
	CustomFields map[string]any
}

type CompanyFilter struct {
	Search               string
	Sort                 string
	Industry             string
	City                 string
	Country              string
	MinEmployees         *int
	MaxEmployees         *int
	HasOpenOpportunities *bool
}

const companyColumns = `
	c.id::text, c.name, c.domain, c.industry, COALESCE(c.employees, 0),
	c.city, c.country, c.description, c.created_at, c.updated_at,
	(SELECT COUNT(*) FROM people p
	  WHERE p.company_id = c.id AND p.workspace_id = c.workspace_id AND p.archived_at IS NULL)::int,
	COALESCE((SELECT SUM(o.amount) FROM opportunities o
	  JOIN pipeline_stages s ON s.id = o.stage_id
	  WHERE o.company_id = c.id AND o.workspace_id = c.workspace_id AND o.archived_at IS NULL
	    AND NOT s.is_won AND NOT s.is_lost), 0)::float8,
	c.custom_fields`

type rowScanner interface {
	Scan(dest ...any) error
}

func scanCompany(row rowScanner) (Company, error) {
	var c Company
	var rawFields []byte
	err := row.Scan(
		&c.ID, &c.Name, &c.Domain, &c.Industry, &c.Employees,
		&c.City, &c.Country, &c.Description, &c.CreatedAt, &c.UpdatedAt,
		&c.PeopleCount, &c.OpenPipeline, &rawFields,
	)
	if err != nil {
		return c, err
	}
	c.CustomFields, err = decodeCustomFields(rawFields)
	return c, err
}

func (s *Store) ListCompanies(ctx context.Context, workspaceID string, filter CompanyFilter) ([]Company, error) {
	query := `SELECT ` + companyColumns + ` FROM companies c WHERE c.workspace_id = $1 AND c.archived_at IS NULL`
	args := []any{workspaceID}
	if search := strings.TrimSpace(filter.Search); search != "" {
		args = append(args, "%"+search+"%")
		p := fmt.Sprintf("$%d", len(args))
		query += fmt.Sprintf(` AND (c.name ILIKE %s OR c.domain ILIKE %s OR c.industry ILIKE %s OR c.city ILIKE %s)`, p, p, p, p)
	}
	if v := strings.TrimSpace(filter.Industry); v != "" { args = append(args, "%"+v+"%"); query += fmt.Sprintf(` AND c.industry ILIKE $%d`, len(args)) }
	if v := strings.TrimSpace(filter.City); v != "" { args = append(args, "%"+v+"%"); query += fmt.Sprintf(` AND c.city ILIKE $%d`, len(args)) }
	if v := strings.TrimSpace(filter.Country); v != "" { args = append(args, "%"+v+"%"); query += fmt.Sprintf(` AND c.country ILIKE $%d`, len(args)) }
	if filter.MinEmployees != nil { args = append(args, *filter.MinEmployees); query += fmt.Sprintf(` AND COALESCE(c.employees,0) >= $%d`, len(args)) }
	if filter.MaxEmployees != nil { args = append(args, *filter.MaxEmployees); query += fmt.Sprintf(` AND COALESCE(c.employees,0) <= $%d`, len(args)) }
	switch filter.Sort {
	case "name_desc":
		query += ` ORDER BY lower(c.name) DESC`
	case "newest":
		query += ` ORDER BY c.created_at DESC`
	case "pipeline_desc":
		query += ` ORDER BY 12 DESC, lower(c.name)`
	default:
		query += ` ORDER BY lower(c.name)`
	}

	rows, err := s.pool.Query(ctx, query, args...)
	if err != nil {
		return nil, fmt.Errorf("list companies: %w", err)
	}
	defer rows.Close()

	companies := make([]Company, 0)
	for rows.Next() {
		company, err := scanCompany(rows)
		if err != nil {
			return nil, err
		}
		companies = append(companies, company)
	}
	return companies, rows.Err()
}

func (s *Store) GetCompany(ctx context.Context, workspaceID, id string) (Company, error) {
	row := s.pool.QueryRow(ctx, `SELECT `+companyColumns+`
		FROM companies c WHERE c.id = $1 AND c.workspace_id = $2 AND c.archived_at IS NULL`, id, workspaceID)
	company, err := scanCompany(row)
	if errors.Is(err, pgx.ErrNoRows) {
		return Company{}, ErrNotFound
	}
	return company, err
}

func (s *Store) CreateCompany(ctx context.Context, workspaceID, actorID string, in CompanyInput) (string, error) {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return "", err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	customFields, err := customFieldsParam(in.CustomFields)
	if err != nil {
		return "", err
	}
	var id string
	err = tx.QueryRow(ctx, `
		INSERT INTO companies (workspace_id, name, domain, industry, employees, city, country, description, custom_fields, created_by)
		VALUES ($1, $2, $3, $4, NULLIF($5, 0), $6, $7, $8, $9::jsonb, $10)
		RETURNING id::text`,
		workspaceID, in.Name, in.Domain, in.Industry, in.Employees, in.City, in.Country, in.Description, string(customFields), actorID,
	).Scan(&id)
	if err != nil {
		return "", fmt.Errorf("create company: %w", err)
	}
	if err := logActivity(ctx, tx, workspaceID, actorID, "company_created", "created company "+in.Name, id, "", ""); err != nil {
		return "", err
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, "company.created", "company", id, map[string]any{"name": in.Name}); err != nil {
		return "", err
	}
	if err := tx.Commit(ctx); err != nil {
		return "", err
	}
	return id, nil
}

func (s *Store) UpdateCompany(ctx context.Context, workspaceID, actorID, id string, in CompanyInput) error {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	customFields, err := customFieldsParam(in.CustomFields)
	if err != nil {
		return err
	}
	var updatedID string
	err = tx.QueryRow(ctx, `
		UPDATE companies
		SET name = $3, domain = $4, industry = $5, employees = NULLIF($6, 0), city = $7,
		    country = $8, description = $9, custom_fields = $10::jsonb, updated_at = now()
		WHERE id = $1 AND workspace_id = $2 AND archived_at IS NULL
		RETURNING id::text`,
		id, workspaceID, in.Name, in.Domain, in.Industry, in.Employees, in.City, in.Country, in.Description, string(customFields),
	).Scan(&updatedID)
	if errors.Is(err, pgx.ErrNoRows) {
		return ErrNotFound
	}
	if err != nil {
		return fmt.Errorf("update company: %w", err)
	}
	if err := logActivity(ctx, tx, workspaceID, actorID, "company_updated", "updated company "+in.Name, id, "", ""); err != nil {
		return err
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, "company.updated", "company", id, map[string]any{"name": in.Name}); err != nil {
		return err
	}
	return tx.Commit(ctx)
}

func (s *Store) ArchiveCompany(ctx context.Context, workspaceID, actorID, id string) error {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	var name string
	err = tx.QueryRow(ctx, `
		UPDATE companies SET archived_at = now(), updated_at = now()
		WHERE id = $1 AND workspace_id = $2 AND archived_at IS NULL
		RETURNING name`, id, workspaceID).Scan(&name)
	if errors.Is(err, pgx.ErrNoRows) {
		return ErrNotFound
	}
	if err != nil {
		return fmt.Errorf("archive company: %w", err)
	}
	if err := logActivity(ctx, tx, workspaceID, actorID, "company_archived", "archived company "+name, id, "", ""); err != nil {
		return err
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, "company.archived", "company", id, map[string]any{"name": name}); err != nil {
		return err
	}
	return tx.Commit(ctx)
}

func (s *Store) ListCompanyOptions(ctx context.Context, workspaceID string) ([]Option, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT id::text, name FROM companies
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
