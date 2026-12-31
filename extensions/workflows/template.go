package workflows

import (
	"bytes"
	"fmt"
	"html/template"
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

    {{if .Executions}}
    <section class="card bg-base-100 shadow-sm">
      <header class="card-head">
        <div>
          <h2>Recent runs</h2>
          <p>Latest workflow executions for this workspace</p>
        </div>
        <span class="badge badge-soft badge-neutral">{{len .Executions}} runs</span>
      </header>
      <div class="card-body">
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
      </div>
    </section>
    {{end}}
  </div>

  <aside class="workflow-side">
    <section class="card bg-base-100 shadow-sm" id="new-workflow">
      <header class="card-head">
        <div>
          <h2>Create workflow</h2>
          <p>Pick an event, optional condition, and action</p>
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
            <label for="workflow-event">Trigger</label>
            <select class="select w-full" id="workflow-event" name="event_name">
              {{range .Events}}<option value="{{.Value}}">{{.Label}}</option>{{end}}
            </select>
          </div>
          <div class="field">
            <label class="label cursor-pointer justify-start gap-2" for="workflow-only-won">
              <input class="checkbox checkbox-sm" id="workflow-only-won" name="only_won_stage" type="checkbox" value="1">
              <span>Only when opportunity is won (stage changed)</span>
            </label>
          </div>
          <div class="field">
            <label for="workflow-action">Action</label>
            <select class="select w-full" id="workflow-action" name="action_type">
              <option value="add_note">Add a note</option>
              <option value="create_task">Create a task</option>
            </select>
          </div>
          <div class="field">
            <label for="workflow-body">Note body (for Add a note)</label>
            <textarea class="textarea w-full" id="workflow-body" name="body" rows="3" maxlength="10000" placeholder="Follow up with the customer about onboarding."></textarea>
          </div>
          <div class="field">
            <label for="workflow-title">Task title (for Create a task)</label>
            <input class="input w-full" id="workflow-title" name="title" type="text" maxlength="200" placeholder="Schedule the kickoff call">
          </div>
          <div class="field">
            <label for="workflow-description">Task description</label>
            <textarea class="textarea w-full" id="workflow-description" name="description" rows="2" maxlength="5000" placeholder="Optional details for the task."></textarea>
          </div>
          <div class="field">
            <label for="workflow-due-days">Task due in (days)</label>
            <input class="input w-full" id="workflow-due-days" name="due_days" type="number" min="0" max="3650" value="3">
            <span class="field-hint">Used by Create a task. 0 means due today.</span>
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
	CSRFToken  string
	Rules      []ruleView
	Events     []EventOption
	Executions []executionView
}

func renderPage(csrfToken string, rules []Rule, executions []Execution) (template.HTML, error) {
	view := pageView{
		CSRFToken: csrfToken,
		Rules:     make([]ruleView, 0, len(rules)),
		Events:    eventOptions,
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
