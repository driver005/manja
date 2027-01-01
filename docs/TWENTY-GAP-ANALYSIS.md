# Twenty feature comparison

This document tracks what Twenty CRM offers, what Manja CRM currently implements, and what comes next. Twenty is a much larger product; Manja focuses on a small, dependable core that is easy to self-host and extend in Go.

Status values: **Available** · **Partial** · **Not yet**

| Area | Twenty capability | Manja status | Notes |
| --- | --- | --- | --- |
| Core records | Companies, people, opportunities | Available | Full create, edit, archive, search, sort, relations, activity |
| Custom data | Custom fields on records | Available | Text, number, date, checkbox, dropdown on companies, people, opportunities; add/delete in Settings |
| Custom data | Custom objects, field-level permissions | Available | `custom-objects` extension defines objects, typed fields (text, number, date, checkbox, select), reorder/edit/delete fields, record list/search/pagination, and record detail/edit pages. Per-field `read_roles`/`write_roles` are enforced on list, create, detail, and edit forms, on host `CustomObjectService` calls, and on REST API token routes; non-writable values are preserved on update and unreadable values are omitted from responses. Schema management is restricted to owners/admins |
| Pipeline | Stages and drag-and-drop Kanban | Available | Add stages, move deals by drag or detail form, stage-change activity |
| Views | Table, board, calendar | Available | Opportunity calendar places deals by expected close date |
| Views | Saved views, filter builder, grouping, sorting presets | Available | `saved-views` extension saves per-user/shared structured filters (incl. `group_by`), sorts, edit/delete, and run pages. Core company, people, and opportunity list pages support inline structured filters, `group_by` grouping (rendered as grouped sections in list templates), and applying saved views via `?saved_view=<id>` together |
| Notes and tasks | Notes, tasks, activity timeline | Available | Per-record notes/activity, linked tasks with due dates and overdue highlight, dedicated tasks page |
| Import / export | CSV import and export | Available | CSV import with `create`, `update`, and `upsert` modes for core objects, custom-field mapping, all-or-nothing row validation, CSV export, `/imports/history` page (type filter, `limit` 1–500) and `/imports/history.csv` export |
| Search | Global search | Available | `Ctrl/Cmd+K` command palette with HTMX live results across core records |
| Automation | Workflows, triggers, actions | Available | `workflows` extension provides a no-code rule builder over emitted domain events with conditions (`only_won_stage`, `payload_equals`, `amount_gte`/`amount_lte`, `stage_name_in`), event actions (`add_note`, `create_task`, `add_note_and_task`), and cron-scheduled rules (`schedule` field, `ParseCron`/`ShouldRunSchedule`). Scheduled actions (`scheduled_reminder`, `scheduled_report`, `scheduled_cleanup`) run on a self-reenqueuing durable job (`workflows_scheduler`), bootstrap at server startup and on domain events, catch up missed minutes after downtime (bounded 24h window, idempotent per rule and minute), and record per-rule execution history. No custom-code actions |
| Extensibility | Apps, SDK, custom UI | Partial | Compile-time Go extension API v2 with isolated `ext_<id>` schemas, forward-only migrations, durable idempotent jobs, workspace settings, encrypted write-only secrets, host-rendered pages, public routes, record mutations, custom-object access, and enablement checks; see `docs/EXTENSIONS.md`. No runtime third-party app marketplace or JS sandbox |
| Communication | Email, calendar, messaging sync | Partial | Provider sync settings for IMAP, SMTP, CalDAV, Google, and Microsoft; real IMAP message fetch, SMTP send (plain/HTML), and CalDAV event fetch (PROPFIND/REPORT + ICS parsing) clients in `internal/sync` with durable `sync_provider` jobs, cursors, and sync status tracking; Slack/Teams webhook integration page. Live external mailbox/calendar verification requires server credentials |
| AI | Agents, chats, record enrichment | Partial | `aiassist` extension provides workspace record Q&A chat, configurable agents with tool allowlists and agent runs, tool execution, deterministic answers by default with optional OpenAI-compatible chat provider (encrypted API key), durable async reply jobs, and company/person enrichment hooks (web search plus Clearbit/Hunter via `CLEARBIT_API_KEY`/`HUNTER_API_KEY`, rate-limited per workspace/day). External provider and enrichment APIs need live keys |
| Collaboration | Multiple users, invitations, roles, permissions | Available | Owner/admin/member roles, hashed single-use email invitations with expiry and matching-email acceptance, team management UI, workspace switching, server-side role enforcement on settings/team/schema mutations, and real-time WebSocket collaboration. No email delivery (invite link is shown once at creation) |
| Reporting | Analytics and reporting | Available | Advanced reporting dashboard and report definitions with scheduled CSV/PDF report delivery via jobs |
| API | REST API, API keys, webhooks | Available | `api` extension: scoped personal access tokens with hashed storage and bearer-authenticated REST CRUD (list/detail/create/update/delete or archive) for companies, people, opportunities, notes, tasks, and custom object records (field permissions enforced per token user). `webhooks` extension: signed outbound delivery through durable jobs with retries and SSRF protection. GraphQL is intentionally omitted per product decision |
| Enterprise | SSO, audit/compliance, billing | Partial | SSO: workspace OIDC and SAML 2.0 provider configuration, login redirect, OIDC token exchange, SAML ACS endpoint, and JIT provisioning. Audit: workspace audit log recording and filterable `/audit` page. Billing: plan catalog, workspace subscription selection, and usage counters (`/billing`), without external payment gateway charging. Live IdP verification requires an external IdP |

## Session 2 (2027-01-01) — landed (verified)

- ✅ OIDC SSO hardening (commit `2303963f`): constant-time state compare, cleared SSO state cookie, nonce sent/validated, RS256/384/512 JWKS verification (kid match), `iss`/`aud`/`exp`/`nbf`/`sub` validation, reject `alg=none`/unsupported; SAML redirect built with URL parsing. Proof: `go test ./internal/web -run TestSSOOIDCCallbackRejectsForgedAndAcceptsSigned -count=1`.
- ✅ SAML hardening baseline (commit `9b73fd4f`): ACS requires valid state-bound provider (no request-provider fallback), rejects missing email, rejects unsigned response when IdP cert configured, checks configured issuer/audience presence. Proof: `go test ./internal/web -run TestSSOSAMLACSRequiresStateAndSignedWhenCertConfigured -count=1` (local fake SAMLResponse).
- ✅ Workflows "more" (commit `be5e08c0`): webhook/transform actions, richer conditions (`payload_not_equals`, `payload_contains`, `any_of`), execution input/output payload+attempt logging (migration `004_advanced_actions_and_run_logs`), replay route `POST /executions/{id}/replay`. Proof: `go test ./extensions/workflows -count=1` (includes integration) with `TEST_DATABASE_URL=postgres://manja:manja@localhost:55432/manja_test?sslmode=disable`.
- ✅ SMTP invite delivery + password reset flow (commit `dd6d9c5a`): invite email sent when mailer configured (fallback copy-link), forgot/reset password pages/routes/store/migration `0017_password_resets.sql`, SMTP config wiring (`SMTP_*`, `APP_BASE_URL`).
- ✅ Stripe checkout/webhook (fake-server verified) (commits `1da4f4cb`, `3068863f`): `/billing/checkout` creates Stripe checkout session (fake Stripe API in test), `/billing/webhook/stripe` verifies HMAC signature and activates/cancels subscription by metadata; config/env wiring. Proof: `go test ./internal/web -run 'TestBillingStripeCheckoutAndWebhook|TestBillingPageAndSubscribe' -count=1`.
- ✅ Global search includes custom-object records (commit `7c61d666`): best-effort `ext_custom_objects` search merged into command palette results (schema absent => ignored). Proof: `go build ./...`.

**Verification (this session):** `go test ./... -count=1` => all packages `ok` (after truncating `users,workspaces,memberships` in `manja_test` per instruction). Podman image build / E2E not rerun this session.

**Still open / blocked (needs creds or more work):** real IMAP/SMTP/CalDAV two-way sync + provider hardening, full SAML XMLDSig validation, Slack/Teams real delivery UX, AI agent/product features, Stripe live creds/portal/invoices, custom-object saved views/board/nav depth, workflow code-node sandbox/UI polish, full Twenty parity gaps in doc, E2E/podman full verification.


## Recently closed gaps

- **Custom-object field-level permissions** — `read_roles`/`write_roles` persisted, validated, enforced across UI forms/detail/list, host `CustomObjectService` (with membership role fallback for token callers), and API token REST routes; non-writable values preserved on update, write-only fields supported, schema management restricted to owner/admin.
- **Custom-object record and field management UI** — wired object update/delete, field update/reorder/delete, and record detail/edit/update routes and templates.
- **List filters and grouping** — inline structured filters and rendered `group_by` grouping on companies, people, and opportunities, combinable with saved views.
- **CSV update/upsert and history** — update and upsert import modes, import history page with type filter and pagination limit, CSV history export.
- **Workflow scheduler loop** — cron parser, durable self-reenqueuing scheduler job with startup/event bootstrap, bounded catch-up backfill, per-minute execution idempotency, and scheduled reminder/report/cleanup actions.
- **Extension platform v2** — isolated schemas, forward-only migrations, durable jobs, workspace settings, encrypted write-only secrets, host-rendered pages, public routes, record writer, and custom-object service.
- **Team access** — invitations, owner/admin/member role enforcement, team management UI, workspace switching, and WebSocket collaboration.
- **SSO, audit, billing, provider sync, AI agents/tools, reporting** — initial implementations in core and built-in extensions as described in the table above.

## Next priorities

1. **Live external verification** — run IMAP/SMTP/CalDAV, OIDC/SAML SSO, Slack/Teams, OpenAI-compatible provider, and Clearbit/Hunter enrichment against real test accounts and harden edge cases found there.
2. **Deeper custom objects** — global search/nav integration for custom object records and saved views for custom objects.
3. **Payment and email delivery** — Stripe (or similar) billing checkout/webhooks and outbound email delivery for invitations and password resets (SMTP client exists).
4. **Workflow depth** — more event filters, custom-code/webhook actions, and richer condition evaluation on scheduled rules.
5. **SDK and sandboxing** — out-of-process extension SDK so third-party extensions run without recompiling the server.

## Deliberate non-goals

- GraphQL API (explicitly omitted per product request; REST API is the supported API surface).
- Full Twenty app runtime compatibility or Twenty branding/data migration.
- Marketplace hosting.

This comparison is a product guide, not a legal or compatibility claim. Manja is an independent clean-room implementation.
