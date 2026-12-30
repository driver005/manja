# Twenty feature comparison

This document tracks what Twenty CRM offers, what Manja CRM currently implements, and what comes next. Twenty is a much larger product; Manja focuses on a small, dependable core that is easy to self-host and extend in Go.

Status values: **Available** · **Partial** · **Not yet**

| Area | Twenty capability | Manja status | Notes |
| --- | --- | --- | --- |
| Core records | Companies, people, opportunities | Available | Full create, edit, archive, search, sort, relations, activity |
| Custom data | Custom fields on records | Available | Text, number, date, checkbox, dropdown on companies, people, opportunities; add/delete in Settings |
| Custom data | Custom objects, field-level permissions | Not yet | Standard objects only |
| Pipeline | Stages and drag-and-drop Kanban | Available | Add stages, move deals by drag or detail form, stage-change activity |
| Views | Table, board, calendar | Available | Opportunity calendar places deals by expected close date |
| Views | Saved views, filter builder, grouping, sorting presets | Not yet | List search and fixed sorts only |
| Notes and tasks | Notes, tasks, activity timeline | Available | Per-record notes/activity, linked tasks with due dates and overdue highlight |
| Import / export | CSV import and export | Partial | Additive CSV import/export for core built-ins; no update mode, custom fields, or history |
| Search | Global search | Available | `Ctrl/Cmd+K` command palette with HTMX live results across core records |
| Automation | Workflows, triggers, actions | Not yet | Extension event hooks are the planned foundation |
| Extensibility | Apps, SDK, custom UI | Not yet | Compile-time Go extension system planned next |
| Communication | Email, calendar, messaging sync | Not yet | No mailbox or calendar provider integrations |
| AI | Agents, chats, record enrichment | Not yet | No AI features |
| Collaboration | Multiple users, invitations, roles, permissions | Partial | Data model supports memberships/roles, but UI and invitations are single-owner only |
| API | REST/GraphQL API, API keys, webhooks | Not yet | Server-rendered app only |
| Enterprise | SSO, audit/compliance, billing | Not yet | Out of current scope |

## Recently closed gaps

- **Custom fields** on standard records with typed inputs and per-workspace definitions.
- **Calendar view** alongside board and table views.
- **CSV import/export** with sample files, lookup resolution, and all-or-nothing validation.
- **Global command search** backed by HTMX fragments, plus a daisyUI component foundation for future UI work.

## Next priorities

1. **Extension system** — typed compile-time Go extensions with host services, dashboard widgets, routes, settings toggles, and a durable event outbox.
2. **Saved views and filter builder** — persist filter/sort/group presets per user and workspace across list views.
3. **Team access** — member invitations, role enforcement (owner/admin/member), and workspace switching.
4. **External API** — personal API tokens with scoped REST endpoints and signed outbound webhooks.
5. **Workflow automation** — let extensions or rules react to events with conditions and actions.
6. **Email and calendar sync** — connect a mailbox and calendar, log interactions on records.

## Deliberate non-goals for now

- Full Twenty app runtime compatibility.
- Twenty branding, data import from a Twenty instance, or enterprise modules.
- Billing, AI agents, and marketplace hosting.

This comparison is a product guide, not a legal or compatibility claim. Manja is an independent clean-room implementation.
