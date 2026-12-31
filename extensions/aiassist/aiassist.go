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
		ID:             extensionID,
		Name:           "AI Assistant",
		Description:    "Chat with workspace records about companies, people, and opportunities.",
		Version:        "1.0.0",
		DefaultEnabled: false,
	}
}

// Register contributes the migrations, navigation item, routes, and reply job.
func (Extension) Register(reg *extension.Registrar, deps extension.Deps) error {
	if deps.Storage == nil {
		return errors.New("aiassist requires the storage service")
	}
	if deps.Records == nil {
		return errors.New("aiassist requires the record service")
	}
	if deps.Jobs == nil {
		return errors.New("aiassist requires the job queue")
	}
	now := deps.Now
	if now == nil {
		now = time.Now
	}
	h := &handler{
		repo:       NewSQLRepository(deps.Storage),
		records:    deps.Records,
		jobs:       deps.Jobs,
		settings:   deps.Settings,
		secrets:    deps.Secrets,
		httpClient: newProviderHTTPClient(),
		now:        now,
	}

	if err := reg.AddMigration("001_create_aiassist_tables", migrationSQL); err != nil {
		return err
	}
	if err := reg.AddMigration("002_add_message_reply_to", migrationReplySQL); err != nil {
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
		{Method: http.MethodPost, Path: "/settings", Handler: h.saveSettings},
		{Method: http.MethodPost, Path: "/settings/key", Handler: h.saveAPIKey},
		{Method: http.MethodPost, Path: "/settings/key/delete", Handler: h.deleteAPIKey},
		{Method: http.MethodGet, Path: "/agents", Handler: h.listAgents},
		{Method: http.MethodPost, Path: "/agents", Handler: h.createAgent},
		{Method: http.MethodGet, Path: "/agents/{id}", Handler: h.viewAgent},
		{Method: http.MethodPost, Path: "/agents/{id}/run", Handler: h.runAgent},
		{Method: http.MethodGet, Path: "/agents/{id}/runs", Handler: h.listAgentRuns},
		{Method: http.MethodGet, Path: "/agents/{id}/runs/{runID}", Handler: h.viewAgentRun},
		{Method: http.MethodPost, Path: "/enrich/company/{id}", Handler: h.enrichCompany},
		{Method: http.MethodPost, Path: "/enrich/person/{id}", Handler: h.enrichPerson},
	}
	for _, route := range routes {
		if err := reg.AddRoute(route); err != nil {
			return err
		}
	}
	if err := reg.AddJob(jobGenerateReply, h.generateReply); err != nil {
		return err
	}
	return nil
}
