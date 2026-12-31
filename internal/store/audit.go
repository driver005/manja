package store

import (
	"context"
	"encoding/csv"
	"encoding/json"
	"fmt"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
)

func jsonbParam(m map[string]any) (any, error) {
	if m == nil {
		return nil, nil
	}
	raw, err := json.Marshal(m)
	if err != nil {
		return nil, fmt.Errorf("encode snapshot: %w", err)
	}
	return string(raw), nil
}

func (s *Store) CreateAuditEvent(ctx context.Context, workspaceID, actorID, actorName, action, entityType, entityID, entityName string, before, after map[string]any, ipAddress, userAgent string) (string, error) {
	beforeParam, err := jsonbParam(before)
	if err != nil {
		return "", err
	}
	afterParam, err := jsonbParam(after)
	if err != nil {
		return "", err
	}
	var id string
	err = s.pool.QueryRow(ctx, `
		INSERT INTO audit_events (workspace_id, actor_id, actor_name, action, entity_type, entity_id, entity_name, before_snapshot, after_snapshot, ip_address, user_agent)
		VALUES ($1, $2, $3, $4, $5, $6, $7, $8::jsonb, $9::jsonb, $10, $11)
		RETURNING id::text`,
		workspaceID, nullableID(actorID), actorName, action, entityType, entityID, entityName, beforeParam, afterParam, ipAddress, userAgent,
	).Scan(&id)
	if err != nil {
		return "", fmt.Errorf("create audit event: %w", err)
	}
	return id, nil
}

func scanAuditEvent(rows pgx.Rows) (AuditEvent, error) {
	var ae AuditEvent
	var actorID string
	var beforeRaw, afterRaw []byte
	err := rows.Scan(&ae.ID, &ae.WorkspaceID, &actorID, &ae.ActorName, &ae.Action, &ae.EntityType, &ae.EntityID, &ae.EntityName, &beforeRaw, &afterRaw, &ae.IPAddress, &ae.UserAgent, &ae.CreatedAt)
	if err != nil {
		return AuditEvent{}, err
	}
	ae.ActorID = actorID
	if len(beforeRaw) > 0 {
		m := map[string]any{}
		if err := json.Unmarshal(beforeRaw, &m); err != nil {
			return AuditEvent{}, fmt.Errorf("decode before snapshot: %w", err)
		}
		ae.BeforeSnapshot = m
	}
	if len(afterRaw) > 0 {
		m := map[string]any{}
		if err := json.Unmarshal(afterRaw, &m); err != nil {
			return AuditEvent{}, fmt.Errorf("decode after snapshot: %w", err)
		}
		ae.AfterSnapshot = m
	}
	return ae, nil
}

func buildAuditWhere(workspaceID string, filters AuditEventFilter) (string, []any) {
	args := []any{workspaceID}
	where := "WHERE a.workspace_id = $1"
	add := func(cond string, val any) {
		args = append(args, val)
		where += fmt.Sprintf(" AND "+cond, len(args))
	}
	if filters.ActorID != "" {
		add("a.actor_id = $%d::uuid", filters.ActorID)
	}
	if filters.EntityType != "" {
		add("a.entity_type = $%d", filters.EntityType)
	}
	if filters.Action != "" {
		add("a.action = $%d", filters.Action)
	}
	if filters.DateFrom != "" {
		add("a.created_at >= $%d::timestamptz", filters.DateFrom)
	}
	if filters.DateTo != "" {
		add("a.created_at <= $%d::timestamptz", filters.DateTo)
	}
	if filters.Search != "" {
		args = append(args, "%"+filters.Search+"%")
		where += fmt.Sprintf(" AND (a.entity_name ILIKE $%d OR a.actor_name ILIKE $%d)", len(args), len(args))
	}
	return where, args
}

func (s *Store) ListAuditEvents(ctx context.Context, workspaceID string, filters AuditEventFilter, limit, offset int) ([]AuditEvent, int, error) {
	if limit <= 0 {
		limit = 50
	}
	if offset < 0 {
		offset = 0
	}
	where, args := buildAuditWhere(workspaceID, filters)

	// count
	var total int
	countSQL := "SELECT COUNT(*) FROM audit_events a " + where
	if err := s.pool.QueryRow(ctx, countSQL, args...).Scan(&total); err != nil {
		return nil, 0, fmt.Errorf("count audit events: %w", err)
	}

	args = append(args, limit, offset)
	sql := `
		SELECT a.id::text, a.workspace_id::text, COALESCE(a.actor_id::text, ''),
		       a.actor_name, a.action, a.entity_type, a.entity_id, a.entity_name,
		       a.before_snapshot, a.after_snapshot, a.ip_address, a.user_agent, a.created_at
		FROM audit_events a ` + where + `
		ORDER BY a.created_at DESC, a.id DESC
		LIMIT $` + fmt.Sprintf("%d", len(args)-1) + ` OFFSET $` + fmt.Sprintf("%d", len(args))
	rows, err := s.pool.Query(ctx, sql, args...)
	if err != nil {
		return nil, 0, fmt.Errorf("list audit events: %w", err)
	}
	defer rows.Close()
	out := make([]AuditEvent, 0)
	for rows.Next() {
		ae, err := scanAuditEvent(rows)
		if err != nil {
			return nil, 0, err
		}
		out = append(out, ae)
	}
	if err := rows.Err(); err != nil {
		return nil, 0, err
	}
	return out, total, nil
}

func snapshotCSV(m map[string]any) string {
	if m == nil {
		return ""
	}
	raw, err := json.Marshal(m)
	if err != nil {
		return ""
	}
	return string(raw)
}

func (s *Store) ExportAuditEventsCSV(ctx context.Context, workspaceID string, filters AuditEventFilter) (string, error) {
	where, args := buildAuditWhere(workspaceID, filters)
	sql := `
		SELECT a.id::text, a.workspace_id::text, COALESCE(a.actor_id::text, ''),
		       a.actor_name, a.action, a.entity_type, a.entity_id, a.entity_name,
		       a.before_snapshot, a.after_snapshot, a.ip_address, a.user_agent, a.created_at
		FROM audit_events a ` + where + `
		ORDER BY a.created_at DESC, a.id DESC`
	rows, err := s.pool.Query(ctx, sql, args...)
	if err != nil {
		return "", fmt.Errorf("export audit events: %w", err)
	}
	defer rows.Close()

	var buf strings.Builder
	w := csv.NewWriter(&buf)
	if err := w.Write([]string{"id", "workspace_id", "actor_id", "actor_name", "action", "entity_type", "entity_id", "entity_name", "before_snapshot", "after_snapshot", "ip_address", "user_agent", "created_at"}); err != nil {
		return "", err
	}
	for rows.Next() {
		ae, err := scanAuditEvent(rows)
		if err != nil {
			return "", err
		}
		record := []string{
			ae.ID,
			ae.WorkspaceID,
			ae.ActorID,
			ae.ActorName,
			ae.Action,
			ae.EntityType,
			ae.EntityID,
			ae.EntityName,
			snapshotCSV(ae.BeforeSnapshot),
			snapshotCSV(ae.AfterSnapshot),
			ae.IPAddress,
			ae.UserAgent,
			ae.CreatedAt.UTC().Format(time.RFC3339),
		}
		if err := w.Write(record); err != nil {
			return "", err
		}
	}
	if err := rows.Err(); err != nil {
		return "", err
	}
	w.Flush()
	if err := w.Error(); err != nil {
		return "", err
	}
	return buf.String(), nil
}
