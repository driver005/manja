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

// UpsertCompanies inserts or updates companies matched by domain (preferred) or name.
func (s *Store) UpsertCompanies(ctx context.Context, workspaceID, actorID, filename string, inputs []CompanyInput) (int, error) {
	if len(inputs) == 0 { return 0, nil }
	tx, err := s.pool.Begin(ctx)
	if err != nil { return 0, err }
	defer func() { _ = tx.Rollback(ctx) }()
	for _, in := range inputs {
		customFields, err := customFieldsParam(nil)
		if err != nil { return 0, err }
		var existingID string
		if in.Domain != "" {
			_ = tx.QueryRow(ctx, `SELECT id::text FROM companies WHERE workspace_id=$1 AND lower(domain)=lower($2) LIMIT 1`, workspaceID, in.Domain).Scan(&existingID)
		}
		if existingID == "" {
			_ = tx.QueryRow(ctx, `SELECT id::text FROM companies WHERE workspace_id=$1 AND lower(name)=lower($2) LIMIT 1`, workspaceID, in.Name).Scan(&existingID)
		}
		if existingID != "" {
			if _, err := tx.Exec(ctx, `UPDATE companies SET name=$1, domain=$2, industry=$3, employees=NULLIF($4,0), city=$5, country=$6, description=$7, updated_at=now() WHERE workspace_id=$8 AND id=$9`,
				in.Name, in.Domain, in.Industry, in.Employees, in.City, in.Country, in.Description, workspaceID, existingID); err != nil {
				return 0, fmt.Errorf("upsert company: %w", err)
			}
		} else {
			if _, err := tx.Exec(ctx, `
				INSERT INTO companies (workspace_id, name, domain, industry, employees, city, country, description, custom_fields, created_by)
				VALUES ($1,$2,$3,$4,NULLIF($5,0),$6,$7,$8,$9::jsonb,$10)`,
				workspaceID, in.Name, in.Domain, in.Industry, in.Employees, in.City, in.Country, in.Description, string(customFields), actorID); err != nil {
				return 0, fmt.Errorf("upsert company: %w", err)
			}
		}
	}
	summary := fmt.Sprintf("upserted %d %s from %s", len(inputs), importNoun(len(inputs), "company", "companies"), importSource(filename))
	if err := logActivity(ctx, tx, workspaceID, actorID, "companies_imported", summary, "", "", ""); err != nil { return 0, err }
	if err := tx.Commit(ctx); err != nil { return 0, err }
	return len(inputs), nil
}

// UpsertPeople inserts or updates people matched by email (preferred) or first+last+company.
func (s *Store) UpsertPeople(ctx context.Context, workspaceID, actorID, filename string, inputs []PersonInput) (int, error) {
	if len(inputs) == 0 { return 0, nil }
	tx, err := s.pool.Begin(ctx)
	if err != nil { return 0, err }
	defer func() { _ = tx.Rollback(ctx) }()
	for _, in := range inputs {
		customFields, err := customFieldsParam(nil)
		if err != nil { return 0, err }
		var existingID string
		if in.Email != "" {
			_ = tx.QueryRow(ctx, `SELECT id::text FROM people WHERE workspace_id=$1 AND lower(email)=lower($2) LIMIT 1`, workspaceID, in.Email).Scan(&existingID)
		}
		if existingID != "" {
			if _, err := tx.Exec(ctx, `UPDATE people SET first_name=$1,last_name=$2,email=$3,phone=$4,job_title=$5,company_id=$6,city=$7,country=$8,description=$9,updated_at=now() WHERE workspace_id=$10 AND id=$11`,
				in.FirstName, in.LastName, in.Email, in.Phone, in.JobTitle, nullableID(in.CompanyID), in.City, in.Country, in.Description, workspaceID, existingID); err != nil {
				return 0, fmt.Errorf("upsert person: %w", err)
			}
		} else {
			if _, err := tx.Exec(ctx, `
				INSERT INTO people (workspace_id, first_name, last_name, email, phone, job_title, company_id, city, country, description, custom_fields, created_by)
				VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11::jsonb,$12)`,
				workspaceID, in.FirstName, in.LastName, in.Email, in.Phone, in.JobTitle, nullableID(in.CompanyID), in.City, in.Country, in.Description, string(customFields), actorID); err != nil {
				return 0, fmt.Errorf("upsert person: %w", err)
			}
		}
	}
	summary := fmt.Sprintf("upserted %d %s from %s", len(inputs), importNoun(len(inputs), "person", "people"), importSource(filename))
	if err := logActivity(ctx, tx, workspaceID, actorID, "people_imported", summary, "", "", ""); err != nil { return 0, err }
	if err := tx.Commit(ctx); err != nil { return 0, err }
	return len(inputs), nil
}

// UpdateCompanies updates existing companies matched by domain (preferred) or name; missing rows are skipped.
func (s *Store) UpdateCompanies(ctx context.Context, workspaceID, actorID, filename string, inputs []CompanyInput) (int, error) {
	if len(inputs) == 0 { return 0, nil }
	tx, err := s.pool.Begin(ctx)
	if err != nil { return 0, err }
	defer func() { _ = tx.Rollback(ctx) }()
	updated := 0
	for _, in := range inputs {
		var existingID string
		if in.Domain != "" {
			_ = tx.QueryRow(ctx, `SELECT id::text FROM companies WHERE workspace_id=$1 AND lower(domain)=lower($2) LIMIT 1`, workspaceID, in.Domain).Scan(&existingID)
		}
		if existingID == "" {
			_ = tx.QueryRow(ctx, `SELECT id::text FROM companies WHERE workspace_id=$1 AND lower(name)=lower($2) LIMIT 1`, workspaceID, in.Name).Scan(&existingID)
		}
		if existingID == "" { continue }
		if _, err := tx.Exec(ctx, `UPDATE companies SET name=$1, domain=$2, industry=$3, employees=NULLIF($4,0), city=$5, country=$6, description=$7, updated_at=now() WHERE workspace_id=$8 AND id=$9`,
			in.Name, in.Domain, in.Industry, in.Employees, in.City, in.Country, in.Description, workspaceID, existingID); err != nil {
			return 0, fmt.Errorf("update company: %w", err)
		}
		updated++
	}
	summary := fmt.Sprintf("updated %d %s from %s", updated, importNoun(updated, "company", "companies"), importSource(filename))
	if err := logActivity(ctx, tx, workspaceID, actorID, "companies_imported", summary, "", "", ""); err != nil { return 0, err }
	if err := tx.Commit(ctx); err != nil { return 0, err }
	return updated, nil
}

// UpdatePeople updates existing people matched by email; missing rows are skipped.
func (s *Store) UpdatePeople(ctx context.Context, workspaceID, actorID, filename string, inputs []PersonInput) (int, error) {
	if len(inputs) == 0 { return 0, nil }
	tx, err := s.pool.Begin(ctx)
	if err != nil { return 0, err }
	defer func() { _ = tx.Rollback(ctx) }()
	updated := 0
	for _, in := range inputs {
		if in.Email == "" { continue }
		var existingID string
		_ = tx.QueryRow(ctx, `SELECT id::text FROM people WHERE workspace_id=$1 AND lower(email)=lower($2) LIMIT 1`, workspaceID, in.Email).Scan(&existingID)
		if existingID == "" { continue }
		if _, err := tx.Exec(ctx, `UPDATE people SET first_name=$1,last_name=$2,email=$3,phone=$4,job_title=$5,company_id=$6,city=$7,country=$8,description=$9,updated_at=now() WHERE workspace_id=$10 AND id=$11`,
			in.FirstName, in.LastName, in.Email, in.Phone, in.JobTitle, nullableID(in.CompanyID), in.City, in.Country, in.Description, workspaceID, existingID); err != nil {
			return 0, fmt.Errorf("update person: %w", err)
		}
		updated++
	}
	summary := fmt.Sprintf("updated %d %s from %s", updated, importNoun(updated, "person", "people"), importSource(filename))
	if err := logActivity(ctx, tx, workspaceID, actorID, "people_imported", summary, "", "", ""); err != nil { return 0, err }
	if err := tx.Commit(ctx); err != nil { return 0, err }
	return updated, nil
}

// UpdateOpportunities updates existing opportunities matched by name + company; missing rows are skipped.
func (s *Store) UpdateOpportunities(ctx context.Context, workspaceID, actorID, filename string, inputs []OpportunityInput) (int, error) {
	if len(inputs) == 0 { return 0, nil }
	tx, err := s.pool.Begin(ctx)
	if err != nil { return 0, err }
	defer func() { _ = tx.Rollback(ctx) }()
	updated := 0
	for _, in := range inputs {
		stage, err := stageInWorkspace(ctx, tx, workspaceID, in.StageID)
		if err != nil { return 0, err }
		currency := in.Currency
		if currency == "" { currency = "USD" }
		var existingID string
		if in.CompanyID != "" {
			_ = tx.QueryRow(ctx, `SELECT id::text FROM opportunities WHERE workspace_id=$1 AND lower(name)=lower($2) AND company_id=$3 LIMIT 1`, workspaceID, in.Name, in.CompanyID).Scan(&existingID)
		} else {
			_ = tx.QueryRow(ctx, `SELECT id::text FROM opportunities WHERE workspace_id=$1 AND lower(name)=lower($2) AND company_id IS NULL LIMIT 1`, workspaceID, in.Name).Scan(&existingID)
		}
		if existingID == "" { continue }
		if _, err := tx.Exec(ctx, `UPDATE opportunities SET name=$1, company_id=$2, contact_id=$3, stage_id=$4, amount=$5, currency=$6, close_date=$7, description=$8, updated_at=now(), closed_at=CASE WHEN $9 OR $10 THEN now() ELSE NULL END WHERE workspace_id=$11 AND id=$12`,
			in.Name, nullableID(in.CompanyID), nullableID(in.ContactID), in.StageID, in.Amount, currency, in.CloseDate, in.Description, stage.IsWon, stage.IsLost, workspaceID, existingID); err != nil {
			return 0, fmt.Errorf("update opportunity: %w", err)
		}
		updated++
	}
	summary := fmt.Sprintf("updated %d %s from %s", updated, importNoun(updated, "opportunity", "opportunities"), importSource(filename))
	if err := logActivity(ctx, tx, workspaceID, actorID, "opportunities_imported", summary, "", "", ""); err != nil { return 0, err }
	if err := tx.Commit(ctx); err != nil { return 0, err }
	return updated, nil
}

// UpsertOpportunities inserts or updates opportunities matched by name + company.
func (s *Store) UpsertOpportunities(ctx context.Context, workspaceID, actorID, filename string, inputs []OpportunityInput) (int, error) {
	if len(inputs) == 0 { return 0, nil }
	tx, err := s.pool.Begin(ctx)
	if err != nil { return 0, err }
	defer func() { _ = tx.Rollback(ctx) }()
	for _, in := range inputs {
		stage, err := stageInWorkspace(ctx, tx, workspaceID, in.StageID)
		if err != nil { return 0, err }
		currency := in.Currency
		if currency == "" { currency = "USD" }
		customFields, err := customFieldsParam(nil)
		if err != nil { return 0, err }
		var existingID string
		if in.CompanyID != "" {
			_ = tx.QueryRow(ctx, `SELECT id::text FROM opportunities WHERE workspace_id=$1 AND lower(name)=lower($2) AND company_id=$3 LIMIT 1`, workspaceID, in.Name, in.CompanyID).Scan(&existingID)
		} else {
			_ = tx.QueryRow(ctx, `SELECT id::text FROM opportunities WHERE workspace_id=$1 AND lower(name)=lower($2) AND company_id IS NULL LIMIT 1`, workspaceID, in.Name).Scan(&existingID)
		}
		if existingID != "" {
			if _, err := tx.Exec(ctx, `UPDATE opportunities SET name=$1, company_id=$2, contact_id=$3, stage_id=$4, amount=$5, currency=$6, close_date=$7, description=$8, updated_at=now(), closed_at=CASE WHEN $9 OR $10 THEN now() ELSE NULL END WHERE workspace_id=$11 AND id=$12`,
				in.Name, nullableID(in.CompanyID), nullableID(in.ContactID), in.StageID, in.Amount, currency, in.CloseDate, in.Description, stage.IsWon, stage.IsLost, workspaceID, existingID); err != nil {
				return 0, fmt.Errorf("upsert opportunity: %w", err)
			}
		} else {
			if _, err := tx.Exec(ctx, `
				INSERT INTO opportunities (workspace_id, name, company_id, contact_id, stage_id, owner_id, amount, currency, close_date, description, custom_fields, created_by, closed_at)
				VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11::jsonb,$6, CASE WHEN $12 OR $13 THEN now() ELSE NULL END)`,
				workspaceID, in.Name, nullableID(in.CompanyID), nullableID(in.ContactID), in.StageID, actorID, in.Amount, currency, in.CloseDate, in.Description, string(customFields), stage.IsWon, stage.IsLost); err != nil {
				return 0, fmt.Errorf("upsert opportunity: %w", err)
			}
		}
	}
	summary := fmt.Sprintf("upserted %d %s from %s", len(inputs), importNoun(len(inputs), "opportunity", "opportunities"), importSource(filename))
	if err := logActivity(ctx, tx, workspaceID, actorID, "opportunities_imported", summary, "", "", ""); err != nil { return 0, err }
	if err := tx.Commit(ctx); err != nil { return 0, err }
	return len(inputs), nil
}
