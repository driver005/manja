package store

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
)

func (s *Store) CreateSyncProvider(ctx context.Context, provider SyncProvider) (string, error) {
	if provider.WorkspaceID == "" {
		return "", fmt.Errorf("workspace_id is required")
	}
	if provider.ProviderType != "imap" && provider.ProviderType != "smtp" && provider.ProviderType != "caldav" && provider.ProviderType != "google" && provider.ProviderType != "microsoft" {
		return "", fmt.Errorf("invalid provider_type %q", provider.ProviderType)
	}
	if provider.Name == "" {
		return "", fmt.Errorf("name is required")
	}
	if provider.Host == "" {
		return "", fmt.Errorf("host is required")
	}
	if provider.Port <= 0 {
		return "", fmt.Errorf("port is required")
	}
	if provider.Username == "" {
		return "", fmt.Errorf("username is required")
	}
	if provider.SyncIntervalMinutes <= 0 {
		provider.SyncIntervalMinutes = 15
	}
	if provider.Mailbox == "" {
		provider.Mailbox = "INBOX"
	}

	cols := []string{"workspace_id", "provider_type", "name", "enabled", "host", "port", "username", "password", "use_tls", "mailbox", "calendar_url", "sync_interval_minutes", "last_sync_status", "last_sync_error", "sync_cursor"}
	vals := []any{provider.WorkspaceID, provider.ProviderType, provider.Name, provider.Enabled, provider.Host, provider.Port, provider.Username, provider.Password, provider.UseTLS, nullableStr(provider.Mailbox), nullableStr(provider.CalendarURL), provider.SyncIntervalMinutes, nullableStr(provider.LastSyncStatus), provider.LastSyncError, nullableStr(provider.SyncCursor)}

	if provider.ID != "" {
		cols = append([]string{"id"}, cols...)
		vals = append([]any{provider.ID}, vals...)
	}

	placeholders := make([]string, len(cols))
	for i := range cols {
		placeholders[i] = fmt.Sprintf("$%d", i+1)
	}
	sql := fmt.Sprintf(`INSERT INTO sync_providers (%s) VALUES (%s) RETURNING id::text`,
		strings.Join(cols, ", "), strings.Join(placeholders, ", "))

	var id string
	err := s.pool.QueryRow(ctx, sql, vals...).Scan(&id)
	if err != nil {
		if isUniqueViolation(err) {
			return "", fmt.Errorf("sync provider already exists")
		}
		return "", fmt.Errorf("create sync provider: %w", err)
	}
	return id, nil
}

func (s *Store) GetSyncProvider(ctx context.Context, workspaceID, id string) (SyncProvider, error) {
	row := s.pool.QueryRow(ctx, `
		SELECT id::text, workspace_id::text, provider_type, name, enabled,
		       host, port, username, password, use_tls,
		       COALESCE(mailbox, ''), COALESCE(calendar_url, ''), sync_interval_minutes,
		       last_sync_at, COALESCE(last_sync_status, ''), last_sync_error, COALESCE(sync_cursor, ''),
		       created_at, updated_at
		FROM sync_providers
		WHERE workspace_id = $1 AND id = $2`, workspaceID, id)
	return scanSyncProvider(row)
}

func (s *Store) ListSyncProviders(ctx context.Context, workspaceID string) ([]SyncProvider, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT id::text, workspace_id::text, provider_type, name, enabled,
		       host, port, username, password, use_tls,
		       COALESCE(mailbox, ''), COALESCE(calendar_url, ''), sync_interval_minutes,
		       last_sync_at, COALESCE(last_sync_status, ''), last_sync_error, COALESCE(sync_cursor, ''),
		       created_at, updated_at
		FROM sync_providers
		WHERE workspace_id = $1
		ORDER BY created_at, name`, workspaceID)
	if err != nil {
		return nil, fmt.Errorf("list sync providers: %w", err)
	}
	defer rows.Close()

	out := make([]SyncProvider, 0)
	for rows.Next() {
		p, err := scanSyncProviderRows(rows)
		if err != nil {
			return nil, err
		}
		out = append(out, p)
	}
	return out, rows.Err()
}

func (s *Store) UpdateSyncProvider(ctx context.Context, workspaceID, id string, updates map[string]any) error {
	if len(updates) == 0 {
		return nil
	}
	allowed := map[string]string{
		"provider_type":         "provider_type",
		"ProviderType":          "provider_type",
		"name":                  "name",
		"Name":                  "name",
		"enabled":               "enabled",
		"Enabled":               "enabled",
		"host":                  "host",
		"Host":                  "host",
		"port":                  "port",
		"Port":                  "port",
		"username":              "username",
		"Username":              "username",
		"password":              "password",
		"Password":              "password",
		"use_tls":               "use_tls",
		"UseTLS":                "use_tls",
		"mailbox":               "mailbox",
		"Mailbox":               "mailbox",
		"calendar_url":          "calendar_url",
		"CalendarURL":           "calendar_url",
		"sync_interval_minutes": "sync_interval_minutes",
		"SyncIntervalMinutes":   "sync_interval_minutes",
		"last_sync_status":      "last_sync_status",
		"LastSyncStatus":        "last_sync_status",
		"last_sync_error":       "last_sync_error",
		"LastSyncError":         "last_sync_error",
		"sync_cursor":           "sync_cursor",
		"SyncCursor":            "sync_cursor",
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
		switch col {
		case "mailbox", "calendar_url", "sync_cursor", "last_sync_status":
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
	sql := fmt.Sprintf(`UPDATE sync_providers SET %s WHERE workspace_id = $%d AND id = $%d`,
		strings.Join(setClauses, ", "), i, i+1)
	tag, err := s.pool.Exec(ctx, sql, args...)
	if err != nil {
		return fmt.Errorf("update sync provider: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

func (s *Store) DeleteSyncProvider(ctx context.Context, workspaceID, id string) error {
	tag, err := s.pool.Exec(ctx, `DELETE FROM sync_providers WHERE workspace_id = $1 AND id = $2`, workspaceID, id)
	if err != nil {
		return fmt.Errorf("delete sync provider: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

func (s *Store) UpdateSyncProviderStatus(ctx context.Context, id string, lastSyncAt time.Time, status, errorMsg, cursor string) error {
	var ts any
	if !lastSyncAt.IsZero() {
		ts = lastSyncAt
	}
	_, err := s.pool.Exec(ctx, `
		UPDATE sync_providers
		SET last_sync_at = $2, last_sync_status = $3, last_sync_error = $4, sync_cursor = $5, updated_at = now()
		WHERE id = $1`, id, ts, nullableStr(status), errorMsg, nullableStr(cursor))
	if err != nil {
		return fmt.Errorf("update sync provider status: %w", err)
	}
	return nil
}

func (s *Store) CreateSyncedMessage(ctx context.Context, msg SyncedMessage) (string, error) {
	if msg.WorkspaceID == "" || msg.ProviderID == "" || msg.ExternalID == "" {
		return "", fmt.Errorf("workspace_id, provider_id, external_id are required")
	}
	if msg.OccurredAt.IsZero() {
		msg.OccurredAt = time.Now()
	}
	cols := []string{"workspace_id", "provider_id", "external_id", "subject", "from_address", "to_address", "body_preview", "occurred_at", "interaction_id"}
	vals := []any{msg.WorkspaceID, msg.ProviderID, msg.ExternalID, msg.Subject, msg.FromAddress, msg.ToAddress, msg.BodyPreview, msg.OccurredAt, nullableStr(msg.InteractionID)}
	if msg.ID != "" {
		cols = append([]string{"id"}, cols...)
		vals = append([]any{msg.ID}, vals...)
	}
	placeholders := make([]string, len(cols))
	for i := range cols {
		placeholders[i] = fmt.Sprintf("$%d", i+1)
	}
	sql := fmt.Sprintf(`INSERT INTO synced_messages (%s) VALUES (%s) RETURNING id::text`,
		strings.Join(cols, ", "), strings.Join(placeholders, ", "))
	var id string
	err := s.pool.QueryRow(ctx, sql, vals...).Scan(&id)
	if err != nil {
		if isUniqueViolation(err) {
			err2 := s.pool.QueryRow(ctx, `SELECT id::text FROM synced_messages WHERE provider_id = $1 AND external_id = $2`, msg.ProviderID, msg.ExternalID).Scan(&id)
			if err2 != nil {
				return "", fmt.Errorf("get existing synced message: %w", err2)
			}
			return id, nil
		}
		return "", fmt.Errorf("create synced message: %w", err)
	}
	return id, nil
}

func (s *Store) ListSyncedMessages(ctx context.Context, workspaceID string, limit int) ([]SyncedMessage, error) {
	if limit <= 0 {
		limit = 50
	}
	rows, err := s.pool.Query(ctx, `
		SELECT id::text, workspace_id::text, provider_id::text, external_id, subject, from_address, to_address, body_preview, occurred_at, COALESCE(interaction_id::text, ''), created_at
		FROM synced_messages
		WHERE workspace_id = $1
		ORDER BY occurred_at DESC
		LIMIT $2`, workspaceID, limit)
	if err != nil {
		return nil, fmt.Errorf("list synced messages: %w", err)
	}
	defer rows.Close()
	out := make([]SyncedMessage, 0)
	for rows.Next() {
		var m SyncedMessage
		if err := rows.Scan(&m.ID, &m.WorkspaceID, &m.ProviderID, &m.ExternalID, &m.Subject, &m.FromAddress, &m.ToAddress, &m.BodyPreview, &m.OccurredAt, &m.InteractionID, &m.CreatedAt); err != nil {
			return nil, err
		}
		out = append(out, m)
	}
	return out, rows.Err()
}

func (s *Store) CreateSyncedEvent(ctx context.Context, event SyncedEvent) (string, error) {
	if event.WorkspaceID == "" || event.ProviderID == "" || event.ExternalID == "" {
		return "", fmt.Errorf("workspace_id, provider_id, external_id are required")
	}
	if event.StartTime.IsZero() {
		event.StartTime = time.Now()
	}
	if event.EndTime.IsZero() {
		event.EndTime = event.StartTime
	}
	cols := []string{"workspace_id", "provider_id", "external_id", "title", "description", "start_time", "end_time", "location", "attendees", "interaction_id"}
	vals := []any{event.WorkspaceID, event.ProviderID, event.ExternalID, event.Title, event.Description, event.StartTime, event.EndTime, event.Location, event.Attendees, nullableStr(event.InteractionID)}
	if event.ID != "" {
		cols = append([]string{"id"}, cols...)
		vals = append([]any{event.ID}, vals...)
	}
	placeholders := make([]string, len(cols))
	for i := range cols {
		placeholders[i] = fmt.Sprintf("$%d", i+1)
	}
	sql := fmt.Sprintf(`INSERT INTO synced_events (%s) VALUES (%s) RETURNING id::text`,
		strings.Join(cols, ", "), strings.Join(placeholders, ", "))
	var id string
	err := s.pool.QueryRow(ctx, sql, vals...).Scan(&id)
	if err != nil {
		if isUniqueViolation(err) {
			err2 := s.pool.QueryRow(ctx, `SELECT id::text FROM synced_events WHERE provider_id = $1 AND external_id = $2`, event.ProviderID, event.ExternalID).Scan(&id)
			if err2 != nil {
				return "", fmt.Errorf("get existing synced event: %w", err2)
			}
			return id, nil
		}
		return "", fmt.Errorf("create synced event: %w", err)
	}
	return id, nil
}

func (s *Store) ListSyncedEvents(ctx context.Context, workspaceID string, limit int) ([]SyncedEvent, error) {
	if limit <= 0 {
		limit = 50
	}
	rows, err := s.pool.Query(ctx, `
		SELECT id::text, workspace_id::text, provider_id::text, external_id, title, description, start_time, end_time, location, attendees, COALESCE(interaction_id::text, ''), created_at
		FROM synced_events
		WHERE workspace_id = $1
		ORDER BY start_time DESC
		LIMIT $2`, workspaceID, limit)
	if err != nil {
		return nil, fmt.Errorf("list synced events: %w", err)
	}
	defer rows.Close()
	out := make([]SyncedEvent, 0)
	for rows.Next() {
		var e SyncedEvent
		if err := rows.Scan(&e.ID, &e.WorkspaceID, &e.ProviderID, &e.ExternalID, &e.Title, &e.Description, &e.StartTime, &e.EndTime, &e.Location, &e.Attendees, &e.InteractionID, &e.CreatedAt); err != nil {
			return nil, err
		}
		out = append(out, e)
	}
	return out, rows.Err()
}

func (s *Store) LinkMessageToInteraction(ctx context.Context, messageID, interactionID string) error {
	tag, err := s.pool.Exec(ctx, `UPDATE synced_messages SET interaction_id = $2 WHERE id = $1`, messageID, nullableStr(interactionID))
	if err != nil {
		return fmt.Errorf("link message: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

func (s *Store) LinkEventToInteraction(ctx context.Context, eventID, interactionID string) error {
	tag, err := s.pool.Exec(ctx, `UPDATE synced_events SET interaction_id = $2 WHERE id = $1`, eventID, nullableStr(interactionID))
	if err != nil {
		return fmt.Errorf("link event: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

func scanSyncProvider(row pgx.Row) (SyncProvider, error) {
	var p SyncProvider
	var lastSyncAt *time.Time
	var mailbox, calendarURL, cursor string
	err := row.Scan(&p.ID, &p.WorkspaceID, &p.ProviderType, &p.Name, &p.Enabled,
		&p.Host, &p.Port, &p.Username, &p.Password, &p.UseTLS,
		&mailbox, &calendarURL, &p.SyncIntervalMinutes,
		&lastSyncAt, &p.LastSyncStatus, &p.LastSyncError, &cursor,
		&p.CreatedAt, &p.UpdatedAt)
	if err != nil {
		if errors.Is(err, pgx.ErrNoRows) {
			return SyncProvider{}, ErrNotFound
		}
		return SyncProvider{}, err
	}
	p.Mailbox = mailbox
	p.CalendarURL = calendarURL
	p.SyncCursor = cursor
	if lastSyncAt != nil {
		p.LastSyncAt = *lastSyncAt
	}
	return p, nil
}

func scanSyncProviderRows(rows pgx.Rows) (SyncProvider, error) {
	var p SyncProvider
	var lastSyncAt *time.Time
	var mailbox, calendarURL, cursor string
	err := rows.Scan(&p.ID, &p.WorkspaceID, &p.ProviderType, &p.Name, &p.Enabled,
		&p.Host, &p.Port, &p.Username, &p.Password, &p.UseTLS,
		&mailbox, &calendarURL, &p.SyncIntervalMinutes,
		&lastSyncAt, &p.LastSyncStatus, &p.LastSyncError, &cursor,
		&p.CreatedAt, &p.UpdatedAt)
	if err != nil {
		return SyncProvider{}, err
	}
	p.Mailbox = mailbox
	p.CalendarURL = calendarURL
	p.SyncCursor = cursor
	if lastSyncAt != nil {
		p.LastSyncAt = *lastSyncAt
	}
	return p, nil
}
