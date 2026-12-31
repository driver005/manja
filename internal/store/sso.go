package store

import (
	"context"
	"fmt"
	"strings"

	"github.com/jackc/pgx/v5"
)

func (s *Store) CreateSSOProvider(ctx context.Context, provider SSOProvider) (string, error) {
	if provider.WorkspaceID == "" {
		return "", fmt.Errorf("workspace_id is required")
	}
	if provider.ProviderType != "oidc" && provider.ProviderType != "saml" {
		return "", fmt.Errorf("invalid provider_type %q", provider.ProviderType)
	}
	if provider.Name == "" {
		return "", fmt.Errorf("name is required")
	}
	if provider.Scopes == "" {
		provider.Scopes = "openid profile email"
	}
	if provider.DefaultRole == "" {
		provider.DefaultRole = "member"
	}

	cols := []string{"workspace_id", "provider_type", "name", "enabled", "issuer_url", "client_id", "client_secret", "scopes", "idp_entity_id", "idp_sso_url", "idp_certificate", "sp_entity_id", "auto_provision", "default_role"}
	vals := []any{provider.WorkspaceID, provider.ProviderType, provider.Name, provider.Enabled, nullableStr(provider.IssuerURL), nullableStr(provider.ClientID), nullableStr(provider.ClientSecret), provider.Scopes, nullableStr(provider.IdPEntityID), nullableStr(provider.IdPSSOURL), nullableStr(provider.IdPCertificate), nullableStr(provider.SPEntityID), provider.AutoProvision, provider.DefaultRole}

	if provider.ID != "" {
		cols = append([]string{"id"}, cols...)
		vals = append([]any{provider.ID}, vals...)
	}

	placeholders := make([]string, len(cols))
	for i := range cols {
		placeholders[i] = fmt.Sprintf("$%d", i+1)
	}
	sql := fmt.Sprintf(`INSERT INTO sso_providers (%s) VALUES (%s) RETURNING id::text`,
		strings.Join(cols, ", "), strings.Join(placeholders, ", "))

	var id string
	err := s.pool.QueryRow(ctx, sql, vals...).Scan(&id)
	if err != nil {
		if isUniqueViolation(err) {
			return "", fmt.Errorf("sso provider already exists")
		}
		return "", fmt.Errorf("create sso provider: %w", err)
	}
	return id, nil
}

func (s *Store) GetSSOProvider(ctx context.Context, workspaceID, id string) (SSOProvider, error) {
	row := s.pool.QueryRow(ctx, `
		SELECT id::text, workspace_id::text, provider_type, name, enabled,
		       COALESCE(issuer_url, ''), COALESCE(client_id, ''), COALESCE(client_secret, ''), scopes,
		       COALESCE(idp_entity_id, ''), COALESCE(idp_sso_url, ''), COALESCE(idp_certificate, ''), COALESCE(sp_entity_id, ''),
		       auto_provision, default_role, created_at, updated_at
		FROM sso_providers
		WHERE workspace_id = $1 AND id = $2`, workspaceID, id)
	return scanSSOProvider(row)
}

func (s *Store) ListSSOProviders(ctx context.Context, workspaceID string) ([]SSOProvider, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT id::text, workspace_id::text, provider_type, name, enabled,
		       COALESCE(issuer_url, ''), COALESCE(client_id, ''), COALESCE(client_secret, ''), scopes,
		       COALESCE(idp_entity_id, ''), COALESCE(idp_sso_url, ''), COALESCE(idp_certificate, ''), COALESCE(sp_entity_id, ''),
		       auto_provision, default_role, created_at, updated_at
		FROM sso_providers
		WHERE workspace_id = $1
		ORDER BY created_at, name`, workspaceID)
	if err != nil {
		return nil, fmt.Errorf("list sso providers: %w", err)
	}
	defer rows.Close()

	out := make([]SSOProvider, 0)
	for rows.Next() {
		p, err := scanSSOProviderRows(rows)
		if err != nil {
			return nil, err
		}
		out = append(out, p)
	}
	return out, rows.Err()
}

func (s *Store) UpdateSSOProvider(ctx context.Context, workspaceID, id string, updates map[string]any) error {
	if len(updates) == 0 {
		return nil
	}
	allowed := map[string]string{
		"provider_type":    "provider_type",
		"ProviderType":     "provider_type",
		"name":             "name",
		"Name":             "name",
		"enabled":          "enabled",
		"Enabled":          "enabled",
		"issuer_url":       "issuer_url",
		"IssuerURL":        "issuer_url",
		"client_id":        "client_id",
		"ClientID":         "client_id",
		"client_secret":    "client_secret",
		"ClientSecret":     "client_secret",
		"scopes":           "scopes",
		"Scopes":           "scopes",
		"idp_entity_id":    "idp_entity_id",
		"IdPEntityID":      "idp_entity_id",
		"idp_sso_url":      "idp_sso_url",
		"IdPSSOURL":        "idp_sso_url",
		"idp_certificate":   "idp_certificate",
		"IdPCertificate":   "idp_certificate",
		"sp_entity_id":     "sp_entity_id",
		"SPEntityID":       "sp_entity_id",
		"auto_provision":   "auto_provision",
		"AutoProvision":    "auto_provision",
		"default_role":     "default_role",
		"DefaultRole":      "default_role",
	}

	setClauses := []string{}
	args := []any{}
	i := 1
	for k, v := range updates {
		col, ok := allowed[k]
		if !ok {
			continue
		}
		setClauses = append(setClauses, fmt.Sprintf("%s = $%d", col, i))
		// handle string nullable fields
		switch col {
		case "issuer_url", "client_id", "client_secret", "idp_entity_id", "idp_sso_url", "idp_certificate", "sp_entity_id":
			if vs, ok := v.(string); ok && vs == "" {
				args = append(args, nil)
			} else {
				args = append(args, v)
			}
		default:
			args = append(args, v)
		}
		i++
	}
	if len(setClauses) == 0 {
		return nil
	}
	setClauses = append(setClauses, "updated_at = now()")
	args = append(args, workspaceID, id)
	sql := fmt.Sprintf(`UPDATE sso_providers SET %s WHERE workspace_id = $%d AND id = $%d`,
		strings.Join(setClauses, ", "), i, i+1)
	tag, err := s.pool.Exec(ctx, sql, args...)
	if err != nil {
		return fmt.Errorf("update sso provider: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

func (s *Store) DeleteSSOProvider(ctx context.Context, workspaceID, id string) error {
	tag, err := s.pool.Exec(ctx, `DELETE FROM sso_providers WHERE workspace_id = $1 AND id = $2`, workspaceID, id)
	if err != nil {
		return fmt.Errorf("delete sso provider: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

func (s *Store) GetSSOProviderByType(ctx context.Context, workspaceID, providerType string) (SSOProvider, error) {
	row := s.pool.QueryRow(ctx, `
		SELECT id::text, workspace_id::text, provider_type, name, enabled,
		       COALESCE(issuer_url, ''), COALESCE(client_id, ''), COALESCE(client_secret, ''), scopes,
		       COALESCE(idp_entity_id, ''), COALESCE(idp_sso_url, ''), COALESCE(idp_certificate, ''), COALESCE(sp_entity_id, ''),
		       auto_provision, default_role, created_at, updated_at
		FROM sso_providers
		WHERE workspace_id = $1 AND provider_type = $2 AND enabled = true
		ORDER BY created_at
		LIMIT 1`, workspaceID, providerType)
	return scanSSOProvider(row)
}

func (s *Store) CreateSSOIdentity(ctx context.Context, identity SSOIdentity) (string, error) {
	if identity.WorkspaceID == "" || identity.UserID == "" || identity.ProviderID == "" || identity.ExternalID == "" {
		return "", fmt.Errorf("workspace_id, user_id, provider_id, external_id are required")
	}
	if identity.Email == "" {
		identity.Email = ""
	}
	cols := []string{"workspace_id", "user_id", "provider_id", "external_id", "email", "name"}
	vals := []any{identity.WorkspaceID, identity.UserID, identity.ProviderID, identity.ExternalID, identity.Email, identity.Name}
	if identity.ID != "" {
		cols = append([]string{"id"}, cols...)
		vals = append([]any{identity.ID}, vals...)
	}
	placeholders := make([]string, len(cols))
	for i := range cols {
		placeholders[i] = fmt.Sprintf("$%d", i+1)
	}
	sql := fmt.Sprintf(`INSERT INTO sso_identities (%s) VALUES (%s) RETURNING id::text`,
		strings.Join(cols, ", "), strings.Join(placeholders, ", "))
	var id string
	err := s.pool.QueryRow(ctx, sql, vals...).Scan(&id)
	if err != nil {
		if isUniqueViolation(err) {
			return "", fmt.Errorf("sso identity already exists")
		}
		return "", fmt.Errorf("create sso identity: %w", err)
	}
	return id, nil
}

func (s *Store) GetSSOIdentity(ctx context.Context, providerID, externalID string) (SSOIdentity, error) {
	row := s.pool.QueryRow(ctx, `
		SELECT id::text, workspace_id::text, user_id::text, provider_id::text, external_id, email, name, created_at, updated_at
		FROM sso_identities
		WHERE provider_id = $1 AND external_id = $2`, providerID, externalID)
	return scanSSOIdentity(row)
}

func (s *Store) GetSSOIdentityByUser(ctx context.Context, workspaceID, userID string) (SSOIdentity, error) {
	row := s.pool.QueryRow(ctx, `
		SELECT id::text, workspace_id::text, user_id::text, provider_id::text, external_id, email, name, created_at, updated_at
		FROM sso_identities
		WHERE workspace_id = $1 AND user_id = $2
		ORDER BY created_at
		LIMIT 1`, workspaceID, userID)
	return scanSSOIdentity(row)
}

func (s *Store) UpdateSSOIdentity(ctx context.Context, id string, updates map[string]any) error {
	if len(updates) == 0 {
		return nil
	}
	allowed := map[string]string{
		"workspace_id": "workspace_id",
		"WorkspaceID":  "workspace_id",
		"user_id":      "user_id",
		"UserID":       "user_id",
		"provider_id":  "provider_id",
		"ProviderID":   "provider_id",
		"external_id":  "external_id",
		"ExternalID":   "external_id",
		"email":        "email",
		"Email":        "email",
		"name":         "name",
		"Name":         "name",
	}
	setClauses := []string{}
	args := []any{}
	i := 1
	for k, v := range updates {
		col, ok := allowed[k]
		if !ok {
			continue
		}
		setClauses = append(setClauses, fmt.Sprintf("%s = $%d", col, i))
		args = append(args, v)
		i++
	}
	if len(setClauses) == 0 {
		return nil
	}
	setClauses = append(setClauses, "updated_at = now()")
	args = append(args, id)
	sql := fmt.Sprintf(`UPDATE sso_identities SET %s WHERE id = $%d`, strings.Join(setClauses, ", "), i)
	tag, err := s.pool.Exec(ctx, sql, args...)
	if err != nil {
		return fmt.Errorf("update sso identity: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

func (s *Store) DeleteSSOIdentity(ctx context.Context, workspaceID, id string) error {
	tag, err := s.pool.Exec(ctx, `DELETE FROM sso_identities WHERE workspace_id = $1 AND id = $2`, workspaceID, id)
	if err != nil {
		return fmt.Errorf("delete sso identity: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

func (s *Store) ListSSOIdentities(ctx context.Context, workspaceID string) ([]SSOIdentity, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT id::text, workspace_id::text, user_id::text, provider_id::text, external_id, email, name, created_at, updated_at
		FROM sso_identities
		WHERE workspace_id = $1
		ORDER BY created_at`, workspaceID)
	if err != nil {
		return nil, fmt.Errorf("list sso identities: %w", err)
	}
	defer rows.Close()
	out := make([]SSOIdentity, 0)
	for rows.Next() {
		id, err := scanSSOIdentityRows(rows)
		if err != nil {
			return nil, err
		}
		out = append(out, id)
	}
	return out, rows.Err()
}

func scanSSOProvider(row pgx.Row) (SSOProvider, error) {
	var p SSOProvider
	err := row.Scan(&p.ID, &p.WorkspaceID, &p.ProviderType, &p.Name, &p.Enabled, &p.IssuerURL, &p.ClientID, &p.ClientSecret, &p.Scopes, &p.IdPEntityID, &p.IdPSSOURL, &p.IdPCertificate, &p.SPEntityID, &p.AutoProvision, &p.DefaultRole, &p.CreatedAt, &p.UpdatedAt)
	if err != nil {
		if err == pgx.ErrNoRows {
			return SSOProvider{}, ErrNotFound
		}
		return SSOProvider{}, fmt.Errorf("scan sso provider: %w", err)
	}
	return p, nil
}

func scanSSOProviderRows(rows pgx.Rows) (SSOProvider, error) {
	var p SSOProvider
	err := rows.Scan(&p.ID, &p.WorkspaceID, &p.ProviderType, &p.Name, &p.Enabled, &p.IssuerURL, &p.ClientID, &p.ClientSecret, &p.Scopes, &p.IdPEntityID, &p.IdPSSOURL, &p.IdPCertificate, &p.SPEntityID, &p.AutoProvision, &p.DefaultRole, &p.CreatedAt, &p.UpdatedAt)
	if err != nil {
		return SSOProvider{}, err
	}
	return p, nil
}

func scanSSOIdentity(row pgx.Row) (SSOIdentity, error) {
	var i SSOIdentity
	err := row.Scan(&i.ID, &i.WorkspaceID, &i.UserID, &i.ProviderID, &i.ExternalID, &i.Email, &i.Name, &i.CreatedAt, &i.UpdatedAt)
	if err != nil {
		if err == pgx.ErrNoRows {
			return SSOIdentity{}, ErrNotFound
		}
		return SSOIdentity{}, fmt.Errorf("scan sso identity: %w", err)
	}
	return i, nil
}

func scanSSOIdentityRows(rows pgx.Rows) (SSOIdentity, error) {
	var i SSOIdentity
	err := rows.Scan(&i.ID, &i.WorkspaceID, &i.UserID, &i.ProviderID, &i.ExternalID, &i.Email, &i.Name, &i.CreatedAt, &i.UpdatedAt)
	if err != nil {
		return SSOIdentity{}, err
	}
	return i, nil
}
