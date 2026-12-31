package savedviews

import (
	"context"
	"errors"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"

	"github.com/driver005/manja/pkg/extension"
)

const migrationSQL = `
CREATE TABLE saved_views (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL,
    owner_id uuid,
    name text NOT NULL,
    entity_type text NOT NULL CHECK (entity_type IN ('company', 'person', 'opportunity')),
    search text NOT NULL DEFAULT '',
    sort text NOT NULL DEFAULT '',
    shared boolean NOT NULL DEFAULT false,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX saved_views_workspace_idx
    ON saved_views (workspace_id, shared, owner_id);

CREATE UNIQUE INDEX saved_views_owner_name_uidx
    ON saved_views (workspace_id, owner_id, lower(name))
    WHERE owner_id IS NOT NULL;
`

const richFiltersMigrationSQL = `
ALTER TABLE saved_views
    ADD COLUMN IF NOT EXISTS filters jsonb NOT NULL DEFAULT '{}'::jsonb;
`

var (
	ErrNotFound      = errors.New("saved view not found")
	ErrDuplicateName = errors.New("saved view name already exists")
)

// View is one saved record filter owned by a workspace user.
type View struct {
	ID          string
	WorkspaceID string
	OwnerID     string
	Name        string
	EntityType  string
	Search      string
	Sort        string
	Shared      bool
	Filters     Filters
	CreatedAt   time.Time
	UpdatedAt   time.Time
}

// Repository stores saved views for the extension.
type Repository interface {
	ListForUser(ctx context.Context, workspaceID, userID string) ([]View, error)
	GetForUser(ctx context.Context, workspaceID, userID, id string) (View, error)
	Create(ctx context.Context, view View) (View, error)
	UpdateOwned(ctx context.Context, workspaceID, userID, id string, view View) (bool, error)
	DeleteOwned(ctx context.Context, workspaceID, userID, id string) (bool, error)
}

// SQLRepository stores saved views in ext_saved_views.saved_views.
type SQLRepository struct {
	storage extension.Storage
}

func NewSQLRepository(storage extension.Storage) *SQLRepository {
	return &SQLRepository{storage: storage}
}

const viewColumns = `
	id::text, workspace_id::text, COALESCE(owner_id::text, ''), name,
	entity_type, search, sort, shared, filters, created_at, updated_at`

func scanView(row interface{ Scan(dest ...any) error }) (View, error) {
	var view View
	var filtersRaw []byte
	err := row.Scan(
		&view.ID, &view.WorkspaceID, &view.OwnerID, &view.Name,
		&view.EntityType, &view.Search, &view.Sort, &view.Shared,
		&filtersRaw, &view.CreatedAt, &view.UpdatedAt,
	)
	if err != nil {
		return View{}, err
	}
	filters, err := ParseFilters(filtersRaw)
	if err != nil {
		return View{}, err
	}
	view.Filters = filters
	return view, nil
}

func (r *SQLRepository) ListForUser(ctx context.Context, workspaceID, userID string) ([]View, error) {
	rows, err := r.storage.Query(ctx, `
		SELECT `+viewColumns+`
		FROM ext_saved_views.saved_views
		WHERE workspace_id = $1::uuid AND (shared = true OR owner_id = $2::uuid)
		ORDER BY entity_type, lower(name), created_at`, workspaceID, userID)
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	views := make([]View, 0)
	for rows.Next() {
		view, err := scanView(rows)
		if err != nil {
			return nil, err
		}
		views = append(views, view)
	}
	return views, rows.Err()
}

func (r *SQLRepository) GetForUser(ctx context.Context, workspaceID, userID, id string) (View, error) {
	row := r.storage.QueryRow(ctx, `
		SELECT `+viewColumns+`
		FROM ext_saved_views.saved_views
		WHERE workspace_id = $1::uuid AND id::text = $2
		  AND (shared = true OR owner_id = $3::uuid)`, workspaceID, id, userID)
	view, err := scanView(row)
	if errors.Is(err, pgx.ErrNoRows) {
		return View{}, ErrNotFound
	}
	return view, err
}

func (r *SQLRepository) Create(ctx context.Context, view View) (View, error) {
	filtersJSON, err := view.Filters.JSON()
	if err != nil {
		return View{}, err
	}
	row := r.storage.QueryRow(ctx, `
		INSERT INTO ext_saved_views.saved_views
			(workspace_id, owner_id, name, entity_type, search, sort, shared, filters)
		VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6, $7, $8::jsonb)
		RETURNING `+viewColumns,
		view.WorkspaceID, view.OwnerID, view.Name, view.EntityType,
		view.Search, view.Sort, view.Shared, filtersJSON)
	created, err := scanView(row)
	if err != nil {
		var pgErr *pgconn.PgError
		if errors.As(err, &pgErr) && pgErr.Code == "23505" {
			return View{}, ErrDuplicateName
		}
		return View{}, err
	}
	return created, nil
}

func (r *SQLRepository) UpdateOwned(ctx context.Context, workspaceID, userID, id string, view View) (bool, error) {
	filtersJSON, err := view.Filters.JSON()
	if err != nil {
		return false, err
	}
	tag, err := r.storage.Exec(ctx, `
		UPDATE ext_saved_views.saved_views
		SET name = $3, entity_type = $4, search = $5, sort = $6,
		    shared = $7, filters = $8::jsonb, updated_at = now()
		WHERE workspace_id = $1::uuid AND id::text = $2 AND owner_id = $9::uuid`,
		workspaceID, id, view.Name, view.EntityType, view.Search, view.Sort,
		view.Shared, filtersJSON, userID)
	if err != nil {
		var pgErr *pgconn.PgError
		if errors.As(err, &pgErr) && pgErr.Code == "23505" {
			return false, ErrDuplicateName
		}
		return false, err
	}
	return tag.RowsAffected() > 0, nil
}

func (r *SQLRepository) DeleteOwned(ctx context.Context, workspaceID, userID, id string) (bool, error) {
	tag, err := r.storage.Exec(ctx, `
		DELETE FROM ext_saved_views.saved_views
		WHERE workspace_id = $1::uuid AND id::text = $2 AND owner_id = $3::uuid`,
		workspaceID, id, userID)
	if err != nil {
		return false, err
	}
	return tag.RowsAffected() > 0, nil
}
