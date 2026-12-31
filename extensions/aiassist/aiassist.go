// Package aiassist adds a chat assistant that answers workspace questions
// about companies, people, and opportunities.
package aiassist

import (
	"errors"
	"net/http"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

// Extension implements extension.Extension.
type Extension struct{}

// New returns the aiassist extension.
func New() extension.Extension { return Extension{} }

func (Extension) Descriptor() extension.Descriptor {
	return extension.Descriptor{
		ID:             "aiassist",
		Name:           "AI Assistant",
		Description:    "Chat with workspace records about companies, people, and opportunities.",
		Version:        "1.0.0",
		DefaultEnabled: false,
	}
}

// Register contributes the migration, navigation item, and routes.
func (Extension) Register(reg *extension.Registrar, deps extension.Deps) error {
	if deps.Storage == nil {
		return errors.New("aiassist requires the storage service")
	}
	if deps.Records == nil {
		return errors.New("aiassist requires the record service")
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

	if err := reg.AddMigration("001_create_aiassist_tables", migrationSQL); err != nil {
		return err
	}
	if err := reg.AddNavItem(extension.NavItem{
		ID:    "aiassist",
		Label: "AI Assistant",
		Href:  "/ext/aiassist",
		Icon:  "sparkles",
	}); err != nil {
		return err
	}
	routes := []extension.Route{
		{Method: http.MethodGet, Path: "/", Handler: h.index},
		{Method: http.MethodPost, Path: "/conversations", Handler: h.createConversation},
		{Method: http.MethodPost, Path: "/conversations/{id}/messages", Handler: h.addMessage},
	}
	for _, route := range routes {
		if err := reg.AddRoute(route); err != nil {
			return err
		}
	}
	return nil
}
