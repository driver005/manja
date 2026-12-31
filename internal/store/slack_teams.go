package store

import (
	"context"
	"fmt"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
)

func (s *Store) CreateSlackTeamsConfig(ctx context.Context, config SlackTeamsConfig) (string, error) {
	if config.WorkspaceID == "" {
		return "", fmt.Errorf("workspace_id is required")
	}
	if config.ProviderType != "slack" && config.ProviderType != "teams" {
		return "", fmt.Errorf("invalid provider_type %q", config.ProviderType)
	}
	if config.Name == "" {
		return "", fmt.Errorf("name is required")
	}
	if config.WebhookURL == "" {
		return "", fmt.Errorf("webhook_url is required")
	}
	// Apply DB defaults when caller leaves all notification flags unset.
	if !config.NotifyOnNewCompany && !config.NotifyOnNewPerson && !config.NotifyOnNewOpportunity && !config.NotifyOnStageChange && !config.NotifyOnTaskDue && !config.NotifyOnNoteAdded {
		config.NotifyOnNewCompany = true
		config.NotifyOnNewPerson = true
		config.NotifyOnNewOpportunity = true
		config.NotifyOnStageChange = true
		config.NotifyOnTaskDue = true
		config.NotifyOnNoteAdded = false
	}

	cols := []string{"workspace_id", "provider_type", "name", "enabled", "webhook_url", "bot_token", "channel_id", "notify_on_new_company", "notify_on_new_person", "notify_on_new_opportunity", "notify_on_stage_change", "notify_on_task_due", "notify_on_note_added", "last_notification_at"}
	vals := []any{config.WorkspaceID, config.ProviderType, config.Name, config.Enabled, config.WebhookURL, nullableStr(config.BotToken), nullableStr(config.ChannelID), config.NotifyOnNewCompany, config.NotifyOnNewPerson, config.NotifyOnNewOpportunity, config.NotifyOnStageChange, config.NotifyOnTaskDue, config.NotifyOnNoteAdded, nullableTime(config.LastNotificationAt)}

	if config.ID != "" {
		cols = append([]string{"id"}, cols...)
		vals = append([]any{config.ID}, vals...)
	}

	placeholders := make([]string, len(cols))
	for i := range cols {
		placeholders[i] = fmt.Sprintf("$%d", i+1)
	}
	sql := fmt.Sprintf(`INSERT INTO slack_teams_configs (%s) VALUES (%s) RETURNING id::text`,
		strings.Join(cols, ", "), strings.Join(placeholders, ", "))

	var id string
	err := s.pool.QueryRow(ctx, sql, vals...).Scan(&id)
	if err != nil {
		if isUniqueViolation(err) {
			return "", fmt.Errorf("slack/teams config already exists")
		}
		return "", fmt.Errorf("create slack/teams config: %w", err)
	}
	return id, nil
}

func nullableTime(t time.Time) any {
	if t.IsZero() {
		return nil
	}
	return t
}

func (s *Store) GetSlackTeamsConfig(ctx context.Context, workspaceID, id string) (SlackTeamsConfig, error) {
	row := s.pool.QueryRow(ctx, `
		SELECT id::text, workspace_id::text, provider_type, name, enabled,
		       webhook_url, COALESCE(bot_token, ''), COALESCE(channel_id, ''),
		       notify_on_new_company, notify_on_new_person, notify_on_new_opportunity, notify_on_stage_change, notify_on_task_due, notify_on_note_added,
		       last_notification_at, created_at, updated_at
		FROM slack_teams_configs
		WHERE workspace_id = $1 AND id = $2`, workspaceID, id)
	return scanSlackTeamsConfig(row)
}

func (s *Store) ListSlackTeamsConfigs(ctx context.Context, workspaceID string) ([]SlackTeamsConfig, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT id::text, workspace_id::text, provider_type, name, enabled,
		       webhook_url, COALESCE(bot_token, ''), COALESCE(channel_id, ''),
		       notify_on_new_company, notify_on_new_person, notify_on_new_opportunity, notify_on_stage_change, notify_on_task_due, notify_on_note_added,
		       last_notification_at, created_at, updated_at
		FROM slack_teams_configs
		WHERE workspace_id = $1
		ORDER BY created_at, name`, workspaceID)
	if err != nil {
		return nil, fmt.Errorf("list slack/teams configs: %w", err)
	}
	defer rows.Close()

	out := make([]SlackTeamsConfig, 0)
	for rows.Next() {
		c, err := scanSlackTeamsConfigRows(rows)
		if err != nil {
			return nil, err
		}
		out = append(out, c)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	return out, nil
}

func (s *Store) UpdateSlackTeamsConfig(ctx context.Context, workspaceID, id string, updates map[string]any) error {
	if len(updates) == 0 {
		return nil
	}
	allowed := map[string]string{
		"provider_type":             "provider_type",
		"ProviderType":              "provider_type",
		"name":                      "name",
		"Name":                      "name",
		"enabled":                   "enabled",
		"Enabled":                   "enabled",
		"webhook_url":               "webhook_url",
		"WebhookURL":                "webhook_url",
		"bot_token":                 "bot_token",
		"BotToken":                  "bot_token",
		"channel_id":                "channel_id",
		"ChannelID":                 "channel_id",
		"notify_on_new_company":     "notify_on_new_company",
		"NotifyOnNewCompany":        "notify_on_new_company",
		"notify_on_new_person":      "notify_on_new_person",
		"NotifyOnNewPerson":         "notify_on_new_person",
		"notify_on_new_opportunity": "notify_on_new_opportunity",
		"NotifyOnNewOpportunity":    "notify_on_new_opportunity",
		"notify_on_stage_change":    "notify_on_stage_change",
		"NotifyOnStageChange":       "notify_on_stage_change",
		"notify_on_task_due":        "notify_on_task_due",
		"NotifyOnTaskDue":           "notify_on_task_due",
		"notify_on_note_added":      "notify_on_note_added",
		"NotifyOnNoteAdded":         "notify_on_note_added",
		"last_notification_at":      "last_notification_at",
		"LastNotificationAt":        "last_notification_at",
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
		case "bot_token", "channel_id":
			if vs, ok := v.(string); ok && vs == "" {
				args = append(args, nil)
			} else {
				args = append(args, v)
			}
		case "last_notification_at":
			if t, ok := v.(time.Time); ok {
				args = append(args, nullableTime(t))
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
	sql := fmt.Sprintf(`UPDATE slack_teams_configs SET %s WHERE workspace_id = $%d AND id = $%d`,
		strings.Join(setClauses, ", "), i, i+1)
	tag, err := s.pool.Exec(ctx, sql, args...)
	if err != nil {
		return fmt.Errorf("update slack/teams config: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

func (s *Store) DeleteSlackTeamsConfig(ctx context.Context, workspaceID, id string) error {
	tag, err := s.pool.Exec(ctx, `DELETE FROM slack_teams_configs WHERE workspace_id = $1 AND id = $2`, workspaceID, id)
	if err != nil {
		return fmt.Errorf("delete slack/teams config: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

func scanSlackTeamsConfig(row pgx.Row) (SlackTeamsConfig, error) {
	var c SlackTeamsConfig
	var lastNotif *time.Time
	err := row.Scan(&c.ID, &c.WorkspaceID, &c.ProviderType, &c.Name, &c.Enabled,
		&c.WebhookURL, &c.BotToken, &c.ChannelID,
		&c.NotifyOnNewCompany, &c.NotifyOnNewPerson, &c.NotifyOnNewOpportunity, &c.NotifyOnStageChange, &c.NotifyOnTaskDue, &c.NotifyOnNoteAdded,
		&lastNotif, &c.CreatedAt, &c.UpdatedAt)
	if err != nil {
		if err == pgx.ErrNoRows {
			return SlackTeamsConfig{}, ErrNotFound
		}
		return SlackTeamsConfig{}, fmt.Errorf("scan slack/teams config: %w", err)
	}
	if lastNotif != nil {
		c.LastNotificationAt = *lastNotif
	}
	return c, nil
}

func scanSlackTeamsConfigRows(rows pgx.Rows) (SlackTeamsConfig, error) {
	var c SlackTeamsConfig
	var lastNotif *time.Time
	err := rows.Scan(&c.ID, &c.WorkspaceID, &c.ProviderType, &c.Name, &c.Enabled,
		&c.WebhookURL, &c.BotToken, &c.ChannelID,
		&c.NotifyOnNewCompany, &c.NotifyOnNewPerson, &c.NotifyOnNewOpportunity, &c.NotifyOnStageChange, &c.NotifyOnTaskDue, &c.NotifyOnNoteAdded,
		&lastNotif, &c.CreatedAt, &c.UpdatedAt)
	if err != nil {
		return SlackTeamsConfig{}, err
	}
	if lastNotif != nil {
		c.LastNotificationAt = *lastNotif
	}
	return c, nil
}

// Messages

func (s *Store) CreateSlackTeamsMessage(ctx context.Context, msg SlackTeamsMessage) (string, error) {
	if msg.WorkspaceID == "" {
		return "", fmt.Errorf("workspace_id is required")
	}
	if msg.ConfigID == "" {
		return "", fmt.Errorf("config_id is required")
	}
	if msg.MessageType == "" {
		return "", fmt.Errorf("message_type is required")
	}
	if msg.Status == "" {
		msg.Status = "pending"
	}
	if msg.ErrorMessage == "" {
		// keep default
	}

	cols := []string{"workspace_id", "config_id", "channel", "message_type", "content", "external_message_id", "status", "error_message"}
	vals := []any{msg.WorkspaceID, msg.ConfigID, msg.Channel, msg.MessageType, msg.Content, nullableStr(msg.ExternalMessageID), msg.Status, msg.ErrorMessage}

	if msg.ID != "" {
		cols = append([]string{"id"}, cols...)
		vals = append([]any{msg.ID}, vals...)
	}

	placeholders := make([]string, len(cols))
	for i := range cols {
		placeholders[i] = fmt.Sprintf("$%d", i+1)
	}
	sql := fmt.Sprintf(`INSERT INTO slack_teams_messages (%s) VALUES (%s) RETURNING id::text`,
		strings.Join(cols, ", "), strings.Join(placeholders, ", "))

	var id string
	err := s.pool.QueryRow(ctx, sql, vals...).Scan(&id)
	if err != nil {
		return "", fmt.Errorf("create slack/teams message: %w", err)
	}
	return id, nil
}

func (s *Store) ListSlackTeamsMessages(ctx context.Context, workspaceID, configID string, limit int) ([]SlackTeamsMessage, error) {
	if limit <= 0 {
		limit = 50
	}
	rows, err := s.pool.Query(ctx, `
		SELECT id::text, workspace_id::text, config_id::text, channel, message_type, content,
		       COALESCE(external_message_id, ''), status, error_message, created_at
		FROM slack_teams_messages
		WHERE workspace_id = $1 AND config_id = $2
		ORDER BY created_at DESC
		LIMIT $3`, workspaceID, configID, limit)
	if err != nil {
		return nil, fmt.Errorf("list slack/teams messages: %w", err)
	}
	defer rows.Close()

	out := make([]SlackTeamsMessage, 0)
	for rows.Next() {
		var m SlackTeamsMessage
		if err := rows.Scan(&m.ID, &m.WorkspaceID, &m.ConfigID, &m.Channel, &m.MessageType, &m.Content, &m.ExternalMessageID, &m.Status, &m.ErrorMessage, &m.CreatedAt); err != nil {
			return nil, err
		}
		out = append(out, m)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	return out, nil
}

func (s *Store) UpdateSlackTeamsMessageStatus(ctx context.Context, id, status, externalID, errorMsg string) error {
	tag, err := s.pool.Exec(ctx, `
		UPDATE slack_teams_messages
		SET status = $2, external_message_id = COALESCE(NULLIF($3, ''), external_message_id), error_message = $4
		WHERE id = $1`,
		id, status, externalID, errorMsg)
	if err != nil {
		return fmt.Errorf("update slack/teams message status: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}
