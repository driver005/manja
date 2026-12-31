// Package apitokens is a built-in Manja extension that manages scoped personal
// access tokens and exposes a workspace-scoped JSON API protected by them.
package apitokens

import (
	"errors"
	"net/http"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

const createTokensMigration = `
CREATE TABLE api_tokens (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL,
    user_id uuid NOT NULL,
    name text NOT NULL,
    prefix text NOT NULL,
    token_hash text NOT NULL UNIQUE,
    scopes text[] NOT NULL DEFAULT '{read}',
    created_at timestamptz NOT NULL DEFAULT now(),
    last_used_at timestamptz,
    revoked_at timestamptz
);

CREATE INDEX api_tokens_workspace_idx ON api_tokens (workspace_id, created_at DESC);
`

// Extension implements extension.Extension for API tokens.
type Extension struct{}

// New returns the built-in API tokens extension.
func New() extension.Extension { return Extension{} }

// Descriptor describes the API tokens extension.
func (Extension) Descriptor() extension.Descriptor {
	return extension.Descriptor{
		ID:             extensionID,
		Name:           "API tokens",
		Description:    "Adds scoped personal access tokens and a JSON API for companies, people, opportunities, custom objects, notes, and tasks.",
		Version:        "1.0.0",
		DefaultEnabled: false,
	}
}

// Register wires migrations, navigation, UI routes, and bearer-token API routes.
func (Extension) Register(reg *extension.Registrar, deps extension.Deps) error {
	if deps.Storage == nil {
		return errors.New("api requires the extension storage service")
	}
	if deps.Records == nil {
		return errors.New("api requires the record service")
	}
	if deps.Enablement == nil {
		return errors.New("api requires the extension enablement service")
	}
	if deps.Now == nil {
		deps.Now = time.Now
	}

	if err := reg.AddMigration("create_api_tokens", createTokensMigration); err != nil {
		return err
	}
	if err := reg.AddNavItem(extension.NavItem{
		ID:    "api-tokens",
		Label: "API tokens",
		Href:  "/ext/api",
		Icon:  "lock",
	}); err != nil {
		return err
	}

	plugin := &plugin{
		deps:  deps,
		store: newSQLTokenStore(deps.Storage),
		now:   deps.Now,
	}

	if err := reg.AddRoute(extension.Route{
		Method:  http.MethodGet,
		Path:    "/",
		Handler: plugin.handleIndex,
	}); err != nil {
		return err
	}
	if err := reg.AddRoute(extension.Route{
		Method:  http.MethodPost,
		Path:    "/tokens",
		Handler: plugin.handleCreate,
	}); err != nil {
		return err
	}
	if err := reg.AddRoute(extension.Route{
		Method:  http.MethodPost,
		Path:    "/tokens/{id}/revoke",
		Handler: plugin.handleRevoke,
	}); err != nil {
		return err
	}

	publicRoutes := []extension.PublicRoute{
		{Method: http.MethodGet, Path: "/v1/companies", Handler: plugin.handleList(extension.RecordCompany, http.MethodGet)},
		{Method: http.MethodGet, Path: "/v1/people", Handler: plugin.handleList(extension.RecordPerson, http.MethodGet)},
		{Method: http.MethodGet, Path: "/v1/opportunities", Handler: plugin.handleList(extension.RecordOpportunity, http.MethodGet)},
		{Method: http.MethodGet, Path: "/v1/{kind}/{id}", Handler: plugin.handleGetRecord(http.MethodGet)},
		{Method: http.MethodGet, Path: "/v1/notes", Handler: plugin.handleListNotes(http.MethodGet)},
		{Method: http.MethodPost, Path: "/v1/notes", Handler: plugin.handleCreateNote(http.MethodPost)},
		{Method: http.MethodGet, Path: "/v1/notes/{id}", Handler: plugin.handleGetNote(http.MethodGet)},
		{Method: http.MethodPatch, Path: "/v1/notes/{id}", Handler: plugin.handleUpdateNote(http.MethodPatch)},
		{Method: http.MethodPut, Path: "/v1/notes/{id}", Handler: plugin.handleUpdateNote(http.MethodPut)},
		{Method: http.MethodDelete, Path: "/v1/notes/{id}", Handler: plugin.handleDeleteNote(http.MethodDelete)},
		{Method: http.MethodGet, Path: "/v1/tasks", Handler: plugin.handleListTasks(http.MethodGet)},
		{Method: http.MethodPost, Path: "/v1/tasks", Handler: plugin.handleCreateTask(http.MethodPost)},
		{Method: http.MethodGet, Path: "/v1/tasks/{id}", Handler: plugin.handleGetTask(http.MethodGet)},
		{Method: http.MethodPatch, Path: "/v1/tasks/{id}", Handler: plugin.handleUpdateTask(http.MethodPatch)},
		{Method: http.MethodPut, Path: "/v1/tasks/{id}", Handler: plugin.handleUpdateTask(http.MethodPut)},
		{Method: http.MethodDelete, Path: "/v1/tasks/{id}", Handler: plugin.handleDeleteTask(http.MethodDelete)},
		{Method: http.MethodGet, Path: "/v1/custom-objects", Handler: plugin.handleListCustomObjects(http.MethodGet)},
		{Method: http.MethodGet, Path: "/v1/custom-objects/{slug}/records", Handler: plugin.handleListCustomObjectRecords(http.MethodGet)},
		{Method: http.MethodPost, Path: "/v1/custom-objects/{slug}/records", Handler: plugin.handleCreateCustomObjectRecord(http.MethodPost)},
		{Method: http.MethodGet, Path: "/v1/custom-objects/{slug}/records/{recordID}", Handler: plugin.handleGetCustomObjectRecord(http.MethodGet)},
		{Method: http.MethodPatch, Path: "/v1/custom-objects/{slug}/records/{recordID}", Handler: plugin.handleUpdateCustomObjectRecord(http.MethodPatch)},
		{Method: http.MethodPut, Path: "/v1/custom-objects/{slug}/records/{recordID}", Handler: plugin.handleUpdateCustomObjectRecord(http.MethodPut)},
		{Method: http.MethodDelete, Path: "/v1/custom-objects/{slug}/records/{recordID}", Handler: plugin.handleDeleteCustomObjectRecord(http.MethodDelete)},
	}
	for _, resource := range []struct {
		path string
		kind extension.RecordKind
	}{
		{"/v1/companies/{id}", extension.RecordCompany},
		{"/v1/people/{id}", extension.RecordPerson},
		{"/v1/opportunities/{id}", extension.RecordOpportunity},
	} {
		publicRoutes = append(publicRoutes,
			extension.PublicRoute{Method: http.MethodPatch, Path: resource.path, Handler: plugin.handleUpdateRecord(resource.kind, http.MethodPatch)},
			extension.PublicRoute{Method: http.MethodPut, Path: resource.path, Handler: plugin.handleUpdateRecord(resource.kind, http.MethodPut)},
			extension.PublicRoute{Method: http.MethodDelete, Path: resource.path, Handler: plugin.handleDeleteRecord(resource.kind, http.MethodDelete)},
		)
	}
	for _, route := range publicRoutes {
		if err := reg.AddPublicRoute(route); err != nil {
			return err
		}
	}
	return nil
}
