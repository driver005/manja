package store

import (
	"context"
	"errors"
	"fmt"
	"strings"

	"github.com/jackc/pgx/v5"
)

type PersonInput struct {
	FirstName    string
	LastName     string
	Email        string
	Phone        string
	JobTitle     string
	CompanyID    string
	City         string
	Country      string
	Description  string
	CustomFields map[string]any
}

type PersonFilter struct {
	Search    string
	CompanyID string
	Sort      string
	City      string
	Country   string
	JobTitle  string
}

const personColumns = `
	p.id::text, p.first_name, p.last_name, p.email, p.phone, p.job_title,
	COALESCE(p.company_id::text, ''), COALESCE(c.name, ''),
	p.city, p.country, p.description, p.created_at, p.updated_at, p.custom_fields`

func scanPerson(row rowScanner) (Person, error) {
	var p Person
	var rawFields []byte
	err := row.Scan(
		&p.ID, &p.FirstName, &p.LastName, &p.Email, &p.Phone, &p.JobTitle,
		&p.CompanyID, &p.CompanyName, &p.City, &p.Country, &p.Description, &p.CreatedAt, &p.UpdatedAt, &rawFields,
	)
	if err != nil {
		return p, err
	}
	p.CustomFields, err = decodeCustomFields(rawFields)
	return p, err
}

func (s *Store) ListPeople(ctx context.Context, workspaceID string, filter PersonFilter) ([]Person, error) {
	query := `SELECT ` + personColumns + `
		FROM people p LEFT JOIN companies c ON c.id = p.company_id
		WHERE p.workspace_id = $1 AND p.archived_at IS NULL`
	args := []any{workspaceID}
	if filter.CompanyID != "" {
		args = append(args, filter.CompanyID)
		query += fmt.Sprintf(` AND p.company_id = $%d`, len(args))
	}
	if search := strings.TrimSpace(filter.Search); search != "" {
		args = append(args, "%"+search+"%")
		p := fmt.Sprintf("$%d", len(args))
		query += fmt.Sprintf(` AND (p.first_name ILIKE %s OR p.last_name ILIKE %s OR (p.first_name || ' ' || p.last_name) ILIKE %s OR p.email ILIKE %s OR p.job_title ILIKE %s OR COALESCE(c.name, '') ILIKE %s)`, p, p, p, p, p, p)
	}
	if v := strings.TrimSpace(filter.JobTitle); v != "" { args = append(args, "%"+v+"%"); query += fmt.Sprintf(` AND p.job_title ILIKE $%d`, len(args)) }
	if v := strings.TrimSpace(filter.City); v != "" { args = append(args, "%"+v+"%"); query += fmt.Sprintf(` AND p.city ILIKE $%d`, len(args)) }
	if v := strings.TrimSpace(filter.Country); v != "" { args = append(args, "%"+v+"%"); query += fmt.Sprintf(` AND p.country ILIKE $%d`, len(args)) }
	switch filter.Sort {
	case "newest":
		query += ` ORDER BY p.created_at DESC`
	case "company":
		query += ` ORDER BY lower(COALESCE(c.name, 'zzz')), lower(p.first_name), lower(p.last_name)`
	default:
		query += ` ORDER BY lower(p.first_name), lower(p.last_name)`
	}

	rows, err := s.pool.Query(ctx, query, args...)
	if err != nil {
		return nil, fmt.Errorf("list people: %w", err)
	}
	defer rows.Close()

	people := make([]Person, 0)
	for rows.Next() {
		person, err := scanPerson(rows)
		if err != nil {
			return nil, err
		}
		people = append(people, person)
	}
	return people, rows.Err()
}

func (s *Store) GetPerson(ctx context.Context, workspaceID, id string) (Person, error) {
	row := s.pool.QueryRow(ctx, `SELECT `+personColumns+`
		FROM people p LEFT JOIN companies c ON c.id = p.company_id
		WHERE p.id = $1 AND p.workspace_id = $2 AND p.archived_at IS NULL`, id, workspaceID)
	person, err := scanPerson(row)
	if errors.Is(err, pgx.ErrNoRows) {
		return Person{}, ErrNotFound
	}
	return person, err
}

func (s *Store) CreatePerson(ctx context.Context, workspaceID, actorID string, in PersonInput) (string, error) {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return "", err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	if in.CompanyID != "" {
		if _, _, _, err := relationTargets(ctx, tx, workspaceID, "company", in.CompanyID); err != nil {
			return "", err
		}
	}

	customFields, err := customFieldsParam(in.CustomFields)
	if err != nil {
		return "", err
	}
	var id string
	err = tx.QueryRow(ctx, `
		INSERT INTO people (workspace_id, first_name, last_name, email, phone, job_title, company_id, city, country, description, custom_fields, created_by)
		VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11::jsonb, $12)
		RETURNING id::text`,
		workspaceID, in.FirstName, in.LastName, in.Email, in.Phone, in.JobTitle, nullableID(in.CompanyID),
		in.City, in.Country, in.Description, string(customFields), actorID,
	).Scan(&id)
	if err != nil {
		return "", fmt.Errorf("create person: %w", err)
	}
	fullName := strings.TrimSpace(in.FirstName + " " + in.LastName)
	if err := logActivity(ctx, tx, workspaceID, actorID, "person_created", "added person "+fullName, in.CompanyID, id, ""); err != nil {
		return "", err
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, "person.created", "person", id, map[string]any{"name": fullName, "company_id": in.CompanyID}); err != nil {
		return "", err
	}
	if err := tx.Commit(ctx); err != nil {
		return "", err
	}
	return id, nil
}

func (s *Store) UpdatePerson(ctx context.Context, workspaceID, actorID, id string, in PersonInput) error {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	if in.CompanyID != "" {
		if _, _, _, err := relationTargets(ctx, tx, workspaceID, "company", in.CompanyID); err != nil {
			return err
		}
	}

	customFields, err := customFieldsParam(in.CustomFields)
	if err != nil {
		return err
	}
	var updatedID string
	err = tx.QueryRow(ctx, `
		UPDATE people
		SET first_name = $3, last_name = $4, email = $5, phone = $6, job_title = $7,
		    company_id = $8, city = $9, country = $10, description = $11, custom_fields = $12::jsonb, updated_at = now()
		WHERE id = $1 AND workspace_id = $2 AND archived_at IS NULL
		RETURNING id::text`,
		id, workspaceID, in.FirstName, in.LastName, in.Email, in.Phone, in.JobTitle,
		nullableID(in.CompanyID), in.City, in.Country, in.Description, string(customFields),
	).Scan(&updatedID)
	if errors.Is(err, pgx.ErrNoRows) {
		return ErrNotFound
	}
	if err != nil {
		return fmt.Errorf("update person: %w", err)
	}
	fullName := strings.TrimSpace(in.FirstName + " " + in.LastName)
	if err := logActivity(ctx, tx, workspaceID, actorID, "person_updated", "updated person "+fullName, in.CompanyID, id, ""); err != nil {
		return err
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, "person.updated", "person", id, map[string]any{"name": fullName, "company_id": in.CompanyID}); err != nil {
		return err
	}
	return tx.Commit(ctx)
}

func (s *Store) ArchivePerson(ctx context.Context, workspaceID, actorID, id string) error {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	var firstName, lastName, companyID string
	err = tx.QueryRow(ctx, `
		UPDATE people SET archived_at = now(), updated_at = now()
		WHERE id = $1 AND workspace_id = $2 AND archived_at IS NULL
		RETURNING first_name, last_name, COALESCE(company_id::text, '')`, id, workspaceID,
	).Scan(&firstName, &lastName, &companyID)
	if errors.Is(err, pgx.ErrNoRows) {
		return ErrNotFound
	}
	if err != nil {
		return fmt.Errorf("archive person: %w", err)
	}
	fullName := strings.TrimSpace(firstName + " " + lastName)
	if err := logActivity(ctx, tx, workspaceID, actorID, "person_archived", "archived person "+fullName, companyID, id, ""); err != nil {
		return err
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, "person.archived", "person", id, map[string]any{"name": fullName, "company_id": companyID}); err != nil {
		return err
	}
	return tx.Commit(ctx)
}
