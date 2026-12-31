// Package extension defines Manja CRM's public, compile-time extension API.
//
// Extensions are trusted Go packages linked into the Manja binary. They are
// registered explicitly at startup, receive narrow host services, and never
// touch the database pool or internal application packages directly.
package extension

import (
	"context"
	"errors"
	"fmt"
	"html/template"
	"net/http"
	"regexp"
	"strings"
	"time"
)

// HostAPIVersion is the compatibility contract between the host and extensions.
// Breaking API changes must increment it.
const HostAPIVersion = 2

var (
	ErrRegistryFrozen = errors.New("extension registry is frozen")
	ErrInvalid        = errors.New("invalid extension contribution")
)

var (
	idPattern     = regexp.MustCompile(`^[a-z][a-z0-9-]{1,39}$`)
	eventPattern  = regexp.MustCompile(`^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]+)+$`)
	versionPatt   = regexp.MustCompile(`^[0-9]+\.[0-9]+\.[0-9]+([+-][A-Za-z0-9.-]+)?$`)
	routePathPatt = regexp.MustCompile(`^/[A-Za-z0-9_./{}:-]*$`)
)

// Descriptor describes an extension to the host and workspace administrators.
type Descriptor struct {
	ID             string
	Name           string
	Description    string
	Version        string
	DefaultEnabled bool
}

// Extension is implemented by every compiled extension.
type Extension interface {
	Descriptor() Descriptor
	Register(reg *Registrar, deps Deps) error
}

// Deps contains the host services available to extensions. Services are
// workspace-scoped through their method arguments and are safe for concurrent use.
type Deps struct {
	Opportunities OpportunityReader
	Notes         NoteWriter
	Records       RecordService
	RecordWriter  RecordWriter
	CustomObjects CustomObjectService
	Activities    ActivityService
	Jobs          JobQueue
	Settings      SettingStore
	Secrets       SecretStore
	Enablement    Enablement
	Storage       Storage
	Now           func() time.Time
}

// Opportunity is a small read-model exposed to extensions.
type Opportunity struct {
	ID          string
	Name        string
	CompanyName string
	StageName   string
	Amount      float64
	Currency    string
	CloseDate   *time.Time
	UpdatedAt   time.Time
}

// OpportunityReader is a read-only, workspace-scoped view of open opportunities.
type OpportunityReader interface {
	ListOpen(ctx context.Context, workspaceID string, updatedBefore time.Time, limit int) ([]Opportunity, error)
}

// NoteWriter adds notes to opportunities. AddOnce must be idempotent for a
// given workspace and idempotency key so at-least-once event delivery is safe.
type NoteWriter interface {
	AddOnce(ctx context.Context, workspaceID, actorID, opportunityID, body, idempotencyKey string) error
}

// WidgetSize controls how much horizontal space a dashboard widget receives.
type WidgetSize string

const (
	WidgetSizeNormal WidgetSize = "normal"
	WidgetSizeWide   WidgetSize = "wide"
)

// ViewContext carries authenticated, trusted context for widget rendering.
type ViewContext struct {
	WorkspaceID   string
	WorkspaceName string
	UserID        string
	UserName      string
	CSRF          string
}

// WidgetRenderFunc returns trusted HTML for a dashboard widget. Errors and
// panics are contained by the host and only hide that widget.
type WidgetRenderFunc func(ctx context.Context, view ViewContext) (template.HTML, error)

// Widget contributes a dashboard card.
type Widget struct {
	ExtensionID string
	ID          string
	Title       string
	Subtitle    string
	Size        WidgetSize
	Render      WidgetRenderFunc
}

// NavItem contributes an item to the primary sidebar.
type NavItem struct {
	ExtensionID string
	ID          string
	Label       string
	Href        string
	Icon        string
}

// Route registers an HTTP handler under /ext/{extensionID}{Path}. Non-GET/HEAD
// requests are CSRF-protected by the host before Handler runs.
type Route struct {
	ExtensionID string
	Method      string
	Path        string
	Handler     http.HandlerFunc
}

// Event is a durable domain event delivered at least once.
type Event struct {
	ID          int64
	Name        string
	WorkspaceID string
	ActorID     string
	EntityType  string
	EntityID    string
	Payload     map[string]any
	OccurredAt  time.Time
}

// EventHandler handles one event. It must be idempotent; use Event.ID and
// idempotent host services when performing side effects.
type EventHandler func(ctx context.Context, event Event) error

// RegisteredHandler pairs an event handler with its owning extension.
type RegisteredHandler struct {
	ExtensionID string
	Name        string
	Handler     EventHandler
}

// Registrar is handed to one extension during registration. After NewRegistry
// returns, every Registrar is frozen and refuses further changes.
type Registrar struct {
	registry    *Registry
	extensionID string
}

func (r *Registrar) AddWidget(widget Widget) error {
	if r.registry.frozen {
		return ErrRegistryFrozen
	}
	widget.ExtensionID = r.extensionID
	if strings.TrimSpace(widget.ID) == "" || strings.TrimSpace(widget.Title) == "" || widget.Render == nil {
		return fmt.Errorf("%w: widget requires id, title, and render function", ErrInvalid)
	}
	if widget.Size == "" {
		widget.Size = WidgetSizeNormal
	}
	if widget.Size != WidgetSizeNormal && widget.Size != WidgetSizeWide {
		return fmt.Errorf("%w: unsupported widget size %q", ErrInvalid, widget.Size)
	}
	for _, existing := range r.registry.widgets {
		if existing.ExtensionID == widget.ExtensionID && existing.ID == widget.ID {
			return fmt.Errorf("%w: duplicate widget %q", ErrInvalid, widget.ID)
		}
	}
	r.registry.widgets = append(r.registry.widgets, widget)
	return nil
}

func (r *Registrar) AddNavItem(item NavItem) error {
	if r.registry.frozen {
		return ErrRegistryFrozen
	}
	item.ExtensionID = r.extensionID
	if strings.TrimSpace(item.ID) == "" || strings.TrimSpace(item.Label) == "" || !strings.HasPrefix(item.Href, "/") {
		return fmt.Errorf("%w: nav item requires id, label, and an absolute href", ErrInvalid)
	}
	for _, existing := range r.registry.navItems {
		if existing.ExtensionID == item.ExtensionID && existing.ID == item.ID {
			return fmt.Errorf("%w: duplicate nav item %q", ErrInvalid, item.ID)
		}
	}
	r.registry.navItems = append(r.registry.navItems, item)
	return nil
}

func (r *Registrar) AddRoute(route Route) error {
	if r.registry.frozen {
		return ErrRegistryFrozen
	}
	route.ExtensionID = r.extensionID
	route.Method = strings.ToUpper(strings.TrimSpace(route.Method))
	switch route.Method {
	case "GET", "POST", "PUT", "PATCH", "DELETE":
	default:
		return fmt.Errorf("%w: unsupported route method %q", ErrInvalid, route.Method)
	}
	if !routePathPatt.MatchString(route.Path) || strings.Contains(route.Path, "..") || route.Handler == nil {
		return fmt.Errorf("%w: route needs a valid path and handler", ErrInvalid)
	}
	for _, existing := range append(append([]Route(nil), r.registry.routes...), publicAsRoutes(r.registry.publicRoutes)...) {
		if existing.ExtensionID == route.ExtensionID && existing.Method == route.Method && existing.Path == route.Path {
			return fmt.Errorf("%w: duplicate route %s %s", ErrInvalid, route.Method, route.Path)
		}
	}
	r.registry.routes = append(r.registry.routes, route)
	return nil
}

// AddMigration registers a forward-only SQL migration for the extension's
// isolated schema. Migrations run in registration order.
func (r *Registrar) AddMigration(name, sql string) error {
	if r.registry.frozen {
		return ErrRegistryFrozen
	}
	name = strings.TrimSpace(name)
	if !migrationNamePattern.MatchString(name) || strings.TrimSpace(sql) == "" {
		return fmt.Errorf("%w: migration requires a valid name and SQL", ErrInvalid)
	}
	for _, existing := range r.registry.migrations {
		if existing.ExtensionID == r.extensionID && existing.Name == name {
			return fmt.Errorf("%w: duplicate migration %q", ErrInvalid, name)
		}
	}
	r.registry.migrations = append(r.registry.migrations, Migration{
		ExtensionID: r.extensionID, Name: name, SQL: sql,
	})
	return nil
}

// AddJob registers a durable background job handler for this extension.
func (r *Registrar) AddJob(name string, handler JobHandler) error {
	if r.registry.frozen {
		return ErrRegistryFrozen
	}
	name = strings.TrimSpace(name)
	if !migrationNamePattern.MatchString(name) || handler == nil {
		return fmt.Errorf("%w: job requires a valid name and handler", ErrInvalid)
	}
	for _, existing := range r.registry.jobs {
		if existing.ExtensionID == r.extensionID && existing.Name == name {
			return fmt.Errorf("%w: duplicate job %q", ErrInvalid, name)
		}
	}
	r.registry.jobs = append(r.registry.jobs, RegisteredJob{
		ExtensionID: r.extensionID, Name: name, Handler: handler,
	})
	return nil
}

// AddPublicRoute adds an unauthenticated HTTP route under the extension
// namespace. The extension must verify its own token, signature, or OAuth state.
func (r *Registrar) AddPublicRoute(route PublicRoute) error {
	if r.registry.frozen {
		return ErrRegistryFrozen
	}
	route.ExtensionID = r.extensionID
	route.Method = strings.ToUpper(strings.TrimSpace(route.Method))
	switch route.Method {
	case "GET", "POST", "PUT", "PATCH", "DELETE":
	default:
		return fmt.Errorf("%w: unsupported public route method %q", ErrInvalid, route.Method)
	}
	if !routePathPatt.MatchString(route.Path) || strings.Contains(route.Path, "..") || route.Handler == nil {
		return fmt.Errorf("%w: public route needs a valid path and handler", ErrInvalid)
	}
	for _, existing := range append(append([]Route(nil), r.registry.routes...), publicAsRoutes(r.registry.publicRoutes)...) {
		if existing.ExtensionID == route.ExtensionID && existing.Method == route.Method && existing.Path == route.Path {
			return fmt.Errorf("%w: duplicate route %s %s", ErrInvalid, route.Method, route.Path)
		}
	}
	r.registry.publicRoutes = append(r.registry.publicRoutes, route)
	return nil
}

func publicAsRoutes(routes []PublicRoute) []Route {
	result := make([]Route, 0, len(routes))
	for _, route := range routes {
		result = append(result, Route{ExtensionID: route.ExtensionID, Method: route.Method, Path: route.Path})
	}
	return result
}

func (r *Registrar) HandleEvent(name string, handler EventHandler) error {
	if r.registry.frozen {
		return ErrRegistryFrozen
	}
	name = strings.TrimSpace(name)
	if name != "*" && !eventPattern.MatchString(name) {
		return fmt.Errorf("%w: event name %q must look like object.action", ErrInvalid, name)
	}
	if handler == nil {
		return fmt.Errorf("%w: event handler is nil", ErrInvalid)
	}
	r.registry.handlers = append(r.registry.handlers, RegisteredHandler{
		ExtensionID: r.extensionID, Name: name, Handler: handler,
	})
	return nil
}

// Registry is the immutable compiled result of registering extensions.
type Registry struct {
	frozen       bool
	descriptors  []Descriptor
	byID         map[string]Descriptor
	widgets      []Widget
	navItems     []NavItem
	routes       []Route
	publicRoutes []PublicRoute
	migrations   []Migration
	jobs         []RegisteredJob
	handlers     []RegisteredHandler
}

// NewRegistry validates descriptors, registers each extension, and freezes the result.
func NewRegistry(extensions []Extension, deps Deps) (*Registry, error) {
	if deps.Now == nil {
		deps.Now = time.Now
	}
	registry := &Registry{byID: make(map[string]Descriptor, len(extensions))}
	for _, ext := range extensions {
		if ext == nil {
			return nil, fmt.Errorf("%w: nil extension", ErrInvalid)
		}
		descriptor := ext.Descriptor()
		if !idPattern.MatchString(descriptor.ID) {
			return nil, fmt.Errorf("%w: invalid extension id %q", ErrInvalid, descriptor.ID)
		}
		if _, exists := registry.byID[descriptor.ID]; exists {
			return nil, fmt.Errorf("%w: duplicate extension id %q", ErrInvalid, descriptor.ID)
		}
		if strings.TrimSpace(descriptor.Name) == "" || !versionPatt.MatchString(descriptor.Version) {
			return nil, fmt.Errorf("%w: extension %q needs a name and semantic version", ErrInvalid, descriptor.ID)
		}
		registry.byID[descriptor.ID] = descriptor
		registry.descriptors = append(registry.descriptors, descriptor)
		registrar := &Registrar{registry: registry, extensionID: descriptor.ID}
		if err := ext.Register(registrar, deps); err != nil {
			return nil, fmt.Errorf("register extension %s: %w", descriptor.ID, err)
		}
	}
	registry.frozen = true
	return registry, nil
}

func (r *Registry) IsFrozen() bool { return r != nil && r.frozen }

// Descriptors returns all compiled extensions in registration order.
func (r *Registry) Descriptors() []Descriptor {
	if r == nil {
		return nil
	}
	return append([]Descriptor(nil), r.descriptors...)
}

// Descriptor returns one extension descriptor.
func (r *Registry) Descriptor(id string) (Descriptor, bool) {
	if r == nil {
		return Descriptor{}, false
	}
	descriptor, ok := r.byID[id]
	return descriptor, ok
}

// DefaultEnabled reports an extension's default enablement.
func (r *Registry) DefaultEnabled(id string) bool {
	descriptor, ok := r.Descriptor(id)
	return ok && descriptor.DefaultEnabled
}

// Widgets returns all compiled widgets.
func (r *Registry) Widgets() []Widget {
	if r == nil {
		return nil
	}
	return append([]Widget(nil), r.widgets...)
}

// NavItems returns all compiled navigation contributions.
func (r *Registry) NavItems() []NavItem {
	if r == nil {
		return nil
	}
	return append([]NavItem(nil), r.navItems...)
}

// Routes returns all compiled HTTP routes.
func (r *Registry) Routes() []Route {
	if r == nil {
		return nil
	}
	return append([]Route(nil), r.routes...)
}

// PublicRoutes returns all unauthenticated extension routes.
func (r *Registry) PublicRoutes() []PublicRoute {
	if r == nil {
		return nil
	}
	return append([]PublicRoute(nil), r.publicRoutes...)
}

// Migrations returns all registered extension migrations in registration order.
func (r *Registry) Migrations() []Migration {
	if r == nil {
		return nil
	}
	return append([]Migration(nil), r.migrations...)
}

// Jobs returns all registered extension jobs.
func (r *Registry) Jobs() []RegisteredJob {
	if r == nil {
		return nil
	}
	return append([]RegisteredJob(nil), r.jobs...)
}

// JobHandler returns the handler registered for an extension job.
func (r *Registry) JobHandler(extensionID, name string) (JobHandler, bool) {
	if r == nil {
		return nil, false
	}
	for _, job := range r.jobs {
		if job.ExtensionID == extensionID && job.Name == name {
			return job.Handler, true
		}
	}
	return nil, false
}

// HandlersFor returns handlers subscribed to an exact event name plus wildcard handlers.
func (r *Registry) HandlersFor(name string) []RegisteredHandler {
	if r == nil {
		return nil
	}
	handlers := make([]RegisteredHandler, 0, len(r.handlers))
	for _, registered := range r.handlers {
		if registered.Name == name || registered.Name == "*" {
			handlers = append(handlers, registered)
		}
	}
	return handlers
}
