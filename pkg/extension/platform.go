package extension

import (
	"context"
	"encoding/json"
	"fmt"
	"html/template"
	"net/http"
	"regexp"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
)

var migrationNamePattern = regexp.MustCompile(`^[a-z0-9][a-z0-9_]{1,59}$`)

// Migration is one forward-only SQL migration owned by an extension. The host
// creates a schema named ext_<extensionID> before applying it.
type Migration struct {
	ExtensionID string
	Name        string
	SQL         string
}

// Job is a durable, workspace-scoped background task delivered at least once.
type Job struct {
	ID          int64
	ExtensionID string
	WorkspaceID string
	Name        string
	Payload     json.RawMessage
	Attempts    int
}

// JobHandler runs one durable extension job. It must be idempotent.
type JobHandler func(ctx context.Context, job Job) error

// RegisteredJob pairs a job name with its owning extension.
type RegisteredJob struct {
	ExtensionID string
	Name        string
	Handler     JobHandler
}

// JobRequest enqueues an extension job. IdempotencyKey is optional; when set,
// the same extension/name/key combination is only enqueued once.
type JobRequest struct {
	WorkspaceID    string
	ExtensionID    string
	Name           string
	Payload        any
	RunAt          time.Time
	IdempotencyKey string
}

// JobQueue enqueues durable jobs for background workers.
type JobQueue interface {
	Enqueue(ctx context.Context, request JobRequest) error
}

// Storage gives an extension SQL access to its own extension schema. Extensions
// are trusted compiled code; they must not use it to query core tables.
type Storage interface {
	Exec(ctx context.Context, sql string, args ...any) (pgconn.CommandTag, error)
	Query(ctx context.Context, sql string, args ...any) (pgx.Rows, error)
	QueryRow(ctx context.Context, sql string, args ...any) pgx.Row
}

// SettingStore stores per-workspace JSON settings owned by an extension.
type SettingStore interface {
	GetSetting(ctx context.Context, workspaceID, extensionID, key string) (json.RawMessage, bool, error)
	SetSetting(ctx context.Context, workspaceID, extensionID, key string, value any) error
	DeleteSetting(ctx context.Context, workspaceID, extensionID, key string) error
}

// PublicRoute is mounted without a session or CSRF check. The extension must
// authenticate the request itself (token, HMAC signature, or OAuth state).
type PublicRoute struct {
	ExtensionID string
	Method      string
	Path        string
	Handler     http.HandlerFunc
}

// Enablement lets a plugin verify its workspace toggle from unauthenticated
// routes where the host cannot resolve a workspace from a session. Plugins pass
// their descriptor's DefaultEnabled value.
type Enablement interface {
	ExtensionEnabled(ctx context.Context, workspaceID, extensionID string, defaultEnabled bool) (bool, error)
}

// SecretStore stores encrypted, write-only per-workspace extension secrets.
// Values are encrypted at rest by the host and never rendered automatically.
type SecretStore interface {
	PutSecret(ctx context.Context, workspaceID, extensionID, key string, value []byte) error
	GetSecret(ctx context.Context, workspaceID, extensionID, key string) ([]byte, bool, error)
	DeleteSecret(ctx context.Context, workspaceID, extensionID, key string) error
}

// Page is the host-owned shell rendered by an extension route.
type Page struct {
	Title    string
	Subtitle string
	Active   string
	Body     template.HTML
	Actions  template.HTML
}

// PageRenderer renders a page inside the host navigation shell.
type PageRenderer interface {
	RenderExtensionPage(w http.ResponseWriter, r *http.Request, page Page) error
}

type pageRendererKey struct{}

// WithPageRenderer attaches the host renderer to an extension request.
func WithPageRenderer(ctx context.Context, renderer PageRenderer) context.Context {
	return context.WithValue(ctx, pageRendererKey{}, renderer)
}

// RenderPage renders body inside Manja's authenticated shell.
func RenderPage(w http.ResponseWriter, r *http.Request, page Page) error {
	renderer, ok := r.Context().Value(pageRendererKey{}).(PageRenderer)
	if !ok {
		return fmt.Errorf("extension page renderer unavailable")
	}
	return renderer.RenderExtensionPage(w, r, page)
}

// RecordKind identifies a core CRM record exposed through RecordService.
type RecordKind string

const (
	RecordCompany     RecordKind = "company"
	RecordPerson      RecordKind = "person"
	RecordOpportunity RecordKind = "opportunity"
)

// Record is a workspace-scoped, read-only view of a core CRM record.
type Record struct {
	ID        string         `json:"id"`
	Kind      RecordKind     `json:"kind"`
	Title     string         `json:"title"`
	Subtitle  string         `json:"subtitle"`
	Fields    map[string]any `json:"fields"`
	CreatedAt time.Time      `json:"created_at"`
	UpdatedAt time.Time      `json:"updated_at"`
}

// RecordFilter narrows a record list.
type RecordFilter struct {
	Search string
	Sort   string
	Limit  int
}

// TaskInput creates a task linked to a core record.
type TaskInput struct {
	Title       string
	Description string
	DueDate     *time.Time
	RelatedType string
	RelatedID   string
}

// RecordService exposes workspace-scoped reads and narrow writes to extensions.
type RecordService interface {
	ListRecords(ctx context.Context, workspaceID string, kind RecordKind, filter RecordFilter) ([]Record, error)
	GetRecord(ctx context.Context, workspaceID string, kind RecordKind, id string) (Record, error)
	AddRecordNoteOnce(ctx context.Context, workspaceID, actorID string, kind RecordKind, id, body, idempotencyKey string) error
	CreateTask(ctx context.Context, workspaceID, actorID string, input TaskInput) (string, error)
}

// SchemaName returns the isolated PostgreSQL schema assigned to an extension.
func SchemaName(extensionID string) string {
	return "ext_" + strings.ReplaceAll(extensionID, "-", "_")
}
