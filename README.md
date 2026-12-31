# Manja CRM

A focused, working CRM written in Go. Manage companies, people, opportunities, notes, and tasks in one server-rendered workspace. Built as a clean-room alternative inspired by the workflows of modern CRMs such as Twenty, with no Twenty code, branding, or enterprise files.

![Manja CRM dashboard](docs/screenshots/dashboard.png)

## What works

- **Accounts and auth** — email/password signup, Argon2id password hashing, server-side sessions, CSRF protection, sign out.
- **Workspaces and team access** — every account gets an isolated workspace with its own records, pipeline, and activity history. Invite teammates by link, assign owner/admin/member roles, manage members and pending invitations on `/team`, and switch between workspaces from the sidebar.
- **Companies** — create, view, edit, archive, search, sort, and track people and open pipeline per account.
- **People** — contact records linked to companies, with email, phone, role, location, notes, and related deals.
- **Opportunities** — value, currency, close date, company, primary contact, owner, and pipeline stage.
- **Pipeline board** — drag deals between stages; changes persist instantly through a JSON endpoint with CSRF protection. A table view is available as an alternative.
- **Notes and activity** — add notes to companies, people, or opportunities; meaningful events appear in a per-record activity timeline.
- **Tasks** — create tasks linked to a record, set due dates, complete/reopen, delete, and filter by open/completed/all. Overdue tasks are highlighted on the dashboard.
- **Dashboard** — open pipeline, won-this-quarter value, active company and people counts, task reminders, recent opportunities, pipeline overview, and recent activity.
- **Settings** — rename your workspace, add pipeline stages, and manage workspace-specific custom fields and extensions. Owner/admin roles can mutate settings; members have read-only access.
- **Custom fields** — add text, number, date, checkbox, or dropdown fields to companies, people, and opportunities. Fields render on record forms and overviews, validate input, and remove their stored values when deleted.
- **Calendar view** — see opportunities on their expected close date in a Monday-first month grid alongside board and table views.
- **CSV import and export** — export the active list, download sample CSVs, and import companies, people, or opportunities with lookup resolution and all-or-nothing validation.
- **Global command palette** — press `Ctrl/Cmd+K` to search companies, people, and opportunities through an HTMX-powered live search inside a daisyUI modal.
- **Extensions** — compile-time Go extension API v2 (`pkg/extension`, `HostAPIVersion = 2`) with isolated `ext_<id>` schemas, forward-only migrations, durable jobs, workspace settings, encrypted write-only secrets, host-rendered pages, a record service with writer, custom-object service, enablement checks, and public routes. Built-ins: **Stale deals** widget (enabled by default), **Won kickoff note** automation, **Saved views**, **Workflows**, **Custom objects**, **Webhooks**, **API tokens**, and **AI Assistant** (disabled by default unless enabled per workspace). See [docs/EXTENSIONS.md](docs/EXTENSIONS.md).
- **UI component system** — daisyUI 5 default light theme (`themes: light --default`) with stock daisyUI components (buttons, cards, inputs, alerts, badges, modals, menus, toggles). Manja keeps its page layout, brand typography, and navigation shell. Tailwind CSS 4 compiles from `web/styles/daisy.css`; the compiled CSS is committed, so Go builds do not require Node.
- **Responsive UI** — server-rendered HTML, daisyUI/Tailwind styling, a small amount of vanilla JavaScript, HTMX for search fragments, self-hosted Geist + Instrument Serif typography.
- **Operations** — single Go binary with embedded templates/assets/migrations, health endpoint, Docker Compose, graceful shutdown, structured request logs.

| Pipeline board | Tasks |
| --- | --- |
| ![Opportunity board](docs/screenshots/opportunities-board.png) | ![Tasks](docs/screenshots/tasks.png) |

| Command palette | Calendar |
| --- | --- |
| ![Command palette](docs/screenshots/command-palette.png) | ![Calendar view](docs/screenshots/calendar.png) |

| Custom fields in Settings | CSV import |
| --- | --- |
| ![Custom fields](docs/screenshots/settings.png) | ![CSV import](docs/screenshots/import.png) |

See [docs/TWENTY-GAP-ANALYSIS.md](docs/TWENTY-GAP-ANALYSIS.md) for the current Twenty feature comparison and next priorities.

## Quick start with Docker Compose

Requirements: Docker with Compose v2.

```bash
docker compose up --build
```

Open <http://localhost:8080>.

A demo workspace is created on first start:

| Email | Password |
| --- | --- |
| `demo@manja.app` | `manja-demo` |

The demo hint only appears on the sign-in page while that account exists. You can also create your own workspace from `/signup`.

Data is stored in the `manja_pgdata` volume and survives container restarts (`docker compose down`). To wipe all data and start fresh, run `docker compose down -v`.

If port 8080 or 5432 is already in use:

```bash
APP_PORT=18080 POSTGRES_PORT=55432 docker compose up --build
```

## Local development

Requirements: Go 1.25+ and PostgreSQL 14+ (developed against PostgreSQL 17).

```bash
# Start PostgreSQL however you prefer, then point DATABASE_URL at it.
export DATABASE_URL='postgres://manja:manja@localhost:5432/manja?sslmode=disable'

go run . migrate
go run . seed-demo    # optional demo workspace
go run . serve        # http://localhost:8080
```

Useful commands:

```bash
go run . serve -addr 127.0.0.1:8080 -seed-demo
go run . version
make test
make build            # writes bin/manja
make docker-up
```

The binary commands are:

| Command | Purpose |
| --- | --- |
| `manja serve` | Run migrations and start the HTTP server |
| `manja migrate` | Apply embedded migrations and exit |
| `manja seed-demo` | Apply migrations and create the demo workspace if missing (idempotent) |
| `manja version` | Print the app name |

`serve` accepts `-addr` and `-seed-demo`.

## Configuration

| Variable | Default | Notes |
| --- | --- | --- |
| `DATABASE_URL` | `postgres://manja:manja@localhost:5432/manja?sslmode=disable` | PostgreSQL connection string |
| `APP_ADDR` | `:8080` | HTTP listen address |
| `APP_NAME` | `Manja CRM` | Display name passed to the web server |
| `SEED_DEMO` | `false` | Default for `serve -seed-demo`; Compose sets `true` |
| `SESSION_TTL_HOURS` | `168` | Session lifetime in hours (7 days) |
| `MANJA_SECRET_KEY` | *(unset)* | Encryption key for extension secret storage (AES-GCM); required only when an extension stores secrets, such as Webhooks. Without it those writes fail. |
| `COOKIE_SECURE` | `false` | Set to `true` when serving over HTTPS |
| `APP_PORT` | `8080` | Compose host port for the app |
| `POSTGRES_PORT` | `5432` | Compose host port for PostgreSQL |

For any internet-facing deployment: terminate TLS in front of the app, set `COOKIE_SECURE=true`, leave `SEED_DEMO=false` (or replace the demo password), and back up PostgreSQL.

## Testing

Unit tests run without external services:

```bash
go test ./...
```

PostgreSQL integration tests cover the full HTTP record workflow, validation, CSRF rejection, session protection, and cross-workspace isolation. They are skipped unless `TEST_DATABASE_URL` is set:

```bash
TEST_DATABASE_URL='postgres://manja:manja@localhost:5432/manja_test?sslmode=disable' \
  go test ./... -count=1
```

The tests apply migrations to the supplied database. Use a dedicated test database.

Browser end-to-end verification uses Playwright and a real Chromium browser. It exercises login, signup, CRUD, notes, stage changes, Kanban drag-and-drop, tasks, settings, archive, logout, workspace isolation, mobile navigation, and layout overflow.

```bash
cd tests/e2e
npm install
BASE_URL=http://127.0.0.1:8080 CHROME_PATH=/path/to/chrome node crm.e2e.js
```

Add `SCREENSHOT_DIR=../../docs/screenshots` to refresh the README screenshots. The script creates a fresh workspace for its write operations; it covers custom fields, calendar placement, command search, CSV import/export, and the daisyUI dropdowns/modals without modifying demo records.

## Project layout

```text
main.go                         CLI: serve, migrate, seed-demo, version
pkg/extension/                  Public compile-time extension API (v1)
extensions/                     Built-in extensions (stale-deals, won-kickoff)
internal/
  extensionhost/                Host services + outbox dispatcher
  auth/                         Argon2id hashing and password rules
  config/                       Environment configuration
  db/                           Connection pool + embedded SQL migrations
    migrations/                 Schema, indexes, constraints
  seed/                         Idempotent demo workspace
  store/                        Workspace-scoped PostgreSQL queries
  web/                          HTTP server, middleware, handlers, validation
    templates/                  html/template layouts, pages, fragments
    static/                     Compiled daisyUI CSS, app CSS/JS, htmx, fonts
web/styles/daisy.css            Unstyled daisyUI source (Tailwind CSS, themes disabled)
package.json                    CSS build scripts and frontend dev dependencies
tests/e2e/                      Optional Playwright browser workflow
docs/screenshots/               Screenshots captured from the running app
Dockerfile, docker-compose.yml  Single-binary container + PostgreSQL
```

Request flow: `net/http.ServeMux` → session middleware → auth/CSRF checks → handler → store method with `workspace_id` → embedded templates. There is no ORM and no code generation.

## UI development

[daisyUI](https://daisyui.com/) provides **unstyled component skeletons** (`btn`, `card`, `alert`, `badge`, `input`, `select`, `textarea`, `modal`, `dropdown`, `menu`, `join`, `kbd`, `checkbox`, `toggle`, `file-input`, `loading`). Themes are disabled in `web/styles/daisy.css` (`themes: false`): daisyUI 5 removed the older `styled: false` switch, so this is the supported headless-style setup. daisyUI contributes structure and state selectors; every color, border, radius, shadow, and visual state is defined by Manja's own tokens and skin in `internal/web/static/app.css`. Templates carry no daisyUI theme color utilities.

The migration replaced theme-dependent utility classes (`bg-base-100`, `border-base-300`, `text-error`) with Manja classes, and removed `data-theme` attributes. Existing tests, browser workflows, and screenshots were re-run after the change.

```bash
npm install
npm run css:build     # compiles web/styles/daisy.css -> internal/web/static/daisy.css
npm run css:watch     # rebuild on change while developing
```

The compiled `daisy.css` is committed, so production and Docker builds only need Go. Run `npm run css:build` after adding new daisyUI or Tailwind utility classes to templates.

## Security model

- Passwords use Argon2id with a random 16-byte salt per password.
- Session tokens are 256-bit random values; only their SHA-256 hash is stored in PostgreSQL. Expired sessions are deleted by a periodic cleanup task.
- Cookies are `HttpOnly`, `SameSite=Lax`, and `Secure` when `COOKIE_SECURE=true`.
- Every state-changing request requires a CSRF token via form field or `X-CSRF-Token` header (used by the board drag endpoint). Anonymous forms use a double-submit cookie.
- Every domain query and mutation includes `workspace_id`; cross-workspace reads and writes return 404. Integration and browser tests verify this.
- Templates are auto-escaped by `html/template`. SQL uses bound parameters; the few dynamically selected columns come from fixed whitelists.
- Responses include CSP, `X-Content-Type-Options`, `X-Frame-Options`, `Referrer-Policy`, and `Cache-Control: no-store` for HTML.
- Request bodies are capped at 2 MB; sign-in and signup errors stay generic where appropriate.

## Current boundaries

This is a complete core CRM for a small team, not full Twenty parity. Deliberately out of scope for this version:

- Email delivery for team invitations (the invite link is shown once at creation), password reset, email verification, 2FA, and login rate limiting.
- Email/calendar sync, GraphQL, inline grouping/filter builder on core list pages, AI agents/tool use, billing, and marketplace hosting. Custom objects, saved views, workflows, webhooks, scoped API tokens, and the AI assistant ship as built-in extensions; see [docs/EXTENSIONS.md](docs/EXTENSIONS.md) and the [gap analysis](docs/TWENTY-GAP-ANALYSIS.md).
- CSV imports are additive only (existing records are not updated), do not include custom fields, and are limited to 1 MB / 2,000 rows per file. Custom fields can be added and deleted in Settings, but not renamed, reordered, or required.
- Editing/reordering/deleting pipeline stages (new stages can be added), and restoring archived records.
- Child-record cascade behavior on archive: archiving a company hides the company, while its people and opportunities stay in active lists; archiving a person leaves their opportunities active.
- Workspace totals are displayed as USD and summed without FX conversion. Individual records support a currency code, so use one reporting currency for meaningful totals.
- File attachments and audit-log export. Backups are the operator's responsibility.

These boundaries are code-level, not hidden configuration: what is described above is implemented and covered by tests.

## License

Apache License 2.0. See [LICENSE](LICENSE).

Manja CRM is an independent project. It is not affiliated with, endorsed by, or derived from Twenty CRM or its source code.
