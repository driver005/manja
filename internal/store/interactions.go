package store

import (
	"context"
	"errors"
	"fmt"
	"time"

	"github.com/jackc/pgx/v5"
)

func nullableStr(s string) any {
	if s == "" {
		return nil
	}
	return s
}

func (s *Store) ListInteractions(ctx context.Context, workspaceID, entityType, entityID string, limit int) ([]Interaction, error) {
	if limit <= 0 {
		limit = 50
	}
	rows, err := s.pool.Query(ctx, `
		SELECT i.id::text, i.workspace_id::text, i.entity_type, i.entity_id::text,
		       i.interaction_type, COALESCE(i.direction, ''),
		       i.subject, i.body, i.from_address, i.to_address,
		       i.occurred_at, i.duration_minutes, COALESCE(i.provider, ''), COALESCE(i.external_id, ''),
		       COALESCE(i.created_by::text, ''), COALESCE(u.name, ''), i.created_at
		FROM interactions i
		LEFT JOIN users u ON u.id = i.created_by
		WHERE i.workspace_id = $1 AND i.entity_type = $2 AND i.entity_id = $3
		ORDER BY i.occurred_at DESC
		LIMIT $4`, workspaceID, entityType, entityID, limit)
	if err != nil {
		return nil, fmt.Errorf("list interactions: %w", err)
	}
	defer rows.Close()
	out := make([]Interaction, 0)
	for rows.Next() {
		var in Interaction
		if err := rows.Scan(&in.ID, &in.WorkspaceID, &in.EntityType, &in.EntityID,
			&in.InteractionType, &in.Direction, &in.Subject, &in.Body, &in.FromAddress, &in.ToAddress,
			&in.OccurredAt, &in.DurationMinutes, &in.Provider, &in.ExternalID,
			&in.CreatedBy, &in.CreatedByName, &in.CreatedAt); err != nil {
			return nil, err
		}
		out = append(out, in)
	}
	return out, rows.Err()
}

func (s *Store) CreateInteraction(ctx context.Context, workspaceID, entityType, entityID, interactionType, direction, subject, body, fromAddress, toAddress string, occurredAt time.Time, durationMinutes *int, provider, externalID string, createdBy string) (string, error) {
	if entityType != "company" && entityType != "person" && entityType != "opportunity" {
		return "", fmt.Errorf("invalid entity type %q", entityType)
	}
	if interactionType != "email" && interactionType != "meeting" && interactionType != "call" && interactionType != "note" {
		return "", fmt.Errorf("invalid interaction type %q", interactionType)
	}
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return "", err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	if err := entityExists(ctx, tx, workspaceID, entityType, entityID); err != nil {
		return "", err
	}

	if occurredAt.IsZero() {
		occurredAt = time.Now()
	}
	if provider == "" {
		provider = "manual"
	}
	var dir any
	if direction == "" {
		dir = nil
	} else {
		dir = direction
	}
	var id string
	err = tx.QueryRow(ctx, `
		INSERT INTO interactions (workspace_id, entity_type, entity_id, interaction_type, direction, subject, body, from_address, to_address, occurred_at, duration_minutes, provider, external_id, created_by)
		VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)
		RETURNING id::text`,
		workspaceID, entityType, entityID, interactionType, dir, subject, body, fromAddress, toAddress, occurredAt, durationMinutes, provider, nullableStr(externalID), nullableID(createdBy),
	).Scan(&id)
	if err != nil {
		return "", fmt.Errorf("create interaction: %w", err)
	}
	if err := tx.Commit(ctx); err != nil {
		return "", err
	}
	return id, nil
}

func (s *Store) GetInteraction(ctx context.Context, workspaceID, id string) (Interaction, error) {
	var in Interaction
	err := s.pool.QueryRow(ctx, `
		SELECT i.id::text, i.workspace_id::text, i.entity_type, i.entity_id::text,
		       i.interaction_type, COALESCE(i.direction, ''),
		       i.subject, i.body, i.from_address, i.to_address,
		       i.occurred_at, i.duration_minutes, COALESCE(i.provider, ''), COALESCE(i.external_id, ''),
		       COALESCE(i.created_by::text, ''), COALESCE(u.name, ''), i.created_at
		FROM interactions i
		LEFT JOIN users u ON u.id = i.created_by
		WHERE i.id = $1 AND i.workspace_id = $2`, id, workspaceID).Scan(
		&in.ID, &in.WorkspaceID, &in.EntityType, &in.EntityID,
		&in.InteractionType, &in.Direction, &in.Subject, &in.Body, &in.FromAddress, &in.ToAddress,
		&in.OccurredAt, &in.DurationMinutes, &in.Provider, &in.ExternalID,
		&in.CreatedBy, &in.CreatedByName, &in.CreatedAt)
	if errors.Is(err, pgx.ErrNoRows) {
		return Interaction{}, ErrNotFound
	}
	if err != nil {
		return Interaction{}, fmt.Errorf("get interaction: %w", err)
	}
	return in, nil
}

func (s *Store) DeleteInteraction(ctx context.Context, workspaceID, id string) error {
	tag, err := s.pool.Exec(ctx, `DELETE FROM interactions WHERE id = $1 AND workspace_id = $2`, id, workspaceID)
	if err != nil {
		return fmt.Errorf("delete interaction: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

func (s *Store) ListRecentInteractions(ctx context.Context, workspaceID string, limit int) ([]Interaction, error) {
	if limit <= 0 {
		limit = 20
	}
	rows, err := s.pool.Query(ctx, `
		SELECT i.id::text, i.workspace_id::text, i.entity_type, i.entity_id::text,
		       i.interaction_type, COALESCE(i.direction, ''),
		       i.subject, i.body, i.from_address, i.to_address,
		       i.occurred_at, i.duration_minutes, COALESCE(i.provider, ''), COALESCE(i.external_id, ''),
		       COALESCE(i.created_by::text, ''), COALESCE(u.name, ''), i.created_at
		FROM interactions i
		LEFT JOIN users u ON u.id = i.created_by
		WHERE i.workspace_id = $1
		ORDER BY i.occurred_at DESC
		LIMIT $2`, workspaceID, limit)
	if err != nil {
		return nil, fmt.Errorf("list recent interactions: %w", err)
	}
	defer rows.Close()
	out := make([]Interaction, 0)
	for rows.Next() {
		var in Interaction
		if err := rows.Scan(&in.ID, &in.WorkspaceID, &in.EntityType, &in.EntityID,
			&in.InteractionType, &in.Direction, &in.Subject, &in.Body, &in.FromAddress, &in.ToAddress,
			&in.OccurredAt, &in.DurationMinutes, &in.Provider, &in.ExternalID,
			&in.CreatedBy, &in.CreatedByName, &in.CreatedAt); err != nil {
			return nil, err
		}
		out = append(out, in)
	}
	return out, rows.Err()
}
