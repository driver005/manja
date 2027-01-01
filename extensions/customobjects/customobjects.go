// Package customobjects is a built-in Manja extension that provides
// workspace-scoped, metadata-driven custom objects with typed fields and records.
package customobjects

import (
	"errors"
	"log/slog"
	"net/http"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

const extensionID = "custom-objects"

const migrationSQL = `
CREATE TABLE IF NOT EXISTS objects (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL,
    name text NOT NULL,
    slug text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (workspace_id, slug)
);

CREATE TABLE IF NOT EXISTS fields (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL,
    object_id uuid NOT NULL REFERENCES objects(id) ON DELETE CASCADE,
    name text NOT NULL,
    field_key text NOT NULL,
    field_type text NOT NULL CHECK (field_type IN ('text', 'number', 'date', 'checkbox', 'select')),
    options jsonb NOT NULL DEFAULT '[]'::jsonb,
    required boolean NOT NULL DEFAULT false,
    position integer NOT NULL DEFAULT 0,
    UNIQUE (object_id, field_key)
);

CREATE TABLE IF NOT EXISTS records (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL,
    object_id uuid NOT NULL REFERENCES objects(id) ON DELETE CASCADE,
    data jsonb NOT NULL DEFAULT '{}'::jsonb,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS fields_object_position_idx
    ON fields (object_id, position);

CREATE INDEX IF NOT EXISTS records_object_created_idx
    ON records (workspace_id, object_id, created_at DESC);
`

const fieldPermissionsMigration = `
ALTER TABLE ext_custom_objects.fields
    ADD COLUMN IF NOT EXISTS read_roles text[] NOT NULL DEFAULT '{}';
ALTER TABLE ext_custom_objects.fields
    ADD COLUMN IF NOT EXISTS write_roles text[] NOT NULL DEFAULT '{}';
`

// Extension implements extension.Extension.
type Extension struct{}

// New returns the custom objects extension.
func New() extension.Extension { return Extension{} }

func (Extension) Descriptor() extension.Descriptor {
	return extension.Descriptor{
		ID:             extensionID,
		Name:           "Custom objects",
		Description:    "Define workspace-scoped objects with typed fields and records.",
		Version:        "1.0.0",
		DefaultEnabled: false,
	}
}

func (Extension) Register(reg *extension.Registrar, deps extension.Deps) error {
	if deps.Storage == nil {
		return errors.New("custom-objects requires the storage service")
	}
	if err := reg.AddMigration("0001_custom_objects", migrationSQL); err != nil {
		return err
	}
	if err := reg.AddMigration("0002_field_permissions", fieldPermissionsMigration); err != nil {
		return err
	}
	if err := reg.AddNavItem(extension.NavItem{
		ID:    "custom-objects",
		Label: "Custom objects",
		Href:  "/ext/" + extensionID + "/",
		Icon:  "layers",
	}); err != nil {
		return err
	}
	now := deps.Now
	if now == nil {
		now = time.Now
	}
	h := newHandlers(newPostgresRepository(deps.Storage), now, slog.Default())
	routes := []extension.Route{
		{Method: http.MethodGet, Path: "/", Handler: h.list},
		{Method: http.MethodPost, Path: "/objects", Handler: h.createObject},
		{Method: http.MethodGet, Path: "/objects/{id}", Handler: h.detail},
		{Method: http.MethodPost, Path: "/objects/{id}/update", Handler: h.updateObject},
		{Method: http.MethodPost, Path: "/objects/{id}/fields", Handler: h.createField},
		{Method: http.MethodPost, Path: "/objects/{id}/fields/{fieldID}/update", Handler: h.updateField},
		{Method: http.MethodPost, Path: "/objects/{id}/fields/{fieldID}/move", Handler: h.moveField},
		{Method: http.MethodPost, Path: "/objects/{id}/fields/{fieldID}/delete", Handler: h.deleteField},
		{Method: http.MethodPost, Path: "/objects/{id}/records", Handler: h.createRecord},
		{Method: http.MethodGet, Path: "/objects/{id}/records/{recordID}", Handler: h.recordDetail},
		{Method: http.MethodGet, Path: "/objects/{id}/records/{recordID}/edit", Handler: h.recordEdit},
		{Method: http.MethodPost, Path: "/objects/{id}/records/{recordID}/update", Handler: h.updateRecord},
		{Method: http.MethodPost, Path: "/objects/{id}/records/{recordID}/delete", Handler: h.deleteRecord},
		{Method: http.MethodPost, Path: "/objects/{id}/delete", Handler: h.deleteObject},
	}
	for _, route := range routes {
		if err := reg.AddRoute(route); err != nil {
			return err
		}
	}
	return nil
}
