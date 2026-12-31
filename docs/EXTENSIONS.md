# Extensions

Manja extensions are **compiled Go packages** registered explicitly at startup. They are trusted code linked into the Manja binary, not dynamically loaded plugins.

## Why compile-time instead of Go `plugin` or WASM?

- Go's `plugin` package only works on some platforms, requires exact matching toolchains and dependency versions, and makes deployments fragile.
- WASM adds a second runtime and a broad host API before there is a real need.
- Compiled extensions keep normal Go tooling: type checking, tests, race detector, `go vet`, static binaries, and container builds.

For untrusted third-party automation, the planned boundary is out-of-process webhooks, not in-process plugin loading.

## Package layout

```text
pkg/extension/                 Public API (HostAPIVersion = 2)
  extension.go                 Descriptor, Extension, Registry, Registrar, contributions
  platform.go                  v2 platform contracts (storage, secrets, jobs, records, enablement)
  request.go                   Trusted route request metadata in context
extensions/staledeals/         Built-in: stale deals dashboard widget
extensions/wonkickoff/         Built-in: kickoff note on won-stage event
extensions/savedviews/         Built-in: saved record filters
extensions/workflows/          Built-in: workflow rules reacting to domain events
extensions/customobjects/      Built-in: custom objects, fields, and record data
extensions/webhooks/           Built-in: signed outbound webhook delivery
extensions/apitokens/          Built-in: scoped personal access tokens and a token-authenticated JSON API
extensions/aiassist/           Built-in: workspace record Q&A assistant
internal/extensionhost/        Host adapter + outbox dispatcher + job dispatcher
  host.go                      Implements OpportunityReader, NoteWriter, and the v2 host services
  platform.go                  Extension migration runner (isolated ext_<id> schemas)
  secrets.go                   Scoped AES-GCM secret storage
internal/store/extension_platform.go   Settings, secrets, jobs, records, enablement stores
internal/web/extensions.go     Route gating, widgets, nav items, settings toggle
internal/db/migrations/0003_extensions.sql,
  0004_extension_platform.sql,
  0005_extension_secrets.sql,
  0006_extension_job_scope.sql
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
| `AddPublicRoute(PublicRoute)` | Unauthenticated route mounted at `/ext/{extensionID}{Path}`; the extension authenticates the request itself. |
| `AddMigration(name, sql)` | Forward-only migration for the extension's isolated `ext_<id>` schema. |
| `AddJob(name, handler)` | Durable job handler; runs through the job dispatcher with enablement checks and retries. |
| `HandleEvent(name, handler)` | Subscribe to a domain event or `"*"`. |

`Route` accepts GET, POST, PUT, PATCH, DELETE. The host wraps routes with:

1. session authentication;
2. the same workspace-enablement check as widgets and events;
3. CSRF verification for every non-GET/HEAD request;
4. `extension.RequestInfo` in the request context with trusted workspace, user, and CSRF data.

Public routes receive no session or CSRF enforcement from the host; the extension verifies its own token, signature, or provider state before acting.

Extensions do not receive a database pool or internal packages. Host capabilities are narrow interfaces in `pkg/extension`:

- `OpportunityReader.ListOpen(ctx, workspaceID, updatedBefore, limit)` — read-only open opportunity summaries.
- `NoteWriter.AddOnce(ctx, workspaceID, actorID, opportunityID, body, idempotencyKey)` — idempotent note creation.
- `RecordService` — list/get records by kind, add note, and create task, all scoped by workspace.
- `RecordWriter` — partial update and archive of companies, people, and opportunities with field/type/relation/workspace validation.
- `CustomObjectService` — list custom objects/fields, and list/get/create/update/delete custom object records with schema-backed validation.
- `JobQueue` — enqueue durable, idempotent background jobs.
- `SettingStore` — read/write workspace settings.
- `SecretStore` — scoped encrypted write-only secrets (AES-GCM with workspace/extension/key AAD).
- `Enablement` — check the workspace enablement override for an extension.
- `Storage` — run extension SQL against its isolated schema; all plugin SQL must use fully qualified `ext_<id>.table` names.

Add new host capabilities by defining the smallest consumer-side interface and implementing them in `internal/extensionhost`.

### Isolated schemas and migrations

Each extension ID gets its own PostgreSQL schema named `ext_<id>`. Migrations run once per extension in registration order, under an advisory lock, with the schema's search path scoped to `ext_<id>`. Migrations are forward-only: the recorded migration list is checked before running new SQL, so re-running an already applied migration is a no-op.

### Durable jobs

`AddJob(name, handler)` registers a job. Jobs are stored durably in `extension_jobs` with workspace scope and an idempotency key, so retries never duplicate a job. The job dispatcher:

- checks the extension's workspace enablement; jobs for a disabled extension are completed without invoking the handler;
- recovers panics and records the error, retrying up to the configured attempt limit;
- succeeds only when the handler returns nil.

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
- **`saved-views`** (`extensions/savedviews`, disabled by default) lets a workspace user save and share structured filters for companies, people, and opportunities, with edit/delete and run pages. Visible views also appear on the core list pages and apply via `?saved_view=<id>`. Routes: `/ext/saved-views/`, `/ext/saved-views/run/{id}`, `/ext/saved-views/edit/{id}`, `/ext/saved-views/update/{id}`.
- **`workflows`** (`extensions/workflows`, disabled by default) defines workspace rules that react to core domain events. Conditions include won-stage checks, payload equality, amount bounds, and stage-name lists; actions are `add_note`, `create_task`, or `add_note_and_task` with `{{record_title}}`, `{{event_name}}`, and `{{stage_name}}` placeholders. Rules can be edited, toggled, and deleted, and the page shows recent execution history. Routes: `/ext/workflows/`, `/ext/workflows/edit/{id}`, `/ext/workflows/update`.
- **`custom-objects`** (`extensions/customobjects`, disabled by default) defines custom objects with typed fields and stored record data. Routes: `/ext/custom-objects/`.
- **`webhooks`** (`extensions/webhooks`, disabled by default) registers workspace webhook endpoints, delivers signed outbound HTTP requests for matching domain events through durable jobs, and stores each endpoint's signing secret encrypted (write-only). Routes: `/ext/webhooks/`.
- **`api`** (`extensions/apitokens`, disabled by default) manages scoped personal access tokens and exposes a bearer-token-authenticated JSON API: list/detail/update/archive for companies, people, and opportunities; POST notes and tasks; and full custom-object record CRUD. Public routes: `/ext/api/v1/...`.
- **`aiassist`** (`extensions/aiassist`, disabled by default) answers workspace questions about companies, people, and opportunities through a host-rendered chat UI. Settings: `provider` (`deterministic` default or `openai`), `base_url`, `model`, `system_prompt`, and write-only secret `api_key`. User messages enqueue `generate_reply` durable jobs with idempotent `reply_to` inserts. Routes: `/ext/aiassist/`, `POST /ext/aiassist/settings`, `POST /ext/aiassist/settings/key`, `POST /ext/aiassist/settings/key/delete`.

## Testing

```bash
go test ./pkg/extension -count=1
TEST_DATABASE_URL='postgres://manja:manja@localhost:5432/manja_test?sslmode=disable' \
  go test ./... -count=1
```

Coverage includes registry validation/freezing, duplicate detection, route/method normalization, wildcard handlers, host service idempotency, workspace toggles, CSRF on toggles, widget visibility, event delivery through the real outbox, route gating (authentication, trusted request metadata, CSRF on mutations, disable → 404, and sidebar nav visibility), v2 migrations, settings, secrets, jobs, records, notes, tasks, cross-workspace denial, and enablement.

## Current limits

- Extensions are trusted compiled code; there is no sandbox for untrusted Third-party code.
- No marketplace or runtime installation.
- Extension settings use `SettingStore` per extension (for example AI provider settings); there is no generic host settings UI.
- No record action buttons or custom field types yet.
- Team invitations show the invite link once at creation; email delivery is not built in.
