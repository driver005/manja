package web

import (
	"context"
	"fmt"
	"html/template"
	"net/http"
	"time"

	"github.com/driver005/manja/internal/extensionhost"
	"github.com/driver005/manja/internal/store"
	"github.com/driver005/manja/pkg/extension"
)

const extensionContextKey ctxKey = 2

func (s *Server) withExtensions(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if s.extensions == nil {
			next.ServeHTTP(w, r)
			return
		}
		auth, ok := authFrom(r)
		if !ok {
			next.ServeHTTP(w, r)
			return
		}
		overrides, err := s.store.ListExtensionOverrides(r.Context(), auth.Identity.Workspace.ID)
		if err != nil {
			s.logger.Error("load extension overrides", "error", err)
			overrides = map[string]bool{}
		}
		enabled := extensionhost.EffectiveEnabled(s.extensions, overrides)
		ctx := context.WithValue(r.Context(), extensionContextKey, enabled)
		next.ServeHTTP(w, r.WithContext(ctx))
	})
}

// enabledExtensions returns effective enablement for the current workspace.
// The middleware normally computes this once per request; the fallback keeps
// handlers and tests safe when called outside the full chain.
func (s *Server) enabledExtensions(r *http.Request) map[string]bool {
	if enabled, ok := r.Context().Value(extensionContextKey).(map[string]bool); ok {
		return enabled
	}
	if s.extensions == nil {
		return map[string]bool{}
	}
	auth, ok := authFrom(r)
	if !ok {
		return map[string]bool{}
	}
	overrides, err := s.store.ListExtensionOverrides(r.Context(), auth.Identity.Workspace.ID)
	if err != nil {
		s.logger.Error("load extension overrides", "error", err)
		overrides = map[string]bool{}
	}
	return extensionhost.EffectiveEnabled(s.extensions, overrides)
}

func (s *Server) extensionNavItems(r *http.Request) []extension.NavItem {
	if s.extensions == nil {
		return nil
	}
	enabled := s.enabledExtensions(r)
	items := make([]extension.NavItem, 0)
	for _, item := range s.extensions.NavItems() {
		if enabled[item.ExtensionID] {
			items = append(items, item)
		}
	}
	return items
}

func (s *Server) callWidget(r *http.Request, widget extension.Widget, view extension.ViewContext) (rendered RenderedWidget, err error) {
	defer func() {
		if recovered := recover(); recovered != nil {
			err = fmt.Errorf("widget panic: %v", recovered)
		}
	}()
	ctx, cancel := context.WithTimeout(r.Context(), 3*time.Second)
	defer cancel()
	html, err := widget.Render(ctx, view)
	if err != nil {
		return RenderedWidget{}, err
	}
	return RenderedWidget{
		ID: widget.ID, ExtensionID: widget.ExtensionID, Title: widget.Title, Subtitle: widget.Subtitle,
		Size: widget.Size, Body: html,
	}, nil
}

func (s *Server) renderWidgets(r *http.Request) []RenderedWidget {
	if s.extensions == nil {
		return nil
	}
	auth, ok := authFrom(r)
	if !ok {
		return nil
	}
	enabled := s.enabledExtensions(r)
	view := extension.ViewContext{
		WorkspaceID: auth.Identity.Workspace.ID, WorkspaceName: auth.Identity.Workspace.Name,
		UserID: auth.Identity.User.ID, UserName: auth.Identity.User.Name, CSRF: auth.Session.CSRFToken,
	}
	widgets := make([]RenderedWidget, 0)
	for _, widget := range s.extensions.Widgets() {
		if !enabled[widget.ExtensionID] {
			continue
		}
		rendered, err := s.callWidget(r, widget, view)
		if err != nil {
			s.logger.Error("render extension widget", "extension_id", widget.ExtensionID, "widget_id", widget.ID, "error", err)
			continue
		}
		widgets = append(widgets, rendered)
	}
	return widgets
}

// extensionRoute wraps an extension HTTP route with authentication, workspace
// enablement, CSRF for mutations, and trusted request metadata.
func (s *Server) extensionRoute(route extension.Route) http.HandlerFunc {
	return s.requireAuth(func(w http.ResponseWriter, r *http.Request) {
		auth, _ := authFrom(r)
		if !s.enabledExtensions(r)[route.ExtensionID] {
			s.notFound(w, r)
			return
		}
		switch route.Method {
		case http.MethodGet, http.MethodHead:
		default:
			if !s.validCSRF(w, r) {
				s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
				return
			}
		}
		info := extension.RequestInfo{
			WorkspaceID: auth.Identity.Workspace.ID, WorkspaceName: auth.Identity.Workspace.Name,
			UserID: auth.Identity.User.ID, UserName: auth.Identity.User.Name,
			CSRFToken: auth.Session.CSRFToken, Path: r.URL.Path,
			Role: s.requestRole(r, auth.Identity),
		}
		ctx := extension.WithRequestInfo(r.Context(), info)
		ctx = extension.WithPageRenderer(ctx, s)
		next := r.WithContext(ctx)
		route.Handler(w, next)
	})
}

// extensionPublicRoute mounts a provider callback, inbound webhook, or API
// endpoint. It receives no session or CSRF privileges; the extension authenticates it.
func (s *Server) extensionPublicRoute(route extension.PublicRoute) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		route.Handler(w, r)
	}
}

type extensionPageView struct {
	Page
	Subtitle string
	Body     template.HTML
	Actions  template.HTML
}

// RenderExtensionPage implements extension.PageRenderer using Manja's shell.
func (s *Server) RenderExtensionPage(w http.ResponseWriter, r *http.Request, page extension.Page) error {
	data := extensionPageView{
		Page: s.page(r, page.Title, page.Active), Subtitle: page.Subtitle,
		Body: page.Body, Actions: page.Actions,
	}
	s.render(w, r, http.StatusOK, "extension_page", data)
	return nil
}

func (s *Server) extensionSettings(r *http.Request) []ExtensionSetting {
	if s.extensions == nil {
		return nil
	}
	enabled := s.enabledExtensions(r)
	settings := make([]ExtensionSetting, 0)
	for _, descriptor := range s.extensions.Descriptors() {
		settings = append(settings, ExtensionSetting{
			ID: descriptor.ID, Name: descriptor.Name, Description: descriptor.Description,
			Version: descriptor.Version, Enabled: enabled[descriptor.ID],
		})
	}
	return settings
}

func (s *Server) settingsExtensionToggle(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	id := r.PathValue("id")
	if _, ok := s.extensions.Descriptor(id); !ok {
		s.notFound(w, r)
		return
	}
	nextEnabled := !s.enabledExtensions(r)[id]
	if err := s.store.SetExtensionEnabled(r.Context(), auth.Identity.Workspace.ID, id, nextEnabled); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	message := "Extension disabled."
	if nextEnabled {
		message = "Extension enabled."
	}
	redirectFlash(w, r, "/settings", message)
}

// requestRole resolves the current user's workspace role. The session identity
// usually carries the role; the membership lookup is a fallback for stubbed
// identities in tests.
func (s *Server) requestRole(r *http.Request, identity store.Identity) string {
	if identity.Role != "" {
		return identity.Role
	}
	if identity.Workspace.ID == "" || identity.User.ID == "" {
		return ""
	}
	members, err := s.store.ListTeamMembers(r.Context(), identity.Workspace.ID)
	if err != nil {
		return ""
	}
	for _, member := range members {
		if member.UserID == identity.User.ID {
			return member.Role
		}
	}
	return ""
}
