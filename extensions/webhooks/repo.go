package webhooks

import (
	"context"
	"errors"
	"fmt"
	"time"

	"github.com/jackc/pgx/v5"

	"github.com/driver005/manja/pkg/extension"
)

// Endpoint is a workspace-scoped outbound webhook target.
type Endpoint struct {
	ID           string
	WorkspaceID  string
	Name         string
	URL          string
	EventPattern string
	Enabled      bool
	AllowLocal   bool
	CreatedAt    time.Time
	UpdatedAt    time.Time
}

// EndpointRepository is the persistence boundary used by the extension. All
// methods are scoped by workspaceID.
type EndpointRepository interface {
	ListEndpoints(ctx context.Context, workspaceID string) ([]Endpoint, error)
	ListEnabledEndpoints(ctx context.Context, workspaceID string) ([]Endpoint, error)
	CreateEndpoint(ctx context.Context, workspaceID, name, targetURL, eventPattern string, allowLocal bool) (Endpoint, error)
	GetEndpoint(ctx context.Context, workspaceID, id string) (Endpoint, bool, error)
	ToggleEndpoint(ctx context.Context, workspaceID, id string) (enabled bool, found bool, err error)
	DeleteEndpoint(ctx context.Context, workspaceID, id string) (found bool, err error)
}

type sqlRepository struct {
	storage extension.Storage
}

type rowScanner interface {
	Scan(dest ...any) error
}

func scanEndpoint(scanner rowScanner) (Endpoint, error) {
	var ep Endpoint
	err := scanner.Scan(
		&ep.ID, &ep.WorkspaceID, &ep.Name, &ep.URL, &ep.EventPattern,
		&ep.Enabled, &ep.AllowLocal, &ep.CreatedAt, &ep.UpdatedAt,
	)
	return ep, err
}

const endpointColumns = `id::text, workspace_id::text, name, url, event_pattern, enabled, allow_local, created_at, updated_at`

func (r sqlRepository) ListEndpoints(ctx context.Context, workspaceID string) ([]Endpoint, error) {
	rows, err := r.storage.Query(ctx, `
		SELECT `+endpointColumns+`
		FROM ext_webhooks.webhook_endpoints
		WHERE workspace_id = $1::uuid
		ORDER BY created_at DESC, id DESC`, workspaceID)
	if err != nil {
		return nil, fmt.Errorf("list webhook endpoints: %w", err)
	}
	defer rows.Close()
	endpoints := make([]Endpoint, 0)
	for rows.Next() {
		ep, err := scanEndpoint(rows)
		if err != nil {
			return nil, fmt.Errorf("scan webhook endpoint: %w", err)
		}
		endpoints = append(endpoints, ep)
	}
	if err := rows.Err(); err != nil {
		return nil, fmt.Errorf("list webhook endpoints: %w", err)
	}
	return endpoints, nil
}

func (r sqlRepository) ListEnabledEndpoints(ctx context.Context, workspaceID string) ([]Endpoint, error) {
	rows, err := r.storage.Query(ctx, `
		SELECT `+endpointColumns+`
		FROM ext_webhooks.webhook_endpoints
		WHERE workspace_id = $1::uuid AND enabled = true
		ORDER BY created_at ASC, id ASC`, workspaceID)
	if err != nil {
		return nil, fmt.Errorf("list enabled webhook endpoints: %w", err)
	}
	defer rows.Close()
	endpoints := make([]Endpoint, 0)
	for rows.Next() {
		ep, err := scanEndpoint(rows)
		if err != nil {
			return nil, fmt.Errorf("scan webhook endpoint: %w", err)
		}
		endpoints = append(endpoints, ep)
	}
	if err := rows.Err(); err != nil {
		return nil, fmt.Errorf("list enabled webhook endpoints: %w", err)
	}
	return endpoints, nil
}

func (r sqlRepository) CreateEndpoint(ctx context.Context, workspaceID, name, targetURL, eventPattern string, allowLocal bool) (Endpoint, error) {
	ep, err := scanEndpoint(r.storage.QueryRow(ctx, `
		INSERT INTO ext_webhooks.webhook_endpoints (workspace_id, name, url, event_pattern, enabled)
		VALUES ($1::uuid, $2, $3, $4, true)
		RETURNING `+endpointColumns, workspaceID, name, targetURL, eventPattern))
	if err != nil {
		return Endpoint{}, fmt.Errorf("create webhook endpoint: %w", err)
	}
	return ep, nil
}

func (r sqlRepository) GetEndpoint(ctx context.Context, workspaceID, id string) (Endpoint, bool, error) {
	ep, err := scanEndpoint(r.storage.QueryRow(ctx, `
		SELECT `+endpointColumns+`
		FROM ext_webhooks.webhook_endpoints
		WHERE workspace_id = $1::uuid AND id = $2::uuid`, workspaceID, id))
	if errors.Is(err, pgx.ErrNoRows) {
		return Endpoint{}, false, nil
	}
	if err != nil {
		return Endpoint{}, false, fmt.Errorf("get webhook endpoint: %w", err)
	}
	return ep, true, nil
}

func (r sqlRepository) ToggleEndpoint(ctx context.Context, workspaceID, id string) (bool, bool, error) {
	var enabled bool
	err := r.storage.QueryRow(ctx, `
		UPDATE ext_webhooks.webhook_endpoints
		SET enabled = NOT enabled, updated_at = now()
		WHERE workspace_id = $1::uuid AND id = $2::uuid
		RETURNING enabled`, workspaceID, id).Scan(&enabled)
	if errors.Is(err, pgx.ErrNoRows) {
		return false, false, nil
	}
	if err != nil {
		return false, false, fmt.Errorf("toggle webhook endpoint: %w", err)
	}
	return enabled, true, nil
}

func (r sqlRepository) DeleteEndpoint(ctx context.Context, workspaceID, id string) (bool, error) {
	tag, err := r.storage.Exec(ctx, `
		DELETE FROM ext_webhooks.webhook_endpoints
		WHERE workspace_id = $1::uuid AND id = $2::uuid`, workspaceID, id)
	if err != nil {
		return false, fmt.Errorf("delete webhook endpoint: %w", err)
	}
	return tag.RowsAffected() > 0, nil
}
