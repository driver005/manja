package webhooks

import "html/template"

var pageTemplate = template.Must(template.New("webhooks").Parse(`
{{if .Flash}}<div class="alert alert-soft alert-success" role="alert"><span>{{.Flash}}</span></div>{{end}}
{{if .Error}}<div class="alert alert-soft alert-error" role="alert"><span>{{.Error}}</span></div>{{end}}
{{if .CreatedSecret}}
<div class="alert alert-soft alert-warning" role="alert">
  <div>
    <h2 class="font-semibold">Signing secret created</h2>
    <p>Copy this secret now. It will not be shown again.</p>
    <code class="block break-all">{{.CreatedSecret}}</code>
  </div>
</div>
{{end}}
<div class="grid gap-6">
  <section class="card bg-base-100 shadow-sm">
    <div class="card-body">
      <h2 class="card-title">Add endpoint</h2>
      <p class="field-hint">Events matching the subscription pattern are POSTed with an HMAC-SHA256 signature.</p>
      <form method="post" action="/ext/webhooks/" class="space-y-4">
        <input type="hidden" name="csrf_token" value="{{.CSRF}}">
        <div class="field">
          <label for="webhook-name">Name</label>
          <input class="input w-full" id="webhook-name" name="name" type="text" value="{{.Form.Name}}" maxlength="120" placeholder="e.g. CRM sync" required>
        </div>
        <div class="field">
          <label for="webhook-url">Endpoint URL</label>
          <input class="input w-full" id="webhook-url" name="url" type="url" value="{{.Form.URL}}" placeholder="https://example.com/webhooks/manja" required>
        </div>
        <div class="field">
          <label for="webhook-events">Events</label>
          <input class="input w-full" id="webhook-events" name="event_pattern" type="text" value="{{.Form.EventPattern}}" placeholder="* or opportunity.stage_changed,person.created" required>
          <p class="field-hint">Use * for all events, or comma-separated exact event names.</p>
        </div>
        <label class="label cursor-pointer justify-start gap-3">
          <input class="checkbox" type="checkbox" name="allow_local" value="1"{{if .Form.AllowLocal}} checked{{end}}>
          <span>Allow local development targets</span>
        </label>
        <div class="form-actions">
          <button class="btn btn-primary" type="submit">Create endpoint</button>
        </div>
      </form>
    </div>
  </section>

  <section class="card bg-base-100 shadow-sm">
    <div class="card-body">
      <div class="flex items-center justify-between gap-3">
        <h2 class="card-title">Endpoints</h2>
        <span class="badge badge-soft badge-neutral">{{len .Endpoints}} configured</span>
      </div>
      {{if .Endpoints}}
      <div class="overflow-x-auto">
        <table class="table">
          <thead>
            <tr>
              <th>Endpoint</th>
              <th>Events</th>
              <th>Status</th>
              <th>Created</th>
              <th>Actions</th>
            </tr>
          </thead>
          <tbody>
            {{range .Endpoints}}
            <tr>
              <td>
                <div class="font-semibold">{{.Name}}</div>
                <code class="block break-all text-sm">{{.URL}}</code>
              </td>
              <td><code>{{.EventPattern}}</code></td>
              <td>
                {{if .Enabled}}<span class="badge badge-soft badge-success">Enabled</span>{{else}}<span class="badge badge-soft badge-neutral">Disabled</span>{{end}}
              </td>
              <td>{{.CreatedAt}}</td>
              <td>
                <div class="flex flex-wrap gap-2">
                  <form method="post" action="/ext/webhooks/{{.ID}}/toggle">
                    <input type="hidden" name="csrf_token" value="{{$.CSRF}}">
                    {{if .Enabled}}<button class="btn btn-sm btn-ghost" type="submit">Disable</button>{{else}}<button class="btn btn-sm btn-ghost" type="submit">Enable</button>{{end}}
                  </form>
                  <form method="post" action="/ext/webhooks/{{.ID}}/delete">
                    <input type="hidden" name="csrf_token" value="{{$.CSRF}}">
                    <button class="btn btn-sm btn-error" type="submit">Delete</button>
                  </form>
                </div>
              </td>
            </tr>
            {{end}}
          </tbody>
        </table>
      </div>
      {{else}}
      <div class="alert alert-soft alert-info" role="alert"><span>No webhook endpoints yet.</span></div>
      {{end}}
    </div>
  </section>
</div>
`))
