# Twenty feature comparison

This document tracks what Twenty CRM offers, what Manja CRM currently implements, and what comes next. Twenty is a much larger product; Manja focuses on a small, dependable core that is easy to self-host and extend in Go.

Status values: **Available** · **Partial** · **Not yet**

| Area | Twenty capability | Manja status | Notes |
| --- | --- | --- | --- |
| Core records | Companies, people, opportunities | Available | Full create, edit, archive, search, sort, relations, activity |
| Custom data | Custom fields on records | Available | Text, number, date, checkbox, dropdown on companies, people, opportunities; add/delete in Settings |
| Custom data | Custom objects, field-level permissions | Partial | `custom-objects` extension defines objects, typed fields, and records; field-level read/write roles can be set per field (schema, create form, repository persistence); role-based filtering of record detail/edit views and API enforcement are not yet wired |
| Pipeline | Stages and drag-and-drop Kanban | Available | Add stages, move deals by drag or detail form, stage-change activity |
| Views | Table, board, calendar | Available | Opportunity calendar places deals by expected close date |
| Views | Saved views, filter builder, grouping, sorting presets | Partial | `saved-views` extension saves per-user/shared structured filters (incl. `group_by`), sorts, edit/delete, and run pages; active views can be applied directly on the company, people, and opportunity list pages via `?saved_view=<id>`, and `group_by` is accepted on those list pages. Grouping is not yet rendered in list templates |
| Notes and tasks | Notes, tasks, activity timeline | Available | Per-record notes/activity, linked tasks with due dates and overdue highlight |
| Import / export | CSV import and export | Partial | Additive CSV import/export for core built-ins; no update mode, custom fields, or history |
| Search | Global search | Available | `Ctrl/Cmd+K` command palette with HTMX live results across core records |
| Automation | Workflows, triggers, actions | Partial | `workflows` extension provides a no-code rule builder over emitted domain events with conditions (`only_won_stage`, `payload_equals`, `amount_gte`/`amount_lte`, `stage_name_in`), actions (`add_note`, `create_task`, `add_note_and_task`), placeholders, edit/toggle/delete, and per-rule execution history. No scheduled or custom-code actions. Cron parser (`ParseCron`, `ShouldRunSchedule`) and `schedule` support on rules exist (DB column, create/update persistence, validation); scheduled action execution and the scheduler loop are not yet wired |
| Extensibility | Apps, SDK, custom UI | Partial | Compile-time Go extension API v2 with isolated `ext_<id>` schemas, forward-only migrations, durable idempotent jobs, workspace settings, encrypted write-only secrets, host-rendered pages, public routes, record mutations, custom-object access, and enablement checks; see `docs/EXTENSIONS.md` |
| Communication | Email, calendar, messaging sync | Not yet | No mailbox or calendar provider integrations |
| AI | Agents, chats, record enrichment | Partial | `aiassist` extension provides workspace record Q&A chat, deterministic answers by default, optional OpenAI-compatible chat provider configured per workspace with encrypted API key, and durable async reply jobs with idempotent replies. No agents, tool use, or enrichment |
| Collaboration | Multiple users, invitations, roles, permissions | Available | Owner/admin/member roles, hashed single-use email invitations with expiry and matching-email acceptance, team management UI, workspace switching, and server-side role enforcement on settings/team mutations. No email delivery (invite link is shown once at creation) |
| API | REST/GraphQL API, API keys, webhooks | Partial | `api` extension: scoped personal access tokens with hashed storage, bearer-authenticated REST list/detail/update/archive for companies, people, opportunities, notes/tasks, and custom object record CRUD. `webhooks` extension: signed outbound delivery through durable jobs with retries and SSRF protection. No GraphQL, and no update/delete for notes/tasks |
| Enterprise | SSO, audit/compliance, billing | Not yet | Out of current scope |

## Recently closed gaps

- **Extension platform v2** — isolated schemas, forward-only migrations, durable jobs, workspace settings, encrypted write-only secrets, host-rendered pages, public routes, record writer, and custom-object service.
- **Built-in extensions** — saved views with structured filters, workflow rule builder with conditions/actions/history, custom objects, signed webhooks, scoped API tokens with REST CRUD, and AI assistant with optional provider and async jobs.
- **Team access** — invitations, owner/admin/member role enforcement, team management UI, and workspace switching.
- **Saved-view integration** — visible saved views appear on core company, people, and opportunity list pages and apply their search, sort, and structured filters.
- **Custom fields** on standard records with typed inputs and per-workspace definitions.
- **Calendar view** alongside board and table views.
- **CSV import/export** with sample files, lookup resolution, and all-or-nothing validation.
- **Global command search** backed by HTMX fragments.

## Next priorities

1. **Communication sync** — connect a mailbox and calendar, log interactions on records.
2. **Deeper custom objects** — field-level permissions, search/nav integration, and custom object views.
3. **List-page filter builder** — inline structured filtering and grouping on core list pages, not only via saved views.
4. **Webhook and workflow depth** — more event filters, actions, and webhook delivery visibility.
5. **API depth** — note/task update/delete, pagination, and GraphQL if needed.
6. **AI depth** — multi-turn context, tool use, and enrichment with provider configuration.

## Deliberate non-goals for now

- Full Twenty app runtime compatibility.
- Twenty branding, data import from a Twenty instance, or enterprise modules.
- Billing, AI agents, and marketplace hosting.

This comparison is a product guide, not a legal or compatibility claim. Manja is an independent clean-room implementation.
