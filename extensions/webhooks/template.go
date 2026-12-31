package webhooks

import "html/template"

var pageTemplate = template.Must(template.New("webhooks").Parse(`
{{if .Flash}}<div class="alert alert-success mb-4" role="alert"><span>{{.Flash}}</span></div>{{end}}
{{if .Error}}<div class="alert alert-error mb-4" role="alert"><span>{{.Error}}</span></div>{{end}}
{{if .CreatedSecret}}
<div class="alert alert-warning mb-4" role="alert">
  <div>
    <h2 class="font-semibold text-base-content mb-1">Signing secret created</h2>
    <p class="text-sm text-base-content/50">Copy this secret now. It will not be shown again.</p>
    <code class="block break-all bg-base-100 p-2 rounded mt-2">{{.CreatedSecret}}</code>
  </div>
</div>
{{end}}
<div class="grid gap-6 lg:grid-cols-2">
  <section class="card bg-base-100 shadow-sm">
    <div class="card-body">
      <h2 class="card-title">Add endpoint</h2>
      <p class="text-sm text-base-content/50 mb-4">Events matching the subscription pattern are POSTed with an HMAC-SHA256 signature.</p>
      <form method="post" action="/ext/webhooks/" class="space-y-4">
        <input type="hidden" name="csrf_token" value="{{.CSRF}}">
        <div class="field">
          <label class="label" for="webhook-name">Name</label>
          <input class="input input-bordered w-full" id="webhook-name" name="name" type="text" value="{{.Form.Name}}" maxlength="120" placeholder="e.g. CRM sync" required>
        </div>
        <div class="field">
          <label class="label" for="webhook-url">Endpoint URL</label>
          <input class="input input-bordered w-full" id="webhook-url" name="url" type="url" value="{{.Form.URL}}" placeholder="https://example.com/webhooks/manja" required>
        </div>
        <div class="field">
          <label class="label" for="webhook-events">Events</label>
          <input class="input input-bordered w-full" id="webhook-events" name="event_pattern" type="text" value="{{.Form.EventPattern}}" placeholder="* or opportunity.stage_changed,person.created" required>
          <p class="field-hint text-sm text-base-content/50">Use * for all events, or comma-separated exact event names.</p>
        </div>
        <label class="label cursor-pointer justify-start gap-3">
          <input class="checkbox" type="checkbox" name="allow_local" value="1"{{if .Form.AllowLocal}} checked{{end}}>
          <span>Allow local development targets</span>
        </label>
        <div class="flex justify-end">
          <button class="btn btn-primary" type="submit">Create endpoint</button>
        </div>
      </form>
    </div>
  </section>

  <section class="card bg-base-100 shadow-sm">
    <div class="card-body">
      <div class="flex items-center justify-between mb-4">
        <h2 class="card-title">Endpoints</h2>
        <span class="badge badge-neutral">{{len .Endpoints}} configured</span>
      </div>
      {{if .Endpoints}}
      <div class="overflow-x-auto">
        <table class="table table-zebra w-full">
          <thead>
            <tr>
              <th>Endpoint</th>
              <th>Events</th>
              <th>Status</th>
              <th>Created</th>
              <th>Last delivery</th>
              <th>Actions</th>
            </tr>
          </thead>
          <tbody>
            {{range .Endpoints}}
            <tr class="hover:bg-base-50">
              <td>
                <div class="font-medium text-base-content">{{.Name}}</div>
                <code class="block break-all text-sm text-base-content/50">{{.URL}}</code>
              </td>
              <td><code>{{.EventPattern}}</code></td>
              <td>
                {{if .Enabled}}<span class="badge badge-success badge-sm">Enabled</span>{{else}}<span class="badge badge-neutral badge-sm">Disabled</span>{{end}}
              </td>
              <td>{{.CreatedAt}}</td>
              <td>
                <a class="link link-hover" href="/ext/webhooks/{{.ID}}">History</a>
              </td>
              <td>
                <div class="flex flex-wrap gap-2">
                  <a class="btn btn-sm btn-ghost" href="/ext/webhooks/{{.ID}}">History</a>
                  <form method="post" action="/ext/webhooks/{{.ID}}/test">
                    <input type="hidden" name="csrf_token" value="{{$.CSRF}}">
                    <button class="btn btn-sm btn-primary" type="submit">Test</button>
                  </form>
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
      <div class="alert alert-info" role="status"><span>No webhook endpoints yet.</span></div>
      {{end}}
    </div>
  </section>
</div>
`))

var detailTemplate = template.Must(template.New("webhook-detail").Parse(`
{{if .Flash}}<div class="alert alert-success mb-4" role="alert"><span>{{.Flash}}</span></div>{{end}}
{{if .Error}}<div class="alert alert-error mb-4" role="alert"><span>{{.Error}}</span></div>{{end}}
<div class="grid gap-6 lg:grid-cols-2">
  <section class="card bg-base-100 shadow-sm">
    <div class="card-body">
      <div class="flex flex-wrap items-start justify-between gap-4 mb-4">
        <div>
          <h2 class="card-title">{{.Endpoint.Name}}</h2>
          <code class="block break-all text-sm text-base-content/50">{{.Endpoint.URL}}</code>
        </div>
        <div class="flex flex-wrap items-center gap-2">
          {{if .Endpoint.Enabled}}<span class="badge badge-success badge-sm">Enabled</span>{{else}}<span class="badge badge-neutral badge-sm">Disabled</span>{{end}}
          {{if .SecretSet}}<span class="badge badge-info badge-sm">Secret configured</span>{{else}}<span class="badge badge-warning badge-sm">No secret</span>{{end}}
          <span class="badge badge-neutral badge-sm">{{.Endpoint.EventPattern}}</span>
        </div>
      </div>
      <div class="flex flex-wrap gap-2">
        <form method="post" action="/ext/webhooks/{{.Endpoint.ID}}/test">
          <input type="hidden" name="csrf_token" value="{{.CSRF}}">
          <button class="btn btn-primary" type="submit">Send test</button>
        </form>
        <form method="post" action="/ext/webhooks/{{.Endpoint.ID}}/toggle">
          <input type="hidden" name="csrf_token" value="{{.CSRF}}">
          {{if .Endpoint.Enabled}}<button class="btn btn-ghost" type="submit">Disable</button>{{else}}<button class="btn btn-ghost" type="submit">Enable</button>{{end}}
        </form>
        <a class="btn btn-ghost" href="/ext/webhooks">Back to endpoints</a>
      </div>
    </div>
  </section>

  <section class="card bg-base-100 shadow-sm">
    <div class="card-body">
      <h2 class="card-title mb-4">Delivery history (last 50)</h2>
      {{if .Deliveries}}
      <div class="overflow-x-auto">
        <table class="table table-zebra w-full">
          <thead>
            <tr>
              <th>Event</th>
              <th>Status</th>
              <th>Attempt</th>
              <th>Response</th>
              <th>Duration</th>
              <th>Created</th>
              <th>Delivered</th>
              <th>Error</th>
              <th>Actions</th>
            </tr>
          </thead>
          <tbody>
            {{range .Deliveries}}
            <tr class="hover:bg-base-50">
              <td><code>{{.EventName}}</code></td>
              <td>
                {{if eq .Status "success"}}<span class="badge badge-success badge-sm">Success</span>
                {{else if eq .Status "failed"}}<span class="badge badge-error badge-sm">Failed</span>
                {{else}}<span class="badge badge-warning badge-sm">Pending</span>{{end}}
              </td>
              <td>{{.Attempt}}</td>
              <td>{{if gt .ResponseCode 0}}{{.ResponseCode}}{{else}}—{{end}}</td>
              <td>{{if gt .DurationMs 0}}{{.DurationMs}} ms{{else}}—{{end}}</td>
              <td>{{.CreatedAt}}</td>
              <td>{{if .DeliveredAt}}{{.DeliveredAt}}{{else}}—{{end}}</td>
              <td>{{if .Error}}<code class="text-error break-all">{{.Error}}</code>{{else}}—{{end}}</td>
              <td>
                {{if and .HasPayload (eq .Status "failed")}}
                <form method="post" action="/ext/webhooks/deliveries/{{.ID}}/retry">
                  <input type="hidden" name="csrf_token" value="{{$.CSRF}}">
                  <button class="btn btn-sm btn-primary" type="submit">Replay</button>
                </form>
                {{else}}—{{end}}
              </td>
            </tr>
            {{end}}
          </tbody>
        </table>
      </div>
      {{else}}
      <div class="alert alert-info" role="status"><span>No deliveries yet.</span></div>
      {{end}}
    </div>
  </section>
</div>
`))
