package store

import (
	"context"
	"fmt"
)

func importSource(filename string) string {
	if filename == "" {
		return "CSV"
	}
	if len([]rune(filename)) > 120 {
		filename = string([]rune(filename)[:120])
	}
	return fmt.Sprintf("CSV %q", filename)
}

func importNoun(count int, singular, plural string) string {
	if count == 1 {
		return singular
	}
	return plural
}

// ImportCompanies inserts validated companies atomically and records one
// workspace-level activity for the batch.
func (s *Store) ImportCompanies(ctx context.Context, workspaceID, actorID, filename string, inputs []CompanyInput) (int, error) {
	if len(inputs) == 0 {
		return 0, nil
	}
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return 0, err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	for _, in := range inputs {
		customFields, err := customFieldsParam(nil)
		if err != nil {
			return 0, err
		}
		if _, err := tx.Exec(ctx, `
			INSERT INTO companies (workspace_id, name, domain, industry, employees, city, country, description, custom_fields, created_by)
			VALUES ($1, $2, $3, $4, NULLIF($5, 0), $6, $7, $8, $9::jsonb, $10)`,
			workspaceID, in.Name, in.Domain, in.Industry, in.Employees, in.City, in.Country, in.Description, string(customFields), actorID,
		); err != nil {
			return 0, fmt.Errorf("import company: %w", err)
		}
	}
	summary := fmt.Sprintf("imported %d %s from %s", len(inputs), importNoun(len(inputs), "company", "companies"), importSource(filename))
	if err := logActivity(ctx, tx, workspaceID, actorID, "companies_imported", summary, "", "", ""); err != nil {
		return 0, err
	}
	if err := tx.Commit(ctx); err != nil {
		return 0, err
	}
	return len(inputs), nil
}

// ImportPeople inserts validated people atomically and records one activity.
func (s *Store) ImportPeople(ctx context.Context, workspaceID, actorID, filename string, inputs []PersonInput) (int, error) {
	if len(inputs) == 0 {
		return 0, nil
	}
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return 0, err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	for _, in := range inputs {
		customFields, err := customFieldsParam(nil)
		if err != nil {
			return 0, err
		}
		if _, err := tx.Exec(ctx, `
			INSERT INTO people (workspace_id, first_name, last_name, email, phone, job_title, company_id, city, country, description, custom_fields, created_by)
			VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11::jsonb, $12)`,
			workspaceID, in.FirstName, in.LastName, in.Email, in.Phone, in.JobTitle, nullableID(in.CompanyID),
			in.City, in.Country, in.Description, string(customFields), actorID,
		); err != nil {
			return 0, fmt.Errorf("import person: %w", err)
		}
	}
	summary := fmt.Sprintf("imported %d %s from %s", len(inputs), importNoun(len(inputs), "person", "people"), importSource(filename))
	if err := logActivity(ctx, tx, workspaceID, actorID, "people_imported", summary, "", "", ""); err != nil {
		return 0, err
	}
	if err := tx.Commit(ctx); err != nil {
		return 0, err
	}
	return len(inputs), nil
}

// ImportOpportunities inserts validated opportunities atomically and records one activity.
func (s *Store) ImportOpportunities(ctx context.Context, workspaceID, actorID, filename string, inputs []OpportunityInput) (int, error) {
	if len(inputs) == 0 {
		return 0, nil
	}
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return 0, err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	for _, in := range inputs {
		stage, err := stageInWorkspace(ctx, tx, workspaceID, in.StageID)
		if err != nil {
			return 0, err
		}
		currency := in.Currency
		if currency == "" {
			currency = "USD"
		}
		customFields, err := customFieldsParam(nil)
		if err != nil {
			return 0, err
		}
		if _, err := tx.Exec(ctx, `
			INSERT INTO opportunities (workspace_id, name, company_id, contact_id, stage_id, owner_id, amount, currency, close_date, description, custom_fields, created_by, closed_at)
			VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11::jsonb, $6,
			        CASE WHEN $12 OR $13 THEN now() ELSE NULL END)`,
			workspaceID, in.Name, nullableID(in.CompanyID), nullableID(in.ContactID), in.StageID, actorID,
			in.Amount, currency, in.CloseDate, in.Description, string(customFields), stage.IsWon, stage.IsLost,
		); err != nil {
			return 0, fmt.Errorf("import opportunity: %w", err)
		}
	}
	summary := fmt.Sprintf("imported %d %s from %s", len(inputs), importNoun(len(inputs), "opportunity", "opportunities"), importSource(filename))
	if err := logActivity(ctx, tx, workspaceID, actorID, "opportunities_imported", summary, "", "", ""); err != nil {
		return 0, err
	}
	if err := tx.Commit(ctx); err != nil {
		return 0, err
	}
	return len(inputs), nil
}
