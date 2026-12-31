package workflows

import (
	"bytes"
	"fmt"
	"html/template"
	"sort"
	"strings"
	"time"
)

var pageTemplate = template.Must(template.New("workflows-page").Parse(`
<div class="workflow-layout">
  <div class="workflow-main">
    <section class="card bg-base-100 shadow-sm">
      <header class="card-head">
        <div>
          <h2>Workflow rules</h2>
          <p>Automations scoped to this workspace</p>
        </div>
        <span class="badge badge-soft badge-neutral">{{len .Rules}} rules</span>
      </header>
      <div class="card-body">
        {{if .Rules}}
        <div class="overflow-x-auto">
          <table class="table">
            <thead>
              <tr>
                <th>Name</th>
                <th>Trigger</th>
                <th>Condition</th>
                <th>Action</th>
                <th>Status</th>
                <th>Created</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {{range .Rules}}
              <tr>
                <td><strong>{{.Name}}</strong></td>
                <td>{{.EventLabel}}</td>
                <td>{{.ConditionLabel}}</td>
                <td>{{.ActionSummary}}</td>
                <td>
                  <span class="badge badge-soft badge-sm {{if .Enabled}}badge-success{{else}}badge-neutral{{end}}">
                    {{if .Enabled}}Enabled{{else}}Disabled{{end}}
                  </span>
                </td>
                <td>{{.CreatedLabel}}</td>
                <td>
                  <div class="flex items-center gap-1">
                    <a class="btn btn-ghost btn-xs" href="/ext/workflows/edit/{{.ID}}">Edit</a>
                    <form method="post" action="/ext/workflows/toggle">
                      <input type="hidden" name="csrf_token" value="{{$.CSRFToken}}">
                      <input type="hidden" name="id" value="{{.ID}}">
                      <button class="btn btn-ghost btn-xs" type="submit">{{if .Enabled}}Disable{{else}}Enable{{end}}</button>
                    </form>
                    <form method="post" action="/ext/workflows/delete" data-confirm="Delete workflow “{{.Name}}”? This cannot be undone.">
                      <input type="hidden" name="csrf_token" value="{{$.CSRFToken}}">
                      <input type="hidden" name="id" value="{{.ID}}">
                      <button class="btn btn-ghost btn-xs text-error" type="submit">Delete</button>
                    </form>
                  </div>
                </td>
              </tr>
              {{end}}
            </tbody>
          </table>
        </div>
        {{else}}
        <div class="empty-state empty-state-compact">
          <h2>No workflows yet</h2>
          <p>Create a rule to add a note or a task when a CRM event happens.</p>
        </div>
        {{end}}
      </div>
    </section>

    <section class="card bg-base-100 shadow-sm">
      <header class="card-head">
        <div>
          <h2>Recent runs</h2>
          <p>Latest workflow executions for this workspace</p>
        </div>
        <span class="badge badge-soft badge-neutral">{{len .Executions}} runs</span>
      </header>
      <div class="card-body">
        {{if .Rules}}
        <form method="get" action="/ext/workflows" class="flex flex-wrap items-end gap-2">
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
          {{if .SelectedRule}}<a class="btn btn-ghost btn-sm" href="/ext/workflows">Clear</a>{{end}}
        </form>
        {{end}}
        {{if .Executions}}
        <div class="overflow-x-auto">
          <table class="table">
            <thead>
              <tr>
                <th>Rule</th>
                <th>Event</th>
                <th>Status</th>
                <th>Detail</th>
                <th>When</th>
              </tr>
            </thead>
            <tbody>
              {{range .Executions}}
              <tr>
                <td>{{.RuleName}}</td>
                <td>{{.EventLabel}}</td>
                <td><span class="badge badge-soft badge-sm {{.StatusClass}}">{{.Status}}</span></td>
                <td>{{.Error}}</td>
                <td>{{.When}}</td>
              </tr>
              {{end}}
            </tbody>
          </table>
        </div>
        {{else}}
        <div class="empty-state empty-state-compact">
          <p>No workflow runs recorded yet.</p>
        </div>
        {{end}}
      </div>
    </section>
  </div>

  <aside class="workflow-side">
    <section class="card bg-base-100 shadow-sm" id="new-workflow">
      <header class="card-head">
        <div>
          <h2>Create workflow</h2>
          <p>Pick an event, optional conditions, and an action</p>
        </div>
        <span class="badge badge-soft badge-primary">New</span>
      </header>
      <div class="card-body">
        <form class="stack-form" method="post" action="/ext/workflows/create" novalidate>
          <input type="hidden" name="csrf_token" value="{{.CSRFToken}}">
          <div class="field">
            <label for="workflow-name">Name <span class="required">*</span></label>
            <input class="input w-full" id="workflow-name" name="name" type="text" maxlength="200" placeholder="e.g. Follow up when a deal is won" required>
          </div>
          <div class="field">
            <label for="workflow-event">Trigger event</label>
            <select class="select w-full" id="workflow-event" name="event_name">
              {{range .Events}}<option value="{{.Value}}">{{.Label}}</option>{{end}}
            </select>
          </div>

          <fieldset class="field">
            <legend>Conditions (optional)</legend>
            <label class="label cursor-pointer justify-start gap-2" for="workflow-only-won">
              <input class="checkbox checkbox-sm" id="workflow-only-won" name="only_won_stage" type="checkbox" value="1">
              <span>Only when opportunity is won</span>
            </label>
            <div class="grid grid-cols-2 gap-2">
              <label class="form-control">
                <span class="label-text">Amount at least</span>
                <input class="input input-sm w-full" name="amount_gte" type="number" min="0" step="any" placeholder="e.g. 1000">
              </label>
              <label class="form-control">
                <span class="label-text">Amount at most</span>
                <input class="input input-sm w-full" name="amount_lte" type="number" min="0" step="any" placeholder="e.g. 50000">
              </label>
            </div>
            <label class="form-control">
              <span class="label-text">Target stage name is one of</span>
              <input class="input input-sm w-full" name="stage_name_in" type="text" placeholder="Won, Closed Won">
              <span class="field-hint">Comma-separated stage names matched against the event's target stage.</span>
            </label>
            <div class="grid grid-cols-2 gap-2">
              <label class="form-control">
                <span class="label-text">Payload field equals</span>
                <input class="input input-sm w-full" name="payload_field" type="text" placeholder="e.g. is_won or source">
              </label>
              <label class="form-control">
                <span class="label-text">Expected value</span>
                <input class="input input-sm w-full" name="payload_value" type="text" placeholder="e.g. true or referral">
              </label>
            </div>
          </fieldset>

          <div class="field">
            <label for="workflow-action">Action</label>
            <select class="select w-full" id="workflow-action" name="action_type">
              <option value="add_note">Add a note</option>
              <option value="create_task">Create a task</option>
              <option value="add_note_and_task">Add a note and create a task</option>
            </select>
          </div>
          <div class="field">
            <label for="workflow-body">Note body (for Add a note / Add note and task)</label>
            <textarea class="textarea w-full" id="workflow-body" name="body" rows="3" maxlength="10000" placeholder="Follow up with the customer about onboarding."></textarea>
            <span class="field-hint">Placeholders: {{"{{record_title}}"}}, {{"{{event_name}}"}}, {{"{{stage_name}}"}}.</span>
          </div>
          <div class="field">
            <label for="workflow-title">Task title (for Create a task / Add note and task)</label>
            <input class="input w-full" id="workflow-title" name="title" type="text" maxlength="200" placeholder="Schedule the kickoff call">
          </div>
          <div class="field">
            <label for="workflow-description">Task description</label>
            <textarea class="textarea w-full" id="workflow-description" name="description" rows="2" maxlength="5000" placeholder="Optional details for the task."></textarea>
          </div>
          <div class="field">
            <label for="workflow-due-days">Task due in (days)</label>
            <input class="input w-full" id="workflow-due-days" name="due_days" type="number" min="0" max="3650" value="3">
            <span class="field-hint">Used by Create a task and Add note and task. 0 means due today.</span>
          </div>
          <button class="btn btn-primary btn-block" type="submit">Create workflow</button>
        </form>
      </div>
    </section>
    <div class="side-note">
      <span class="side-note-icon">✦</span>
      <p><strong>Workflows run when events arrive.</strong> Add a note or create a task linked to the company, person, or opportunity involved.</p>
    </div>
  </aside>
</div>
`))

var editTemplate = template.Must(template.New("workflows-edit").Parse(`
<nav class="breadcrumb" aria-label="Breadcrumb">
  <a class="btn btn-ghost btn-sm" href="/ext/workflows">Back to workflows</a>
</nav>
<section class="card bg-base-100 shadow-sm" id="edit-workflow">
  <header class="card-head">
    <div>
      <h2>Edit workflow</h2>
      <p>Update trigger, conditions, action, or enabled state</p>
    </div>
  </header>
  <div class="card-body">
    <form class="stack-form" method="post" action="/ext/workflows/update" novalidate>
      <input type="hidden" name="csrf_token" value="{{.CSRFToken}}">
      <input type="hidden" name="id" value="{{.ID}}">
      <input type="hidden" name="enabled_present" value="1">
      <div class="field">
        <label for="workflow-name">Name <span class="required">*</span></label>
        <input class="input w-full" id="workflow-name" name="name" type="text" maxlength="200" value="{{.Name}}" required>
      </div>
      <div class="field">
        <label for="workflow-event">Trigger event</label>
        <select class="select w-full" id="workflow-event" name="event_name">
          {{range .Events}}<option value="{{.Value}}"{{if eq .Value $.EventName}} selected{{end}}>{{.Label}}</option>{{end}}
        </select>
      </div>
      <fieldset class="field">
        <legend>Conditions (optional)</legend>
        <label class="label cursor-pointer justify-start gap-2" for="workflow-only-won">
          <input class="checkbox checkbox-sm" id="workflow-only-won" name="only_won_stage" type="checkbox" value="1"{{if .OnlyWonStage}} checked{{end}}>
          <span>Only when opportunity is won</span>
        </label>
        <div class="grid grid-cols-2 gap-2">
          <label class="form-control">
            <span class="label-text">Amount at least</span>
            <input class="input input-sm w-full" name="amount_gte" type="number" min="0" step="any" value="{{.AmountGTE}}">
          </label>
          <label class="form-control">
            <span class="label-text">Amount at most</span>
            <input class="input input-sm w-full" name="amount_lte" type="number" min="0" step="any" value="{{.AmountLTE}}">
          </label>
        </div>
        <label class="form-control">
          <span class="label-text">Target stage name is one of</span>
          <input class="input input-sm w-full" name="stage_name_in" type="text" value="{{.StageNameIn}}" placeholder="Won, Closed Won">
        </label>
        {{range .PayloadRows}}
        <div class="grid grid-cols-2 gap-2">
          <label class="form-control">
            <span class="label-text">Payload field equals</span>
            <input class="input input-sm w-full" name="payload_field" type="text" value="{{.Key}}">
          </label>
          <label class="form-control">
            <span class="label-text">Expected value</span>
            <input class="input input-sm w-full" name="payload_value" type="text" value="{{.Value}}">
          </label>
        </div>
        {{end}}
      </fieldset>
      <div class="field">
        <label for="workflow-action">Action</label>
        <select class="select w-full" id="workflow-action" name="action_type">
          <option value="add_note"{{if eq .ActionType "add_note"}} selected{{end}}>Add a note</option>
          <option value="create_task"{{if eq .ActionType "create_task"}} selected{{end}}>Create a task</option>
          <option value="add_note_and_task"{{if eq .ActionType "add_note_and_task"}} selected{{end}}>Add a note and create a task</option>
        </select>
      </div>
      <div class="field">
        <label for="workflow-body">Note body</label>
        <textarea class="textarea w-full" id="workflow-body" name="body" rows="3" maxlength="10000">{{.Body}}</textarea>
        <span class="field-hint">Placeholders: {{"{{record_title}}"}}, {{"{{event_name}}"}}, {{"{{stage_name}}"}}.</span>
      </div>
      <div class="field">
        <label for="workflow-title">Task title</label>
        <input class="input w-full" id="workflow-title" name="title" type="text" maxlength="200" value="{{.Title}}">
      </div>
      <div class="field">
        <label for="workflow-description">Task description</label>
        <textarea class="textarea w-full" id="workflow-description" name="description" rows="2" maxlength="5000">{{.Description}}</textarea>
      </div>
      <div class="field">
        <label for="workflow-due-days">Task due in (days)</label>
        <input class="input w-full" id="workflow-due-days" name="due_days" type="number" min="0" max="3650" value="{{.DueDays}}">
      </div>
      <div class="field">
        <label class="label cursor-pointer justify-start gap-2" for="workflow-enabled">
          <input class="checkbox checkbox-sm" id="workflow-enabled" name="enabled" type="checkbox" value="1"{{if .Enabled}} checked{{end}}>
          <span>Workflow enabled</span>
        </label>
      </div>
      <button class="btn btn-primary" type="submit">Save changes</button>
    </form>
  </div>
</section>
`))

type ruleView struct {
	ID             string
	Name           string
	EventLabel     string
	ConditionLabel string
	ActionSummary  string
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
}

type pageView struct {
	CSRFToken    string
	Rules        []ruleView
	Events       []EventOption
	Executions   []executionView
	SelectedRule string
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
	Enabled      bool
}

func renderPage(csrfToken string, rules []Rule, executions []Execution, selectedRule string) (template.HTML, error) {
	view := pageView{
		CSRFToken:    csrfToken,
		Rules:        make([]ruleView, 0, len(rules)),
		Events:       eventOptions,
		Executions:   make([]executionView, 0, len(executions)),
		SelectedRule: selectedRule,
	}
	for _, rule := range rules {
		view.Rules = append(view.Rules, ruleView{
			ID:             rule.ID,
			Name:           rule.Name,
			EventLabel:     labelForEvent(rule.EventName),
			ConditionLabel: DescribeCondition(rule.Condition),
			ActionSummary:  DescribeAction(rule),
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
		Enabled:      rule.Enabled,
	}
	var buf bytes.Buffer
	if err := editTemplate.Execute(&buf, view); err != nil {
		return "", fmt.Errorf("render workflow edit page: %w", err)
	}
	return template.HTML(buf.String()), nil
}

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
