// Package savedviews adds workspace-scoped saved filters for companies,
// people, and opportunities.
package savedviews

import (
	"errors"
	"net/http"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

type Extension struct{}

func New() extension.Extension { return Extension{} }

func (Extension) Descriptor() extension.Descriptor {
	return extension.Descriptor{
		ID:             "saved-views",
		Name:           "Saved views",
		Description:    "Save and share record filters for companies, people, and opportunities.",
		Version:        "1.0.0",
		DefaultEnabled: false,
	}
}

func (Extension) Register(reg *extension.Registrar, deps extension.Deps) error {
	if deps.Storage == nil {
		return errors.New("saved-views requires the storage service")
	}
	if deps.Records == nil {
		return errors.New("saved-views requires the record service")
	}
	now := deps.Now
	if now == nil {
		now = time.Now
	}
	h := &handler{
		repo:    NewSQLRepository(deps.Storage),
		records: deps.Records,
		now:     now,
	}

	if err := reg.AddMigration("001_create_saved_views", migrationSQL); err != nil {
		return err
	}
	if err := reg.AddMigration("002_rich_filters", richFiltersMigrationSQL); err != nil {
		return err
	}
	if err := reg.AddNavItem(extension.NavItem{
		ID:    "saved-views",
		Label: "Saved views",
		Href:  "/ext/saved-views",
		Icon:  "list",
	}); err != nil {
		return err
	}
	routes := []extension.Route{
		{Method: http.MethodGet, Path: "/", Handler: h.index},
		{Method: http.MethodGet, Path: "/edit/{id}", Handler: h.edit},
		{Method: http.MethodGet, Path: "/run/{id}", Handler: h.run},
		{Method: http.MethodPost, Path: "/create", Handler: h.create},
		{Method: http.MethodPost, Path: "/update/{id}", Handler: h.update},
		{Method: http.MethodPost, Path: "/delete", Handler: h.delete},
	}
	for _, route := range routes {
		if err := reg.AddRoute(route); err != nil {
			return err
		}
	}
	return nil
}
