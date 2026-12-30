package store

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"time"

	"github.com/jackc/pgx/v5"
)

// ExtensionOverride stores an explicit per-workspace enable/disable choice.
type ExtensionOverride struct {
	ExtensionID string
	Enabled     bool
}

// DomainEvent is a claimed event delivered to extension handlers.
type DomainEvent struct {
	ID          int64
	WorkspaceID string
	ActorID     string
	Name        string
	EntityType  string
	EntityID    string
	Payload     map[string]any
	OccurredAt  time.Time
	Attempts    int
}

func (s *Store) ListExtensionOverrides(ctx context.Context, workspaceID string) (map[string]bool, error) {
	overrides := make(map[string]bool)
	rows, err := s.pool.Query(ctx, `SELECT extension_id, enabled FROM workspace_extensions WHERE workspace_id = $1`, workspaceID)
	if err != nil {
		return nil, fmt.Errorf("list extension overrides: %w", err)
	}
	defer rows.Close()
	for rows.Next() {
		var id string
		var enabled bool
		if err := rows.Scan(&id, &enabled); err != nil {
			return nil, err
		}
		overrides[id] = enabled
	}
	return overrides, rows.Err()
}

func (s *Store) SetExtensionEnabled(ctx context.Context, workspaceID, extensionID string, enabled bool) error {
	_, err := s.pool.Exec(ctx, `
		INSERT INTO workspace_extensions (workspace_id, extension_id, enabled, updated_at)
		VALUES ($1, $2, $3, now())
		ON CONFLICT (workspace_id, extension_id)
		DO UPDATE SET enabled = EXCLUDED.enabled, updated_at = now()`, workspaceID, extensionID, enabled)
	if err != nil {
		return fmt.Errorf("set extension enabled: %w", err)
	}
	return nil
}

// enqueueEvent inserts an outbox row using the caller's transaction so domain
// changes and their events commit atomically.
func enqueueEvent(ctx context.Context, q querier, workspaceID, actorID, name, entityType, entityID string, payload map[string]any) error {
	if payload == nil {
		payload = map[string]any{}
	}
	raw, err := json.Marshal(payload)
	if err != nil {
		return fmt.Errorf("encode event payload: %w", err)
	}
	_, err = q.Exec(ctx, `
		INSERT INTO domain_events (workspace_id, actor_id, name, entity_type, entity_id, payload)
		VALUES ($1, $2, $3, $4, $5, $6::jsonb)`,
		workspaceID, nullableID(actorID), name, entityType, nullableID(entityID), string(raw))
	if err != nil {
		return fmt.Errorf("enqueue event %s: %w", name, err)
	}
	return nil
}

// ClaimDueEvents leases a batch of due events. SKIP LOCKED allows multiple app
// instances to poll safely; a crashed worker's lease expires and the event retries.
func (s *Store) ClaimDueEvents(ctx context.Context, limit int, lease time.Duration) ([]DomainEvent, error) {
	if limit <= 0 {
		limit = 20
	}
	leaseSeconds := int(lease.Seconds())
	if leaseSeconds < 1 {
		leaseSeconds = 30
	}
	rows, err := s.pool.Query(ctx, `
		WITH due AS (
			SELECT id FROM domain_events
			WHERE processed_at IS NULL AND failed_at IS NULL
			  AND available_at <= now()
			  AND (locked_until IS NULL OR locked_until < now())
			ORDER BY id
			LIMIT $1
			FOR UPDATE SKIP LOCKED
		)
		UPDATE domain_events e
		SET locked_until = now() + make_interval(secs => $2)
		FROM due
		WHERE e.id = due.id
		RETURNING e.id, e.workspace_id::text, COALESCE(e.actor_id::text, ''), e.name, e.entity_type,
		          COALESCE(e.entity_id::text, ''), e.payload, e.created_at, e.attempts`, limit, leaseSeconds)
	if err != nil {
		return nil, fmt.Errorf("claim domain events: %w", err)
	}
	defer rows.Close()

	events := make([]DomainEvent, 0)
	for rows.Next() {
		var event DomainEvent
		var rawPayload []byte
		if err := rows.Scan(&event.ID, &event.WorkspaceID, &event.ActorID, &event.Name, &event.EntityType,
			&event.EntityID, &rawPayload, &event.OccurredAt, &event.Attempts); err != nil {
			return nil, err
		}
		event.Payload = map[string]any{}
		if len(rawPayload) > 0 {
			if err := json.Unmarshal(rawPayload, &event.Payload); err != nil {
				return nil, fmt.Errorf("decode event %d payload: %w", event.ID, err)
			}
		}
		events = append(events, event)
	}
	return events, rows.Err()
}

func (s *Store) CompleteEvent(ctx context.Context, id int64) error {
	_, err := s.pool.Exec(ctx, `
		UPDATE domain_events
		SET processed_at = now(), locked_until = NULL, last_error = '', attempts = attempts + 1
		WHERE id = $1`, id)
	return err
}

// FailEvent records an error and schedules a retry with capped exponential
// backoff. Once maxAttempts is reached the event is marked failed and not retried.
func (s *Store) FailEvent(ctx context.Context, id int64, message string, maxAttempts int) error {
	if maxAttempts <= 0 {
		maxAttempts = 8
	}
	if len([]rune(message)) > 1000 {
		message = string([]rune(message)[:1000])
	}
	_, err := s.pool.Exec(ctx, `
		UPDATE domain_events
		SET attempts = attempts + 1,
		    last_error = $2,
		    locked_until = NULL,
		    failed_at = CASE WHEN attempts + 1 >= $3 THEN now() ELSE failed_at END,
		    available_at = CASE WHEN attempts + 1 >= $3 THEN available_at
		                        ELSE now() + make_interval(secs => LEAST(3600, 5 * POWER(2, LEAST(attempts, 8)))::double precision) END
		WHERE id = $1`, id, message, maxAttempts)
	return err
}

func (s *Store) PruneEvents(ctx context.Context, retention time.Duration) (int64, error) {
	seconds := int64(retention.Seconds())
	if seconds < 60 {
		seconds = 60
	}
	tag, err := s.pool.Exec(ctx, `
		DELETE FROM domain_events
		WHERE (processed_at IS NOT NULL AND processed_at < now() - make_interval(secs => $1))
		   OR (failed_at IS NOT NULL AND failed_at < now() - make_interval(secs => $1))`, float64(seconds))
	if err != nil {
		return 0, err
	}
	return tag.RowsAffected(), nil
}

// AddNoteOnce adds a note at most once for an idempotency key. It is used by
// event-driven extensions where at-least-once delivery can repeat a handler.
func (s *Store) AddNoteOnce(ctx context.Context, workspaceID, actorID, opportunityID, body, idempotencyKey string) error {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	companyID, personID, opportunity, err := relationTargets(ctx, tx, workspaceID, "opportunity", opportunityID)
	if err != nil {
		return err
	}
	tag, err := tx.Exec(ctx, `
		INSERT INTO notes (workspace_id, author_id, body, opportunity_id, idempotency_key)
		VALUES ($1, $2, $3, $4, $5)
		ON CONFLICT (workspace_id, idempotency_key) WHERE idempotency_key IS NOT NULL DO NOTHING`,
		workspaceID, nullableID(actorID), body, opportunity, idempotencyKey)
	if err != nil {
		return fmt.Errorf("add idempotent note: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return tx.Commit(ctx)
	}
	if err := logActivity(ctx, tx, workspaceID, actorID, "note_added", "added a note", companyID, personID, opportunity); err != nil {
		return err
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, "note.added", "note", "", map[string]any{"opportunity_id": opportunityID, "body": body}); err != nil {
		return err
	}
	return tx.Commit(ctx)
}

// NoteExists reports whether an idempotent note already exists (used by tests).
func (s *Store) NoteExists(ctx context.Context, workspaceID, idempotencyKey string) (bool, error) {
	var exists bool
	err := s.pool.QueryRow(ctx, `
		SELECT EXISTS (SELECT 1 FROM notes WHERE workspace_id = $1 AND idempotency_key = $2)`,
		workspaceID, idempotencyKey).Scan(&exists)
	if errors.Is(err, pgx.ErrNoRows) {
		return false, nil
	}
	return exists, err
}
