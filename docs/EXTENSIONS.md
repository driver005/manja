# Extensions

Manja extensions are **compiled Go packages** registered explicitly at startup. They are trusted code linked into the Manja binary, not dynamically loaded plugins.

## Why compile-time instead of Go `plugin` or WASM?

- Go's `plugin` package only works on some platforms, requires exact matching toolchains and dependency versions, and makes deployments fragile.
- WASM adds a second runtime and a broad host API before there is a real need.
- Compiled extensions keep normal Go tooling: type checking, tests, race detector, `go vet`, static binaries, and container builds.

For untrusted third-party automation, the planned boundary is out-of-process webhooks, not in-process plugin loading.

## Package layout

```text
pkg/extension/                 Public API (HostAPIVersion = 1)
  extension.go                 Descriptor, Extension, Registry, Registrar, contributions
  request.go                   Trusted route request metadata in context
extensions/staledeals/         Built-in: stale deals dashboard widget
extensions/wonkickoff/         Built-in: kickoff note on won-stage event
internal/extensionhost/        Host adapter + outbox dispatcher
  host.go                      Implements OpportunityReader and NoteWriter
  dispatcher.go                Durable event delivery
internal/store/extension_store.go   Enablement, outbox, idempotent notes
internal/web/extensions.go     Route gating, widgets, nav items, settings toggle
internal/db/migrations/0003_extensions.sql
```

## Authoring an extension

Implement `extension.Extension`:

```go
type Extension interface {
    Descriptor() Descriptor
    Register(reg *Registrar, deps Deps) error
}
```

Register with `NewRegistry` in `main.go` (or a dedicated composition helper), passing host services from `extensionhost.NewHost(st).Deps()`. `NewRegistry` validates descriptors and contributions, detects conflicts, then freezes the registry. A `Registrar` kept after registration returns `ErrRegistryFrozen` on further calls.

### Descriptor

- `ID`: lowercase slug matching `^[a-z][a-z0-9-]{1,39}$`.
- `Name`, `Description`: shown in the Settings extension list.
- `Version`: semantic version such as `1.0.0`.
- `DefaultEnabled`: workspace default when no explicit override exists.

### Contributions

| Method | Purpose |
| --- | --- |
| `AddWidget(Widget)` | Dashboard card. `Render(ctx, ViewContext)` returns trusted `template.HTML`; errors/panics hide only that widget. Timeout: 3 seconds. |
| `AddNavItem(NavItem)` | Sidebar entry for enabled extensions. |
| `AddRoute(Route)` | HTTP route mounted at `/ext/{extensionID}{Path}`. |
| `HandleEvent(name, handler)` | Subscribe to a domain event or `"*"`. |

`Route` accepts GET, POST, PUT, PATCH, DELETE. The host wraps routes with:

1. session authentication;
2. the same workspace-enablement check as widgets and events;
3. CSRF verification for every non-GET/HEAD request;
4. `extension.RequestInfo` in the request context with trusted workspace, user, and CSRF data.

Extensions do not receive a database pool or internal packages. Host capabilities are narrow interfaces in `pkg/extension`:

- `OpportunityReader.ListOpen(ctx, workspaceID, updatedBefore, limit)` — read-only open opportunity summaries.
- `NoteWriter.AddOnce(ctx, workspaceID, actorID, opportunityID, body, idempotencyKey)` — idempotent note creation.

Add new host capabilities by defining the smallest consumer-side interface and implementing it in `internal/extensionhost`.

## Domain events and outbox

Events are stored in `domain_events` in the **same transaction** as the CRM change. The dispatcher delivers at least once.

Event names currently emitted:

- `company.created`, `company.updated`, `company.archived`
- `person.created`, `person.updated`, `person.archived`
- `opportunity.created`, `opportunity.updated`, `opportunity.stage_changed`, `opportunity.archived`
- `note.added`
- `task.created`, `task.completed`, `task.reopened`, `task.deleted`

`opportunity.stage_changed` payload includes `name`, `from_stage_id`, `from_stage_name`, `to_stage_id`, `to_stage_name`, `is_won`, and `is_lost`. `Event.EntityID` is the opportunity ID.

### Delivery guarantees

- Claims use `FOR UPDATE SKIP LOCKED` with a two-minute `locked_until` lease, so multiple app instances can poll safely.
- Each handler runs with a 10-second timeout; panics are recovered and treated as handler errors.
- Failures retry with backoff (`5s * 2^attempts`, capped at one hour) up to 8 attempts, then set `failed_at`. `attempts` and `last_error` are recorded.
- Successful events set `processed_at`. Processed/failed events are pruned after 30 days (hourly prune pass).
- Delivery is **at least once**. Handlers must be idempotent. Use `Event.ID` or idempotent host services.
- Disabled extensions receive no events. Events are completed without invoking handlers when no enabled handler subscribes.
- Outbox processing starts with `serve` and stops when the signal context is cancelled.

`NoteWriter.AddOnce` is backed by a partial unique index on `(workspace_id, idempotency_key)`, so retries of the same event cannot duplicate a note. It writes an activity entry and emits `note.added` only when a row is actually inserted.

## Enablement and settings

`workspace_extensions` stores explicit `enabled` overrides per workspace. Missing rows use `Descriptor.DefaultEnabled`. `internal/extensionhost.EffectiveEnabled` overlays overrides on defaults.

The Settings page lists compiled extensions and uses daisyUI toggle controls. Toggling posts to `/settings/extensions/{id}` with CSRF, flips enablement, and redirects with feedback. Disabled extensions return 404 on their routes and disappear from widgets/navigation for that workspace. Other workspaces are unaffected.

## Built-in extensions

- **`stale-deals`** (`extensions/staledeals`, enabled by default) adds a dashboard widget listing up to five open opportunities not updated in 14 days. It registers no routes or event handlers.
- **`won-kickoff`** (`extensions/wonkickoff`, disabled by default) subscribes to `opportunity.stage_changed`; when `is_won` is true, it adds a kickoff checklist note exactly once per event.

## Testing

```bash
go test ./pkg/extension -count=1
TEST_DATABASE_URL='postgres://manja:manja@localhost:5432/manja_test?sslmode=disable' \
  go test ./... -count=1
```

Coverage includes registry validation/freezing, duplicate detection, route/method normalization, wildcard handlers, host service idempotency, workspace toggles, CSRF on toggles, widget visibility, event delivery through the real outbox, and route gating (authentication, trusted request metadata, CSRF on mutations, disable → 404, and sidebar nav visibility). The Playwright workflow toggles `stale-deals`, enables `won-kickoff`, moves an opportunity to Closed Won, and waits for the dispatcher-created note.

## Current limits

- Extensions are trusted compiled code; there is no sandbox for untrusted Third-party code.
- No marketplace or runtime installation.
- Extension settings beyond enable/disable are stored in `workspace_extensions.settings` but no schema/UI exists yet.
- No record action buttons, settings panels, custom field types, or background job registration yet.
- No external webhook delivery yet.
