package workflows

import (
	"bytes"
	"fmt"
	"html/template"
	"sort"
	"strings"
	"time"
)

var iconPaths = map[string]string{
	"git-branch":     `<path d="M6 3v12"/><path d="M18 9a3 3 0 0 1 0 6"/><path d="M6 21a3 3 0 0 1 0-6"/><path d="M15 3a3 3 0 0 1 0 6"/>`,
	"clock":          `<circle cx="12" cy="12" r="10"/><polyline points="12 6 12 12 16 14"/>`,
	"sparkle":        `<path d="m12 3-1.912 5.813a2 2 0 0 1-1.275 1.275L3 12l5.813 1.912a2 2 0 0 1 1.275 1.275L12 21l1.912-5.813a2 2 0 0 1 1.275-1.275L21 12l-5.813-1.912a2 2 0 0 1-1.275-1.275L12 3Z"/>`,
	"chevron-right":  `<path d="m9 18 6-6-6-6"/>`,
	"plus":           `<path d="M5 12h14"/><path d="M12 5v14"/>`,
	"pencil":         `<path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"/><path d="m15 5 4 4"/>`,
	"trash":          `<path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/><path d="M10 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/><line x1="10" x2="10" y1="11" y2="17"/><line x1="14" x2="14" y1="11" y2="17"/>`,
	"toggle-right":   `<path d="M16 20h-4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2"/><circle cx="16" cy="14" r="2"/>`,
	"toggle-left":    `<path d="M8 20h4a2 2 0 0 0 2-2V6a2 2 0 0 0-2-2H8a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2"/><circle cx="8" cy="14" r="2"/>`,
	"eye":            `<path d="M2 12s3-7 10-7 10 7 10 7-3 7-10 7"/><circle cx="12" cy="12" r="3"/>`,
	"eye-off":        `<path d="M9.88 9.88a3 3 0 1 0 4.24 4.24"/><path d="M10.73 5.08A10.43 10.43 0 0 1 12 5"/><path d="M6.61 6.61A10.43 10.43 0 0 0 12 19"/><line x1="1" x2="23" y1="1" y2="23"/>`,
	"alert-triangle": `<path d="M10.29 3.86 1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L21.71 3.86a2 2 0 0 0-3.42 0"/><line x1="12" x2="12.01" y1="9" y2="15"/><line x1="12" x2="12.01" y1="16" y2="16"/>`,
	"info":           `<circle cx="12" cy="12" r="10"/><line x1="12" x2="12" y1="8" y2="12"/><line x1="12" x2="12.01" y1="16" y2="16"/>`,
	"check-circle":   `<path d="M22 11.08V12a10 10 0 1 1-5.93-9.14"/><polyline points="22 4 12 14.01 9 11.01"/>`,
	"x-circle":       `<circle cx="12" cy="12" r="10"/><line x1="15" x2="9" y1="9" y2="15"/><line x1="9" x2="15" y1="9" y2="15"/>`,
}

func icon(name string) template.HTML {
	body, ok := iconPaths[name]
	if !ok {
		body = iconPaths["sparkle"]
	}
	return template.HTML(`<svg class="icon" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">` + body + `</svg>`)
}

type ruleView struct {
	ID             string
	Name           string
	EventLabel     string
	ConditionLabel string
	ActionSummary  string
	Schedule       string
	Enabled        bool
	CreatedLabel   string
}

type executionView struct {
	RuleName    string
	EventLabel  string
	Status      string
	StatusClass string
	Error       string
	When        string
	Attempt     int
	DurationMs  int
	CreatedAt   time.Time
}

type pageView struct {
	CSRFToken    string
	Rules        []ruleView
	Events       []EventOption
	Executions   []executionView
	SelectedRule string
	Error        string
	Name         string
	EventName    string
	ActionType   string
	OnlyWonStage bool
	AmountGTE    string
	AmountLTE    string
	StageNameIn  string
	PayloadRows  []payloadPair
	Body         string
	Title        string
	Description  string
	DueDays      int
	Schedule     string
	IdleDays     int
	Enabled      bool
}

type payloadPair struct {
	Key   string
	Value string
}

type editView struct {
	CSRFToken    string
	ID           string
	Name         string
	EventName    string
	Events       []EventOption
	Rules        []ruleView
	ActionType   string
	OnlyWonStage bool
	AmountGTE    string
	AmountLTE    string
	StageNameIn  string
	PayloadRows  []payloadPair
	Body         string
	Title        string
	Description  string
	DueDays      int
	Schedule     string
	IdleDays     int
	Enabled      bool
	Error        string
	Executions   []executionView
}

func formatTimeAgo(t time.Time) string {
	d := time.Since(t)
	switch {
	case d < time.Minute:
		return "just now"
	case d < time.Hour:
		return fmt.Sprintf("%dm ago", int(d.Minutes()))
	case d < 24*time.Hour:
		return fmt.Sprintf("%dh ago", int(d.Hours()))
	default:
		return fmt.Sprintf("%dd ago", int(d.Hours()/24))
	}
}

var pageTemplate = template.Must(template.New("workflows-page").Funcs(template.FuncMap{
	"formatTimeAgo":        formatTimeAgo,
	"icon":                 icon,
	"executionStatusClass": executionStatusClass,
	"formatTime":           formatTime,
}).Parse(`
<div class="grid gap-6 lg:grid-cols-4">
  <div class="lg:col-span-3 space-y-6">
    <section class="card bg-base-100 shadow-sm">
      <div class="card-body">
        <div class="flex items-center justify-between mb-4">
          <div>
            <h2 class="card-title">Workflow rules</h2>
            <p class="text-sm text-base-content/50">Automations scoped to this workspace</p>
          </div>
          <span class="badge badge-neutral">{{len .Rules}} rules</span>
        </div>
        {{if .Rules}}
        <div class="overflow-x-auto">
          <table class="table table-zebra w-full">
            <thead>
              <tr>
                <th>Name</th>
                <th>Trigger</th>
                <th>Condition</th>
                <th>Action</th>
                <th>Schedule</th>
                <th>Status</th>
                <th>Created</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {{range .Rules}}
              <tr class="hover:bg-base-50">
                <td><strong>{{.Name}}</strong></td>
                <td>{{.EventLabel}}</td>
                <td>{{.ConditionLabel}}</td>
                <td>{{.ActionSummary}}</td>
                <td>{{if .Schedule}}{{.Schedule}}{{else}}—{{end}}</td>
                <td>
                  <span class="badge badge-sm {{if .Enabled}}badge-success{{else}}badge-neutral{{end}}">
                    {{if .Enabled}}Enabled{{else}}Disabled{{end}}
                  </span>
                </td>
                <td>{{.CreatedLabel}}</td>
                <td>
                  <div class="flex items-center gap-1">
                    <a class="btn btn-ghost btn-sm" href="/ext/workflows/edit/{{.ID}}">{{icon "pencil"}}</a>
                    <form method="post" action="/ext/workflows/toggle">
                      <input type="hidden" name="csrf_token" value="{{$.CSRFToken}}">
                      <input type="hidden" name="id" value="{{.ID}}">
                      <button class="btn btn-ghost btn-sm" type="submit">{{if .Enabled}}Disable{{else}}Enable{{end}}</button>
                    </form>
                    <form method="post" action="/ext/workflows/delete" data-confirm="Delete workflow?">
                      <input type="hidden" name="csrf_token" value="{{$.CSRFToken}}">
                      <input type="hidden" name="id" value="{{.ID}}">
                      <button class="btn btn-ghost btn-sm text-error" type="submit">Delete</button>
                    </form>
                  </div>
                </td>
              </tr>
              {{end}}
            </tbody>
          </table>
        </div>
        {{else}}
        <div class="text-center py-8">
          <span class="text-base-content/30 text-4xl mb-3 block">{{icon "git-branch"}}</span>
          <h3 class="text-lg font-medium text-base-content">No workflow rules yet</h3>
          <p class="text-base-content/50 mt-1">Create a rule to automate notes and tasks from CRM events.</p>
          <a class="btn btn-primary mt-4" href="/ext/workflows/create">{{icon "plus"}} Create rule</a>
        </div>
        {{end}}
      </div>
    </section>

    {{if .Rules}}
    <section class="card bg-base-100 shadow-sm">
      <div class="card-body">
        <h2 class="card-title">{{icon "clock"}} Recent executions</h2>
        <form method="get" action="/ext/workflows" class="flex flex-wrap items-end gap-2 mb-4">
          <label class="form-control">
            <span class="label-text">Filter by rule</span>
            <select class="select select-sm" name="rule">
              <option value="">All rules</option>
              {{range .Rules}}
              <option value="{{.ID}}"{{if eq .ID $.SelectedRule}} selected{{end}}>{{.Name}}</option>
              {{end}}
            </select>
          </label>
          <button class="btn btn-sm" type="submit">Filter</button>
        </form>
        {{if .Executions}}
        <div class="overflow-x-auto">
          <table class="table table-zebra w-full">
            <thead>
              <tr>
                <th>Rule</th>
                <th>Event</th>
                <th>Status</th>
                <th>Attempt</th>
                <th>Duration</th>
                <th>Error</th>
                <th>Time</th>
              </tr>
            </thead>
            <tbody>
              {{range .Executions}}
              <tr>
                <td>{{.RuleName}}</td>
                <td>{{.EventLabel}}</td>
                <td><span class="badge {{executionStatusClass .Status}}">{{.Status}}</span></td>
                <td>{{.Attempt}}</td>
                <td>{{if .DurationMs}}{{.DurationMs}}ms{{else}}-{{end}}</td>
                <td>{{if .Error}}{{.Error}}{{else}}-{{end}}</td>
                <td>{{formatTime .CreatedAt}}</td>
              </tr>
              {{end}}
            </tbody>
          </table>
        </div>
        {{else}}
        <p class="text-base-content/50">No executions yet.</p>
        {{end}}
      </div>
    </section>
    {{end}}
  </div>

  <div class="space-y-6">
    <section class="card bg-base-100 shadow-sm">
      <div class="card-body">
        <form method="post" action="/ext/workflows/create" class="space-y-4">
          <input type="hidden" name="csrf_token" value="{{.CSRFToken}}">
          <div>
            <h2 class="card-title">{{icon "plus"}} Create rule</h2>
            <p class="text-sm text-base-content/50">Define a new workflow rule that reacts to CRM events.</p>
          </div>
          {{if .Error}}
          <div class="alert alert-error"><span>{{.Error}}</span></div>
          {{end}}
          <div class="field">
            <label class="label" for="workflow-name">Name <span class="text-error">*</span></label>
            <input class="input input-bordered w-full" id="workflow-name" name="name" type="text" maxlength="200" value="{{.Name}}" required>
          </div>
          <div class="field">
            <label class="label" for="workflow-event">Trigger event</label>
            <select class="select select-bordered w-full" id="workflow-event" name="event_name">
              <option value="">None (scheduled)</option>
              {{range .Events}}<option value="{{.Value}}"{{if eq .Value $.EventName}} selected{{end}}>{{.Label}}</option>{{end}}
            </select>
          </div>
          <fieldset class="field">
            <legend class="label">Conditions (optional)</legend>
            <label class="label cursor-pointer justify-start gap-2">
              <input class="checkbox checkbox-sm" id="workflow-only-won" name="only_won_stage" type="checkbox" value="1"{{if .OnlyWonStage}} checked{{end}}>
              <span>Only when opportunity is won</span>
            </label>
            <div class="grid gap-2 md:grid-cols-2 mt-2">
              <div class="field">
                <label class="label" for="workflow-amount-gte">Amount at least</label>
                <input class="input input-bordered input-sm w-full" name="amount_gte" type="number" min="0" step="any" value="{{.AmountGTE}}">
              </div>
              <div class="field">
                <label class="label" for="workflow-amount-lte">Amount at most</label>
                <input class="input input-bordered input-sm w-full" name="amount_lte" type="number" min="0" step="any" value="{{.AmountLTE}}">
              </div>
            </div>
            <div class="field mt-2">
              <label class="label" for="workflow-stage-name-in">Target stage name is one of</label>
              <input class="input input-bordered input-sm w-full" name="stage_name_in" type="text" value="{{.StageNameIn}}" placeholder="Won, Closed Won">
            </div>
            {{range .PayloadRows}}
            <div class="grid gap-2 md:grid-cols-2 mt-2">
              <div class="field">
                <label class="label" for="workflow-payload-field">Payload field equals</label>
                <input class="input input-bordered input-sm w-full" name="payload_field" type="text" value="{{.Key}}">
              </div>
              <div class="field">
                <label class="label" for="workflow-payload-value">Expected value</label>
                <input class="input input-bordered input-sm w-full" name="payload_value" type="text" value="{{.Value}}">
              </div>
            </div>
            {{end}}
          </fieldset>
          <div class="field">
            <label class="label" for="workflow-action">Action</label>
            <select class="select select-bordered w-full" id="workflow-action" name="action_type">
              <option value="add_note"{{if eq .ActionType "add_note"}} selected{{end}}>Add a note</option>
              <option value="create_task"{{if eq .ActionType "create_task"}} selected{{end}}>Create a task</option>
              <option value="add_note_and_task"{{if eq .ActionType "add_note_and_task"}} selected{{end}}>Add a note and create a task</option>
              <option value="scheduled_reminder"{{if eq .ActionType "scheduled_reminder"}} selected{{end}}>Scheduled reminder</option>
              <option value="scheduled_report"{{if eq .ActionType "scheduled_report"}} selected{{end}}>Scheduled report</option>
              <option value="scheduled_cleanup"{{if eq .ActionType "scheduled_cleanup"}} selected{{end}}>Scheduled cleanup</option>
            </select>
          </div>
          <div class="field">
            <label class="label" for="workflow-schedule">Schedule (cron)</label>
            <input class="input input-bordered w-full" id="workflow-schedule" name="schedule" type="text" value="{{.Schedule}}" placeholder="0 9 * * *">
            <span class="field-hint text-sm text-base-content/50">Leave empty for event-triggered rules.</span>
          </div>
          {{if eq .ActionType "scheduled_cleanup"}}
          <div class="field">
            <label class="label" for="workflow-idle-days">Cleanup idle after (days)</label>
            <input class="input input-bordered w-full" id="workflow-idle-days" name="idle_days" type="number" min="0" max="3650" value="{{.IdleDays}}">
          </div>
          {{end}}
          <div class="field">
            <label class="label" for="workflow-body">Note body</label>
            <textarea class="textarea textarea-bordered w-full" id="workflow-body" name="body" rows="3" maxlength="10000">{{.Body}}</textarea>
            <span class="field-hint text-sm text-base-content/50">Placeholders: {{"{{record_title}}"}}, {{"{{event_name}}"}}, {{"{{stage_name}}"}}.</span>
          </div>
          <div class="field">
            <label class="label" for="workflow-title">Task title</label>
            <input class="input input-bordered w-full" id="workflow-title" name="title" type="text" maxlength="200" value="{{.Title}}">
          </div>
          <div class="field">
            <label class="label" for="workflow-description">Task description</label>
            <textarea class="textarea textarea-bordered w-full" id="workflow-description" name="description" rows="2" maxlength="5000">{{.Description}}</textarea>
          </div>
          <div class="field">
            <label class="label" for="workflow-due-days">Task due in (days)</label>
            <input class="input input-bordered w-full" id="workflow-due-days" name="due_days" type="number" min="0" max="3650" value="{{.DueDays}}">
          </div>
          <div class="field">
            <label class="label cursor-pointer justify-start gap-2">
              <input class="checkbox checkbox-sm" id="workflow-enabled" name="enabled" type="checkbox" value="1"{{if .Enabled}} checked{{end}}>
              <span>Workflow enabled</span>
            </label>
          </div>
          <button class="btn btn-primary" type="submit">Create rule</button>
        </form>
      </div>
    </section>
  </div>
</div>
`))

var editTemplate = template.Must(template.New("workflows-edit").Funcs(template.FuncMap{
	"formatTimeAgo":        formatTimeAgo,
	"icon":                 icon,
	"executionStatusClass": executionStatusClass,
	"formatTime":           formatTime,
}).Parse(`
<div class="grid gap-6 lg:grid-cols-4">
  <div class="lg:col-span-3 space-y-6">
    <section class="card bg-base-100 shadow-sm">
      <div class="card-body">
        <div class="flex items-center justify-between mb-4">
          <div>
            <a class="btn btn-ghost btn-sm" href="/ext/workflows/">{{icon "chevron-left"}} Back</a>
            <h2 class="card-title mt-2">{{icon "pencil"}} Edit rule: {{.Name}}</h2>
          </div>
        </div>
        {{if .Error}}
        <div class="alert alert-error mb-4"><span>{{.Error}}</span></div>
        {{end}}
        <form class="space-y-4" method="post" action="/ext/workflows/update" novalidate>
          <input type="hidden" name="csrf_token" value="{{.CSRFToken}}">
          <input type="hidden" name="id" value="{{.ID}}">
          <input type="hidden" name="enabled_present" value="1">
          <div class="field">
            <label class="label" for="workflow-name">Name <span class="text-error">*</span></label>
            <input class="input input-bordered w-full" id="workflow-name" name="name" type="text" maxlength="200" value="{{.Name}}" required>
          </div>
          <div class="field">
            <label class="label" for="workflow-event">Trigger event</label>
            <select class="select select-bordered w-full" id="workflow-event" name="event_name">
              <option value="">None (scheduled)</option>
              {{range .Events}}<option value="{{.Value}}"{{if eq .Value $.EventName}} selected{{end}}>{{.Label}}</option>{{end}}
            </select>
          </div>
          <fieldset class="field">
            <legend class="label">Conditions (optional)</legend>
            <label class="label cursor-pointer justify-start gap-2">
              <input class="checkbox checkbox-sm" id="workflow-only-won" name="only_won_stage" type="checkbox" value="1"{{if .OnlyWonStage}} checked{{end}}>
              <span>Only when opportunity is won</span>
            </label>
            <div class="grid gap-2 md:grid-cols-2 mt-2">
              <div class="field">
                <label class="label" for="workflow-amount-gte">Amount at least</label>
                <input class="input input-bordered input-sm w-full" name="amount_gte" type="number" min="0" step="any" value="{{.AmountGTE}}">
              </div>
              <div class="field">
                <label class="label" for="workflow-amount-lte">Amount at most</label>
                <input class="input input-bordered input-sm w-full" name="amount_lte" type="number" min="0" step="any" value="{{.AmountLTE}}">
              </div>
            </div>
            <div class="field mt-2">
              <label class="label" for="workflow-stage-name-in">Target stage name is one of</label>
              <input class="input input-bordered input-sm w-full" name="stage_name_in" type="text" value="{{.StageNameIn}}" placeholder="Won, Closed Won">
            </div>
            {{range .PayloadRows}}
            <div class="grid gap-2 md:grid-cols-2 mt-2">
              <div class="field">
                <label class="label" for="workflow-payload-field">Payload field equals</label>
                <input class="input input-bordered input-sm w-full" name="payload_field" type="text" value="{{.Key}}">
              </div>
              <div class="field">
                <label class="label" for="workflow-payload-value">Expected value</label>
                <input class="input input-bordered input-sm w-full" name="payload_value" type="text" value="{{.Value}}">
              </div>
            </div>
            {{end}}
          </fieldset>
          <div class="field">
            <label class="label" for="workflow-action">Action</label>
            <select class="select select-bordered w-full" id="workflow-action" name="action_type">
              <option value="add_note"{{if eq .ActionType "add_note"}} selected{{end}}>Add a note</option>
              <option value="create_task"{{if eq .ActionType "create_task"}} selected{{end}}>Create a task</option>
              <option value="add_note_and_task"{{if eq .ActionType "add_note_and_task"}} selected{{end}}>Add a note and create a task</option>
              <option value="scheduled_reminder"{{if eq .ActionType "scheduled_reminder"}} selected{{end}}>Scheduled reminder</option>
              <option value="scheduled_report"{{if eq .ActionType "scheduled_report"}} selected{{end}}>Scheduled report</option>
              <option value="scheduled_cleanup"{{if eq .ActionType "scheduled_cleanup"}} selected{{end}}>Scheduled cleanup</option>
            </select>
          </div>
          <div class="field">
            <label class="label" for="workflow-schedule">Schedule (cron)</label>
            <input class="input input-bordered w-full" id="workflow-schedule" name="schedule" type="text" value="{{.Schedule}}" placeholder="0 9 * * *">
            <span class="field-hint text-sm text-base-content/50">Leave empty for event-triggered rules.</span>
          </div>
          {{if eq .ActionType "scheduled_cleanup"}}
          <div class="field">
            <label class="label" for="workflow-idle-days">Cleanup idle after (days)</label>
            <input class="input input-bordered w-full" id="workflow-idle-days" name="idle_days" type="number" min="0" max="3650" value="{{.IdleDays}}">
          </div>
          {{end}}
          <div class="field">
            <label class="label" for="workflow-body">Note body</label>
            <textarea class="textarea textarea-bordered w-full" id="workflow-body" name="body" rows="3" maxlength="10000">{{.Body}}</textarea>
            <span class="field-hint text-sm text-base-content/50">Placeholders: {{"{{record_title}}"}}, {{"{{event_name}}"}}, {{"{{stage_name}}"}}.</span>
          </div>
          <div class="field">
            <label class="label" for="workflow-title">Task title</label>
            <input class="input input-bordered w-full" id="workflow-title" name="title" type="text" maxlength="200" value="{{.Title}}">
          </div>
          <div class="field">
            <label class="label" for="workflow-description">Task description</label>
            <textarea class="textarea textarea-bordered w-full" id="workflow-description" name="description" rows="2" maxlength="5000">{{.Description}}</textarea>
          </div>
          <div class="field">
            <label class="label" for="workflow-due-days">Task due in (days)</label>
            <input class="input input-bordered w-full" id="workflow-due-days" name="due_days" type="number" min="0" max="3650" value="{{.DueDays}}">
          </div>
          <div class="field">
            <label class="label cursor-pointer justify-start gap-2">
              <input class="checkbox checkbox-sm" id="workflow-enabled" name="enabled" type="checkbox" value="1"{{if .Enabled}} checked{{end}}>
              <span>Workflow enabled</span>
            </label>
          </div>
          <button class="btn btn-primary" type="submit">Save changes</button>
        </form>
      </div>
    </section>

    <section class="card bg-base-100 shadow-sm">
      <div class="card-body">
        <h2 class="card-title">{{icon "clock"}} Recent executions</h2>
        <form method="get" action="/ext/workflows" class="flex flex-wrap items-end gap-2 mb-4">
          <label class="form-control">
            <span class="label-text">Filter by rule</span>
            <select class="select select-sm" name="rule">
              <option value="">All rules</option>
              {{range .Rules}}
              <option value="{{.ID}}"{{if eq .ID $.SelectedRule}} selected{{end}}>{{.Name}}</option>
              {{end}}
            </select>
          </label>
          <button class="btn btn-sm" type="submit">Filter</button>
        </form>
        {{if .Executions}}
        <form method="get" action="/ext/workflows" class="flex flex-wrap items-end gap-2 mb-4">
          <label class="form-control">
            <span class="label-text">Filter by rule</span>
            <select class="select select-sm" name="rule">
              <option value="">All rules</option>
              {{range .Rules}}
              <option value="{{.ID}}"{{if eq .ID $.SelectedRule}} selected{{end}}>{{.Name}}</option>
              {{end}}
            </select>
          </label>
          <button class="btn btn-sm" type="submit">Filter</button>
        </form>
        <div class="overflow-x-auto">
          <table class="table table-zebra w-full">
            <thead>
              <tr>
                <th>Event</th>
                <th>Status</th>
                <th>Attempt</th>
                <th>Duration</th>
                <th>Error</th>
                <th>Time</th>
              </tr>
            </thead>
            <tbody>
              {{range .Executions}}
              <tr>
                <td>{{.EventLabel}}</td>
                <td><span class="badge {{executionStatusClass .Status}}">{{.Status}}</span></td>
                <td>{{.Attempt}}</td>
                <td>{{if .DurationMs}}{{.DurationMs}}ms{{else}}-{{end}}</td>
                <td>{{if .Error}}{{.Error}}{{else}}-{{end}}</td>
                <td>{{formatTime .CreatedAt}}</td>
              </tr>
              {{end}}
            </tbody>
          </table>
        </div>
        {{else}}
        <p class="text-base-content/50">No executions yet.</p>
        {{end}}
      </div>
    </section>
  </div>

  <div class="space-y-6">
    <section class="card bg-base-100 shadow-sm">
      <div class="card-body">
        <h2 class="card-title">{{icon "info"}} Available events</h2>
        <ul class="list">
          {{range .Events}}
          <li><code>{{.Value}}</code> — {{.Label}}</li>
          {{end}}
        </ul>
      </div>
    </section>
  </div>
</div>
`))

func executionStatusClass(status string) string {
	switch status {
	case StatusSuccess:
		return "badge-success"
	case StatusError:
		return "badge-error"
	default:
		return "badge-neutral"
	}
}

func formatTime(value time.Time) string {
	if value.IsZero() {
		return ""
	}
	return value.UTC().Format("2006-01-02 15:04")
}

func renderPage(csrfToken string, rules []Rule, executions []Execution, selectedRule string) (template.HTML, error) {
	view := pageView{
		CSRFToken:    csrfToken,
		Rules:        make([]ruleView, 0, len(rules)),
		Events:       eventOptions,
		Executions:   make([]executionView, 0, len(executions)),
		SelectedRule: selectedRule,
		ActionType:   "add_note",
	}
	for _, rule := range rules {
		eventLabel := labelForEvent(rule.EventName)
		if rule.Schedule != "" {
			eventLabel = "Schedule"
		}
		view.Rules = append(view.Rules, ruleView{
			ID:             rule.ID,
			Name:           rule.Name,
			EventLabel:     eventLabel,
			ConditionLabel: DescribeCondition(rule.Condition),
			ActionSummary:  DescribeAction(rule),
			Schedule:       rule.Schedule,
			Enabled:        rule.Enabled,
			CreatedLabel:   formatTime(rule.CreatedAt),
		})
	}
	for _, execution := range executions {
		ruleName := execution.RuleName
		if ruleName == "" {
			ruleName = execution.RuleID
		}
		view.Executions = append(view.Executions, executionView{
			RuleName:    ruleName,
			EventLabel:  labelForEvent(execution.EventName),
			Status:      execution.Status,
			StatusClass: executionStatusClass(execution.Status),
			Error:       execution.ErrorMessage,
			When:        formatTime(execution.CreatedAt),
			Attempt:     execution.Attempt,
			DurationMs:  execution.DurationMs,
			CreatedAt:   execution.CreatedAt,
		})
	}
	var buf bytes.Buffer
	if err := pageTemplate.Execute(&buf, view); err != nil {
		return "", fmt.Errorf("render workflows page: %w", err)
	}
	return template.HTML(buf.String()), nil
}

func renderEditPage(csrfToken string, rule Rule) (template.HTML, error) {
	rows := make([]payloadPair, 0, len(rule.Condition.PayloadEquals)+1)
	keys := make([]string, 0, len(rule.Condition.PayloadEquals))
	for key := range rule.Condition.PayloadEquals {
		keys = append(keys, key)
	}
	sort.Strings(keys)
	for _, key := range keys {
		rows = append(rows, payloadPair{Key: key, Value: rule.Condition.PayloadEquals[key]})
	}
	rows = append(rows, payloadPair{})
	view := editView{
		CSRFToken:    csrfToken,
		ID:           rule.ID,
		Name:         rule.Name,
		EventName:    rule.EventName,
		Events:       eventOptions,
		ActionType:   rule.ActionType,
		OnlyWonStage: rule.Condition.OnlyWonStage,
		AmountGTE:    formatNumberPtr(rule.Condition.AmountGTE),
		AmountLTE:    formatNumberPtr(rule.Condition.AmountLTE),
		StageNameIn:  strings.Join(rule.Condition.StageNameIn, ", "),
		PayloadRows:  rows,
		Body:         rule.ActionConfig.Body,
		Title:        rule.ActionConfig.Title,
		Description:  rule.ActionConfig.Description,
		DueDays:      rule.ActionConfig.DueDays,
		Schedule:     rule.Schedule,
		IdleDays:     rule.ActionConfig.IdleDays,
		Enabled:      rule.Enabled,
	}
	var buf bytes.Buffer
	if err := editTemplate.Execute(&buf, view); err != nil {
		return "", fmt.Errorf("render workflow edit page: %w", err)
	}
	return template.HTML(buf.String()), nil
}
