package web

import (
	"bytes"
	"context"
	"crypto/rand"
	"crypto/subtle"
	"embed"
	"encoding/base64"
	"errors"
	"fmt"
	"html/template"
	"io/fs"
	"log/slog"
	"math"
	"net/http"
	"net/url"
	"strings"
	"time"

	"github.com/driver005/manja/internal/store"
	"github.com/driver005/manja/internal/websocket"
	"github.com/driver005/manja/pkg/extension"
)

//go:embed templates/*.html templates/pages/*.html templates/fragments/*.html static/*
var webFiles embed.FS

const (
	sessionCookie  = "manja_session"
	anonCSRFCookie = "manja_csrf"
	themeCookie    = "manja_theme"
)

type Options struct {
	AppName      string
	CookieSecure bool
	SessionTTL   time.Duration
	Extensions   *extension.Registry
	Mailer       Mailer
	BaseURL      string
	Stripe       *StripeConfig
}

type StripeConfig struct {
	SecretKey      string
	WebhookSecret  string
	APIBaseURL     string
	SuccessURL     string
	CancelURL      string
}

// Mailer sends transactional emails (invite/reset). nil means disabled.
type Mailer interface {
	Send(ctx context.Context, to, subject, body string) error
}

type Server struct {
	store        *store.Store
	templates    map[string]*template.Template
	fragments    map[string]*template.Template
	errorTmpl    *template.Template
	static       http.Handler
	appName      string
	cookieSecure bool
	sessionTTL   time.Duration
	logger       *slog.Logger
	extensions   *extension.Registry
	hub          *websocket.Hub
	mailer       Mailer
	configuredBaseURL string
	stripe       *StripeConfig
}

type ctxKey int

const authContextKey ctxKey = 1

type authContext struct {
	Identity store.Identity
	Session  store.Session
}

// New loads templates and builds the HTTP server.
func New(st *store.Store, opts Options) (*Server, error) {
	if opts.SessionTTL <= 0 {
		opts.SessionTTL = 7 * 24 * time.Hour
	}
	if opts.AppName == "" {
		opts.AppName = "Manja CRM"
	}
	s := &Server{
		store:        st,
		templates:    make(map[string]*template.Template),
		fragments:    make(map[string]*template.Template),
		appName:      opts.AppName,
		cookieSecure: opts.CookieSecure,
		sessionTTL:   opts.SessionTTL,
		logger:       slog.Default(),
		extensions:   opts.Extensions,
		hub:          websocket.NewHub(),
		mailer:       opts.Mailer,
		configuredBaseURL: strings.TrimRight(strings.TrimSpace(opts.BaseURL), "/"),
		stripe:       opts.Stripe,
	}

	funcs := templateFuncs()
	pageNames := []string{
		"dashboard", "companies", "company_form", "company_show",
		"people", "person_form", "person_show",
		"opportunities", "opportunity_form", "opportunity_show",
		"tasks", "settings", "import", "import-history", "extension_page", "team", "notifications", "analytics", "audit", "sso", "provider_sync", "billing", "slack_teams", "reporting",
	}
	for _, name := range pageNames {
		tmpl, err := template.New("base").Funcs(funcs).ParseFS(webFiles,
			"templates/base.html", "templates/partials.html", "templates/pages/"+name+".html")
		if err != nil {
			return nil, fmt.Errorf("parse template %s: %w", name, err)
		}
		s.templates[name] = tmpl
	}
	for _, name := range []string{"login", "signup", "invite", "forgot_password", "reset_password"} {
		tmpl, err := template.New("base").Funcs(funcs).ParseFS(webFiles,
			"templates/auth_base.html", "templates/pages/"+name+".html")
		if err != nil {
			return nil, fmt.Errorf("parse auth template %s: %w", name, err)
		}
		s.templates[name] = tmpl
	}
	errorTmpl, err := template.New("error").Funcs(funcs).ParseFS(webFiles, "templates/error.html")
	if err != nil {
		return nil, fmt.Errorf("parse error template: %w", err)
	}
	s.errorTmpl = errorTmpl

	searchFragment, err := template.New("fragment").Funcs(funcs).ParseFS(webFiles, "templates/fragments/search_results.html")
	if err != nil {
		return nil, fmt.Errorf("parse search fragment: %w", err)
	}
	s.fragments["search_results"] = searchFragment

	staticFS, err := fs.Sub(webFiles, "static")
	if err != nil {
		return nil, err
	}
	s.static = http.StripPrefix("/static/", http.FileServerFS(staticFS))
	return s, nil
}

// Handler returns the fully wired HTTP handler.
func (s *Server) Handler() http.Handler {
	mux := http.NewServeMux()
	staticHandler := http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Cache-Control", "public, max-age=604800, immutable")
		s.static.ServeHTTP(w, r)
	})
	mux.Handle("GET /static/", staticHandler)
	mux.HandleFunc("GET /ws", websocket.Handler(s.hub, s.store))
	mux.HandleFunc("GET /healthz", s.health)
	mux.HandleFunc("GET /manifest.json", s.manifestHandler)
	mux.HandleFunc("GET /sw.js", s.serviceWorkerHandler)
	mux.HandleFunc("GET /offline.html", s.offlinePageHandler)

	mux.HandleFunc("GET /login", s.loginPage)
	mux.HandleFunc("POST /login", s.loginPost)
	mux.HandleFunc("GET /forgot-password", s.forgotPasswordPage)
	mux.HandleFunc("POST /forgot-password", s.forgotPasswordPost)
	mux.HandleFunc("GET /reset-password", s.resetPasswordPage)
	mux.HandleFunc("POST /reset-password", s.resetPasswordPost)
	mux.HandleFunc("GET /signup", s.signupPage)
	mux.HandleFunc("POST /signup", s.signupPost)

	mux.HandleFunc("GET /invite/{token}", s.invitePage)
	mux.HandleFunc("POST /invite/{token}", s.inviteAccept)

	mux.HandleFunc("GET /{$}", s.requireAuth(s.root))
	mux.HandleFunc("POST /logout", s.requireAuth(s.logoutPost))
	mux.HandleFunc("GET /imports/history", s.requireAuth(s.importHistory))
	mux.HandleFunc("GET /imports/history.csv", s.requireAuth(s.importHistoryCSV))
	mux.HandleFunc("GET /dashboard", s.requireAuth(s.dashboard))
	mux.HandleFunc("GET /analytics", s.requireAuth(s.analytics))
	mux.HandleFunc("GET /audit", s.requireAuth(s.audit))
	mux.HandleFunc("GET /audit/export.csv", s.requireAuth(s.auditExportCSV))

	mux.HandleFunc("GET /reports", s.requireAuth(s.reporting))
	mux.HandleFunc("POST /reports", s.requireAuth(s.reportCreate))
	mux.HandleFunc("POST /reports/{id}/run", s.requireAuth(s.reportRunTrigger))
	mux.HandleFunc("POST /reports/{id}/delete", s.requireAuth(s.reportDelete))
	mux.HandleFunc("POST /reports/{id}/toggle", s.requireAuth(s.reportToggle))
	mux.HandleFunc("GET /reports/{path...}", s.requireAuth(s.reportGetDispatch))
	mux.HandleFunc("GET /billing", s.requireAuth(s.billing))
	mux.HandleFunc("POST /billing/subscribe", s.requireAuth(s.billingSubscribe))
	mux.HandleFunc("POST /billing/cancel", s.requireAuth(s.billingCancel))
	mux.HandleFunc("POST /billing/upgrade", s.requireAuth(s.billingUpgrade))
	mux.HandleFunc("POST /billing/checkout", s.requireAuth(s.billingCheckout))
	mux.HandleFunc("POST /billing/webhook/stripe", s.billingStripeWebhook)
	mux.HandleFunc("GET /search", s.requireAuth(s.searchResults))

	mux.HandleFunc("GET /companies", s.requireAuth(s.companiesIndex))
	mux.HandleFunc("GET /companies/new", s.requireAuth(s.companyNew))
	mux.HandleFunc("POST /companies", s.requireAuth(s.companyCreate))
	mux.HandleFunc("GET /companies/{id}", s.requireAuth(s.companyShow))
	mux.HandleFunc("GET /companies/{id}/edit", s.requireAuth(s.companyEdit))
	mux.HandleFunc("POST /companies/{id}", s.requireAuth(s.companyUpdate))
	mux.HandleFunc("POST /companies/{id}/archive", s.requireAuth(s.companyArchive))
	mux.HandleFunc("GET /companies/export.csv", s.exportCSV("company"))
	mux.HandleFunc("GET /companies/import", s.importPage("company"))
	mux.HandleFunc("POST /companies/import", s.importCSV("company"))
	mux.HandleFunc("GET /companies/import/sample.csv", s.sampleCSV("company"))

	mux.HandleFunc("GET /people", s.requireAuth(s.peopleIndex))
	mux.HandleFunc("GET /people/new", s.requireAuth(s.personNew))
	mux.HandleFunc("POST /people", s.requireAuth(s.personCreate))
	mux.HandleFunc("GET /people/{id}", s.requireAuth(s.personShow))
	mux.HandleFunc("GET /people/{id}/edit", s.requireAuth(s.personEdit))
	mux.HandleFunc("POST /people/{id}", s.requireAuth(s.personUpdate))
	mux.HandleFunc("POST /people/{id}/archive", s.requireAuth(s.personArchive))
	mux.HandleFunc("GET /people/export.csv", s.exportCSV("person"))
	mux.HandleFunc("GET /people/import", s.importPage("person"))
	mux.HandleFunc("POST /people/import", s.importCSV("person"))
	mux.HandleFunc("GET /people/import/sample.csv", s.sampleCSV("person"))

	mux.HandleFunc("GET /opportunities", s.requireAuth(s.opportunitiesIndex))
	mux.HandleFunc("GET /opportunities/new", s.requireAuth(s.opportunityNew))
	mux.HandleFunc("POST /opportunities", s.requireAuth(s.opportunityCreate))
	mux.HandleFunc("GET /opportunities/{id}", s.requireAuth(s.opportunityShow))
	mux.HandleFunc("GET /opportunities/{id}/edit", s.requireAuth(s.opportunityEdit))
	mux.HandleFunc("POST /opportunities/{id}", s.requireAuth(s.opportunityUpdate))
	mux.HandleFunc("POST /opportunities/{id}/archive", s.requireAuth(s.opportunityArchive))
	mux.HandleFunc("POST /opportunities/{id}/stage", s.requireAuth(s.opportunityStage))
	mux.HandleFunc("GET /opportunities/export.csv", s.exportCSV("opportunity"))
	mux.HandleFunc("GET /opportunities/import", s.importPage("opportunity"))
	mux.HandleFunc("POST /opportunities/import", s.importCSV("opportunity"))
	mux.HandleFunc("GET /opportunities/import/sample.csv", s.sampleCSV("opportunity"))

	mux.HandleFunc("GET /tasks", s.requireAuth(s.tasksIndex))
	mux.HandleFunc("POST /tasks", s.requireAuth(s.taskCreate))
	mux.HandleFunc("POST /tasks/{id}/toggle", s.requireAuth(s.taskToggle))
	mux.HandleFunc("POST /tasks/{id}/delete", s.requireAuth(s.taskDelete))

	mux.HandleFunc("GET /notifications", s.requireAuth(s.notificationsIndex))
	mux.HandleFunc("GET /notifications/unread-count", s.requireAuth(s.notificationsUnreadCount))
	mux.HandleFunc("POST /notifications/{id}/read", s.requireAuth(s.notificationRead))
	mux.HandleFunc("POST /notifications/read-all", s.requireAuth(s.notificationsReadAll))
	mux.HandleFunc("POST /notifications/{id}/delete", s.requireAuth(s.notificationDelete))

	mux.HandleFunc("POST /notes", s.requireAuth(s.noteCreate))

	mux.HandleFunc("POST /companies/{id}/attachments", s.requireAuth(s.companyAttachmentUpload))
	mux.HandleFunc("POST /people/{id}/attachments", s.requireAuth(s.personAttachmentUpload))
	mux.HandleFunc("POST /opportunities/{id}/attachments", s.requireAuth(s.opportunityAttachmentUpload))
	mux.HandleFunc("GET /attachments/{id}", s.requireAuth(s.attachmentDownload))
	mux.HandleFunc("POST /attachments/{id}/delete", s.requireAuth(s.attachmentDelete))

	mux.HandleFunc("POST /companies/{id}/interactions", s.requireAuth(s.companyInteractionCreate))
	mux.HandleFunc("POST /people/{id}/interactions", s.requireAuth(s.personInteractionCreate))
	mux.HandleFunc("POST /opportunities/{id}/interactions", s.requireAuth(s.opportunityInteractionCreate))
	mux.HandleFunc("POST /interactions/{id}/delete", s.requireAuth(s.interactionDelete))

	mux.HandleFunc("GET /team", s.requireAuth(s.teamIndex))
	mux.HandleFunc("POST /team/invitations", s.requireAuth(s.requireRole("owner", "admin")(s.teamInviteCreate)))
	mux.HandleFunc("POST /team/invitations/{id}/revoke", s.requireAuth(s.requireRole("owner", "admin")(s.teamInviteRevoke)))
	mux.HandleFunc("POST /team/members/{id}/role", s.requireAuth(s.requireRole("owner")(s.teamMemberRole)))
	mux.HandleFunc("POST /team/members/{id}/remove", s.requireAuth(s.requireRole("owner", "admin")(s.teamMemberRemove)))
	mux.HandleFunc("POST /workspaces/switch", s.requireAuth(s.workspaceSwitch))

	manager := s.requireRole("owner", "admin")
	mux.HandleFunc("GET /settings", s.requireAuth(s.settingsIndex))
	mux.HandleFunc("POST /settings", s.requireAuth(manager(s.settingsUpdate)))
	mux.HandleFunc("POST /settings/stages", s.requireAuth(manager(s.settingsStageCreate)))
	mux.HandleFunc("POST /settings/fields", s.requireAuth(manager(s.settingsFieldCreate)))
	mux.HandleFunc("POST /settings/fields/{id}/delete", s.requireAuth(manager(s.settingsFieldDelete)))
	mux.HandleFunc("POST /settings/extensions/{id}", s.requireAuth(manager(s.settingsExtensionToggle)))
	mux.HandleFunc("POST /settings/theme", s.requireAuth(s.settingsTheme))

	mux.HandleFunc("GET /sso/login", s.ssoLogin)
	mux.HandleFunc("GET /sso/callback", s.ssoCallback)
	mux.HandleFunc("GET /sso/saml/acs", s.ssoSAMLACS)
	mux.HandleFunc("POST /sso/saml/acs", s.ssoSAMLACS)
	mux.HandleFunc("GET /sso/saml/metadata", s.ssoSAMLMetadata)

	mux.HandleFunc("GET /settings/sso", s.requireAuth(s.requireRole("owner", "admin")(s.ssoSettingsPage)))
	mux.HandleFunc("POST /settings/sso", s.requireAuth(s.requireRole("owner", "admin")(s.ssoSettingsSave)))
	mux.HandleFunc("POST /settings/sso/{id}/delete", s.requireAuth(s.requireRole("owner", "admin")(s.ssoSettingsDelete)))
	mux.HandleFunc("POST /settings/sso/{id}/toggle", s.requireAuth(s.requireRole("owner", "admin")(s.ssoSettingsToggle)))

	mux.HandleFunc("GET /settings/sync", s.requireAuth(s.providerSyncIndex))
	mux.HandleFunc("POST /settings/sync", s.requireAuth(s.providerSyncCreate))
	mux.HandleFunc("POST /settings/sync/{id}/update", s.requireAuth(s.providerSyncUpdate))
	mux.HandleFunc("POST /settings/sync/{id}/delete", s.requireAuth(s.providerSyncDelete))
	mux.HandleFunc("POST /settings/sync/{id}/toggle", s.requireAuth(s.providerSyncToggle))
	mux.HandleFunc("POST /settings/sync/{id}/sync-now", s.requireAuth(s.providerSyncNow))

	mux.HandleFunc("GET /settings/integrations", s.requireAuth(s.requireRole("owner", "admin")(s.slackTeamsIndex)))
	mux.HandleFunc("POST /settings/integrations", s.requireAuth(s.requireRole("owner", "admin")(s.slackTeamsCreate)))
	mux.HandleFunc("POST /settings/integrations/{id}/update", s.requireAuth(s.requireRole("owner", "admin")(s.slackTeamsUpdate)))
	mux.HandleFunc("POST /settings/integrations/{id}/delete", s.requireAuth(s.requireRole("owner", "admin")(s.slackTeamsDelete)))
	mux.HandleFunc("POST /settings/integrations/{id}/toggle", s.requireAuth(s.requireRole("owner", "admin")(s.slackTeamsToggle)))
	mux.HandleFunc("POST /settings/integrations/{id}/test", s.requireAuth(s.requireRole("owner", "admin")(s.slackTeamsTest)))
	mux.HandleFunc("GET /settings/sync/status", s.requireAuth(s.providerSyncStatus))

	mux.HandleFunc("POST /webhooks/slack", s.slackBotWebhook)
	mux.HandleFunc("POST /webhooks/teams", s.teamsBotWebhook)

	for _, route := range s.extensions.Routes() {
		pattern := route.Method + " /ext/" + route.ExtensionID + route.Path
		mux.HandleFunc(pattern, s.extensionRoute(route))
	}
	for _, route := range s.extensions.PublicRoutes() {
		pattern := route.Method + " /ext/" + route.ExtensionID + route.Path
		mux.HandleFunc(pattern, s.extensionPublicRoute(route))
	}

	return s.recoverer(s.securityHeaders(s.logging(s.withSession(s.withExtensions(mux)))))
}

// Hub returns the WebSocket hub for broadcasting.
func (s *Server) Hub() *websocket.Hub { return s.hub }

func (s *Server) root(w http.ResponseWriter, r *http.Request) {
	http.Redirect(w, r, "/dashboard", http.StatusSeeOther)
}

func (s *Server) health(w http.ResponseWriter, r *http.Request) {
	if err := s.store.Ping(r.Context()); err != nil {
		http.Error(w, `{"status":"unhealthy"}`, http.StatusServiceUnavailable)
		return
	}
	w.Header().Set("Content-Type", "application/json")
	_, _ = w.Write([]byte(`{"status":"ok"}`))
}

func (s *Server) withSession(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodGet && r.Method != http.MethodHead {
			r.Body = http.MaxBytesReader(w, r.Body, 2<<20)
		}
		if cookie, err := r.Cookie(sessionCookie); err == nil && cookie.Value != "" {
			identity, session, err := s.store.IdentityBySession(r.Context(), cookie.Value)
			if err == nil {
				ctx := context.WithValue(r.Context(), authContextKey, authContext{Identity: identity, Session: session})
				r = r.WithContext(ctx)
			}
		}
		next.ServeHTTP(w, r)
	})
}

func (s *Server) requireAuth(next http.HandlerFunc) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if _, ok := authFrom(r); !ok {
			http.Redirect(w, r, "/login", http.StatusSeeOther)
			return
		}
		next(w, r)
	}
}

func authFrom(r *http.Request) (authContext, bool) {
	value, ok := r.Context().Value(authContextKey).(authContext)
	return value, ok
}

func (s *Server) securityHeaders(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		h := w.Header()
		h.Set("X-Content-Type-Options", "nosniff")
		h.Set("X-Frame-Options", "DENY")
		h.Set("Referrer-Policy", "strict-origin-when-cross-origin")
		h.Set("Content-Security-Policy", "default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; font-src 'self'; form-action 'self'; frame-ancestors 'none'; base-uri 'self'")
		next.ServeHTTP(w, r)
	})
}

type statusWriter struct {
	http.ResponseWriter
	status int
}

func (w *statusWriter) WriteHeader(status int) {
	w.status = status
	w.ResponseWriter.WriteHeader(status)
}

func (s *Server) logging(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		start := time.Now()
		sw := &statusWriter{ResponseWriter: w, status: http.StatusOK}
		next.ServeHTTP(sw, r)
		if r.URL.Path != "/healthz" && !strings.HasPrefix(r.URL.Path, "/static/") {
			s.logger.Info("request", "method", r.Method, "path", r.URL.Path, "status", sw.status, "duration", time.Since(start).Round(time.Millisecond))
		}
	})
}

func (s *Server) recoverer(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		defer func() {
			if rec := recover(); rec != nil {
				s.logger.Error("panic recovered", "panic", rec, "path", r.URL.Path)
				s.renderError(w, r, http.StatusInternalServerError, "Something went wrong", "The request could not be completed. Please try again.")
			}
		}()
		next.ServeHTTP(w, r)
	})
}

// csrfToken returns the session CSRF token or provisions an anonymous double-submit cookie.
func (s *Server) csrfToken(w http.ResponseWriter, r *http.Request) string {
	if auth, ok := authFrom(r); ok {
		return auth.Session.CSRFToken
	}
	if cookie, err := r.Cookie(anonCSRFCookie); err == nil && len(cookie.Value) >= 32 {
		return cookie.Value
	}
	buf := make([]byte, 32)
	if _, err := rand.Read(buf); err != nil {
		return ""
	}
	token := base64.RawURLEncoding.EncodeToString(buf)
	http.SetCookie(w, &http.Cookie{
		Name:     anonCSRFCookie,
		Value:    token,
		Path:     "/",
		HttpOnly: true,
		Secure:   s.cookieSecure,
		SameSite: http.SameSiteLaxMode,
		MaxAge:   12 * 60 * 60,
	})
	return token
}

// validCSRF checks a form field or X-CSRF-Token header against the session token.
func (s *Server) validCSRF(w http.ResponseWriter, r *http.Request) bool {
	if strings.HasPrefix(r.Header.Get("Content-Type"), "multipart/form-data") {
		_ = r.ParseMultipartForm(2 << 20)
	} else {
		_ = r.ParseForm()
	}
	provided := r.PostFormValue("csrf_token")
	if provided == "" {
		provided = r.Header.Get("X-CSRF-Token")
	}
	expected := s.csrfToken(w, r)
	if expected == "" || provided == "" {
		return false
	}
	return subtle.ConstantTimeCompare([]byte(provided), []byte(expected)) == 1
}

func (s *Server) page(r *http.Request, title, active string) Page {
	page := Page{
		Title:        title,
		Active:       active,
		Theme:        s.themeFromRequest(r),
		Flash:        r.URL.Query().Get("flash"),
		Path:         r.URL.Path,
		ExtensionNav: s.extensionNavItems(r),
	}
	if auth, ok := authFrom(r); ok {
		page.CSRFToken = auth.Session.CSRFToken
		page.CurrentWorkspaceID = auth.Identity.Workspace.ID
		if workspaces, err := s.store.ListWorkspacesForUser(r.Context(), auth.Identity.User.ID); err == nil {
			page.Workspaces = workspaces
		} else {
			s.logger.Error("load user workspaces", "error", err)
		}
		page.Auth = &AuthView{
			Name:      auth.Identity.User.Name,
			Email:     auth.Identity.User.Email,
			Workspace: auth.Identity.Workspace.Name,
			Role:      auth.Identity.Role,
			Initials:  initials(auth.Identity.User.Name),
		}
	}
	return page
}

func (s *Server) themeFromRequest(r *http.Request) string {
	if c, err := r.Cookie(themeCookie); err == nil {
		switch c.Value {
		case "light", "dark", "system":
			return c.Value
		}
	}
	return "light"
}

func (s *Server) setThemeCookie(w http.ResponseWriter, value string) {
	http.SetCookie(w, &http.Cookie{
		Name:     themeCookie,
		Value:    value,
		Path:     "/",
		HttpOnly: false,
		Secure:   s.cookieSecure,
		SameSite: http.SameSiteLaxMode,
		MaxAge:   365 * 24 * 60 * 60,
	})
}

func (s *Server) render(w http.ResponseWriter, r *http.Request, status int, name string, data any) {
	tmpl, ok := s.templates[name]
	if !ok {
		s.logger.Error("template not found", "name", name)
		http.Error(w, "template not found", http.StatusInternalServerError)
		return
	}
	var buf bytes.Buffer
	if err := tmpl.ExecuteTemplate(&buf, "base", data); err != nil {
		s.logger.Error("render template", "name", name, "error", err)
		http.Error(w, "could not render page", http.StatusInternalServerError)
		return
	}
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	w.Header().Set("Cache-Control", "no-store")
	w.WriteHeader(status)
	_, _ = w.Write(buf.Bytes())
}

// renderFragment writes a standalone HTML fragment for HTMX swaps.
func (s *Server) renderFragment(w http.ResponseWriter, r *http.Request, name string, data any) {
	tmpl, ok := s.fragments[name]
	if !ok {
		http.Error(w, "fragment not found", http.StatusInternalServerError)
		return
	}
	var buf bytes.Buffer
	if err := tmpl.ExecuteTemplate(&buf, name, data); err != nil {
		s.logger.Error("render fragment", "name", name, "error", err)
		http.Error(w, "could not render fragment", http.StatusInternalServerError)
		return
	}
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	w.Header().Set("Cache-Control", "no-store")
	_, _ = w.Write(buf.Bytes())
}

func (s *Server) renderError(w http.ResponseWriter, r *http.Request, status int, title, message string) {
	data := ErrorPage{Title: title, Message: message, Code: fmt.Sprintf("%d", status)}
	var buf bytes.Buffer
	if err := s.errorTmpl.ExecuteTemplate(&buf, "error", data); err != nil {
		http.Error(w, message, status)
		return
	}
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	w.Header().Set("Cache-Control", "no-store")
	w.WriteHeader(status)
	_, _ = buf.WriteTo(w)
}

func (s *Server) notFound(w http.ResponseWriter, r *http.Request) {
	s.renderError(w, r, http.StatusNotFound, "Page not found", "The record may have been archived, or you may not have access to it.")
}

func redirectFlash(w http.ResponseWriter, r *http.Request, path, message string) {
	if message != "" {
		path += "?flash=" + url.QueryEscape(message)
	}
	http.Redirect(w, r, path, http.StatusSeeOther)
}

func (s *Server) handleStoreError(w http.ResponseWriter, r *http.Request, err error) {
	if errors.Is(err, store.ErrNotFound) {
		s.notFound(w, r)
		return
	}
	s.logger.Error("request failed", "path", r.URL.Path, "error", err)
	s.renderError(w, r, http.StatusInternalServerError, "Something went wrong", "The request could not be completed. Please try again.")
}

func clean(value string) string {
	return strings.TrimSpace(value)
}

func truncate(value string, max int) string {
	runes := []rune(value)
	if len(runes) <= max {
		return value
	}
	return string(runes[:max]) + "…"
}

func templateFuncs() template.FuncMap {
	return template.FuncMap{
		"icon":              icon,
		"formatMoney":       formatMoney,
		"formatDate":        formatDate,
		"formatDateTime":    formatDateTime,
		"formatTimeAgo":     formatTimeAgo,
		"dateInput":         dateInput,
		"initials":          initials,
		"firstName":         firstName,
		"stageClass":        stageClass,
		"stageBadgeClass":   stageBadgeClass,
		"stageBgClass":      stageBgClass,
		"fieldTypeLabel":    customFieldTypeLabel,
		"hasCustomFields":   hasCustomFields,
		"hasPrefix":         strings.HasPrefix,
		"activityIcon":      activityIcon,
		"activityTone":      activityTone,
		"activityToneClass": activityToneClass,
		"dueLabel":          dueLabel,
		"dueClass":          dueClass,
		"dueBadgeClass":     dueBadgeClass,
		"join":              strings.Join,
		"truncate":          truncate,
		"add":               func(a, b int) int { return a + b },
		"sub":               func(a, b int) int { return a - b },
		"currencySymbol":    currencySymbol,
		"opportunityValue":  opportunityValue,
		"percent":           percent,
		"urlquery":          url.QueryEscape,
	}
}

func formatMoney(value float64, currency string) string {
	symbol := currencySymbol(currency)
	negative := value < 0
	value = math.Abs(value)
	whole := math.Floor(value)
	decimals := math.Round((value - whole) * 100)
	wholeText := formatThousands(int64(whole))
	result := symbol + wholeText
	if decimals > 0 {
		result += fmt.Sprintf(".%02d", int(decimals))
	}
	if negative {
		result = "-" + result
	}
	return result
}

func formatThousands(value int64) string {
	digits := fmt.Sprintf("%d", value)
	if len(digits) <= 3 {
		return digits
	}
	var parts []string
	for len(digits) > 3 {
		parts = append([]string{digits[len(digits)-3:]}, parts...)
		digits = digits[:len(digits)-3]
	}
	parts = append([]string{digits}, parts...)
	return strings.Join(parts, ",")
}

func currencySymbol(currency string) string {
	switch strings.ToUpper(currency) {
	case "USD", "CAD", "AUD", "NZD", "SGD", "HKD":
		return "$"
	case "EUR":
		return "€"
	case "GBP":
		return "£"
	case "JPY":
		return "¥"
	case "SEK", "NOK", "DKK":
		return strings.ToUpper(currency) + " "
	default:
		if currency == "" {
			return "$"
		}
		return strings.ToUpper(currency) + " "
	}
}

func formatDate(value *time.Time) string {
	if value == nil {
		return "—"
	}
	return value.Format("Jan 2, 2006")
}

func formatDateTime(value time.Time) string {
	return value.Format("Jan 2, 2006 · 3:04 PM")
}

func dateInput(value *time.Time) string {
	if value == nil {
		return ""
	}
	return value.Format("2006-01-02")
}

func formatTimeAgo(value time.Time) string {
	delta := time.Since(value)
	switch {
	case delta < time.Minute:
		return "just now"
	case delta < time.Hour:
		return fmt.Sprintf("%dm ago", int(delta.Minutes()))
	case delta < 24*time.Hour:
		return fmt.Sprintf("%dh ago", int(delta.Hours()))
	case delta < 14*24*time.Hour:
		return fmt.Sprintf("%dd ago", int(delta.Hours()/24))
	default:
		return value.Format("Jan 2")
	}
}

func initials(name string) string {
	fields := strings.Fields(strings.TrimSpace(name))
	if len(fields) == 0 {
		return "?"
	}
	first := []rune(fields[0])
	out := strings.ToUpper(string(first[0]))
	if len(fields) > 1 {
		last := []rune(fields[len(fields)-1])
		out += strings.ToUpper(string(last[0]))
	}
	return out
}

func firstName(name string) string {
	fields := strings.Fields(strings.TrimSpace(name))
	if len(fields) == 0 {
		return name
	}
	return fields[0]
}

func stageClass(color string) string {
	if store.ValidStageColors[color] {
		return "stage-" + color
	}
	return "stage-slate"
}

func stageBadgeClass(color string) string {
	switch color {
	case "blue":
		return "badge-primary"
	case "green", "emerald":
		return "badge-success"
	case "amber", "yellow", "orange":
		return "badge-warning"
	case "red", "rose":
		return "badge-error"
	case "violet", "purple", "fuchsia", "pink":
		return "badge-secondary"
	case "teal", "cyan", "sky":
		return "badge-info"
	default:
		return "badge-neutral"
	}
}

func stageBgClass(color string) string {
	switch color {
	case "blue":
		return "primary/10"
	case "green", "emerald":
		return "success/10"
	case "amber", "yellow", "orange":
		return "warning/10"
	case "red", "rose":
		return "error/10"
	case "violet", "purple", "fuchsia", "pink":
		return "secondary/10"
	case "teal", "cyan", "sky":
		return "info/10"
	default:
		return "base-200"
	}
}

func activityToneClass(activityType string) string {
	switch {
	case strings.HasPrefix(activityType, "company_"):
		return "bg-primary text-primary-content"
	case strings.HasPrefix(activityType, "person_"):
		return "bg-secondary text-secondary-content"
	case strings.HasPrefix(activityType, "opportunity_") || activityType == "stage_changed":
		return "bg-warning text-warning-content"
	case activityType == "note_added":
		return "bg-info text-info-content"
	case strings.HasPrefix(activityType, "task_"):
		return "bg-success text-success-content"
	default:
		return "bg-base-200 text-base-content"
	}
}

func dueBadgeClass(due *time.Time, done bool) string {
	if due == nil || done {
		return "badge-neutral"
	}
	today := startOfDay(time.Now())
	target := time.Date(due.Year(), due.Month(), due.Day(), 0, 0, 0, 0, today.Location())
	switch {
	case target.Before(today):
		return "badge-error"
	case target.Equal(today):
		return "badge-warning"
	default:
		return "badge-info"
	}
}

func activityIcon(activityType string) string {
	switch {
	case strings.HasPrefix(activityType, "company_"):
		return "building"
	case strings.HasPrefix(activityType, "person_"):
		return "users"
	case strings.HasPrefix(activityType, "opportunity_") || activityType == "stage_changed":
		return "target"
	case activityType == "note_added":
		return "note"
	case strings.HasPrefix(activityType, "task_"):
		return "check-square"
	default:
		return "sparkle"
	}
}

func activityTone(activityType string) string {
	switch {
	case strings.HasPrefix(activityType, "company_"):
		return "blue"
	case strings.HasPrefix(activityType, "person_"):
		return "violet"
	case strings.HasPrefix(activityType, "opportunity_") || activityType == "stage_changed":
		return "amber"
	case activityType == "note_added":
		return "teal"
	case strings.HasPrefix(activityType, "task_"):
		return "green"
	default:
		return "slate"
	}
}

func startOfDay(t time.Time) time.Time {
	return time.Date(t.Year(), t.Month(), t.Day(), 0, 0, 0, 0, t.Location())
}

func dueLabel(due *time.Time, done bool) string {
	if due == nil {
		return "No due date"
	}
	if done {
		return due.Format("Jan 2")
	}
	today := startOfDay(time.Now())
	target := time.Date(due.Year(), due.Month(), due.Day(), 0, 0, 0, 0, today.Location())
	diff := int(target.Sub(today).Hours() / 24)
	switch diff {
	case 0:
		return "Today"
	case 1:
		return "Tomorrow"
	case -1:
		return "Yesterday"
	default:
		if diff < 0 {
			return fmt.Sprintf("%d days overdue", -diff)
		}
		return due.Format("Jan 2")
	}
}

func dueClass(due *time.Time, done bool) string {
	if due == nil || done {
		return "due-neutral"
	}
	today := startOfDay(time.Now())
	target := time.Date(due.Year(), due.Month(), due.Day(), 0, 0, 0, 0, today.Location())
	switch {
	case target.Before(today):
		return "due-overdue"
	case target.Equal(today):
		return "due-today"
	default:
		return "due-upcoming"
	}
}

func opportunityValue(o store.Opportunity) float64 {
	if o.StageIsWon || o.StageIsLost {
		return 0
	}
	return o.Amount
}

func percent(part, total float64) float64 {
	if total <= 0 {
		return 0
	}
	return math.Round(part / total * 100)
}
