package store

import (
	"context"
	"errors"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
)

// SavedViewLink is the light-weight view reference embedded in list pages.
type SavedViewLink struct {
	ID     string
	Name   string
	Shared bool
}

// SavedView is a saved view loaded for application to a core list page.
type SavedView struct {
	ID         string
	Name       string
	EntityType string
	Search     string
	Sort       string
	Filters    []byte
}

// ListSavedViewsForEntity lists saved views visible to the user for one entity
// type. It returns an empty list when the saved-views extension schema has not
// been migrated yet.
func (s *Store) ListSavedViewsForEntity(ctx context.Context, workspaceID, userID, entityType string) ([]SavedViewLink, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT id::text, name, shared
		FROM ext_saved_views.saved_views
		WHERE workspace_id = $1::uuid AND entity_type = $3
		  AND (shared = true OR owner_id = $2::uuid)
		ORDER BY lower(name), created_at`, workspaceID, userID, entityType)
	if err != nil {
		var pgErr *pgconn.PgError
		if errors.As(err, &pgErr) && pgErr.Code == "42P01" {
			return nil, nil
		}
		return nil, err
	}
	defer rows.Close()
	views := make([]SavedViewLink, 0)
	for rows.Next() {
		var view SavedViewLink
		if err := rows.Scan(&view.ID, &view.Name, &view.Shared); err != nil {
			return nil, err
		}
		views = append(views, view)
	}
	return views, rows.Err()
}

// GetSavedViewForUser loads one saved view visible to the user. It returns nil
// when the schema is absent or the view is not visible in the workspace.
func (s *Store) GetSavedViewForUser(ctx context.Context, workspaceID, userID, id string) (*SavedView, error) {
	var view SavedView
	err := s.pool.QueryRow(ctx, `
		SELECT id::text, name, entity_type, search, sort, COALESCE(filters, '{}'::jsonb)
		FROM ext_saved_views.saved_views
		WHERE workspace_id = $1::uuid AND id::text = $2
		  AND (shared = true OR owner_id = $3::uuid)`, workspaceID, id, userID).
		Scan(&view.ID, &view.Name, &view.EntityType, &view.Search, &view.Sort, &view.Filters)
	if err != nil {
		var pgErr *pgconn.PgError
		if errors.As(err, &pgErr) && pgErr.Code == "42P01" {
			return nil, nil
		}
		if errors.Is(err, pgx.ErrNoRows) {
			return nil, nil
		}
		return nil, err
	}
	return &view, nil
}
