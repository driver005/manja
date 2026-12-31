package aiassist

import "html/template"

var indexTemplate = template.Must(template.New("aiassist-index").Parse(`
{{define "index"}}
<div class="stack">
  {{if .Error}}<div class="alert alert-soft alert-error" role="alert"><span>{{.Error}}</span></div>{{end}}
  <section class="card bg-base-100 shadow-sm">
    <div class="card-body">
      <h2 class="card-title">New conversation</h2>
      <form method="post" action="/ext/aiassist/conversations" class="grid gap-4">
        <input type="hidden" name="csrf_token" value="{{.CSRF}}">
        <label class="form-control">
          <span class="label-text">Title</span>
          <input class="input w-full" type="text" name="title" maxlength="120" required>
        </label>
        <div>
          <button class="btn btn-primary" type="submit">Create conversation</button>
        </div>
      </form>
    </div>
  </section>

  <section class="card bg-base-100 shadow-sm">
    <div class="card-body">
      <div class="flex items-center justify-between gap-3">
        <h2 class="card-title">Provider settings</h2>
        {{if .APIKeyConfigured}}<span class="badge badge-soft badge-success">API key configured</span>{{else}}<span class="badge badge-soft badge-neutral">API key not configured</span>{{end}}
      </div>
      <p class="field-hint">Choose the deterministic workspace-record assistant or an OpenAI-compatible chat completions provider. HTTP and HTTPS base URLs are allowed, including self-hosted or local endpoints.</p>
      <form method="post" action="/ext/aiassist/settings" class="grid gap-4">
        <input type="hidden" name="csrf_token" value="{{.CSRF}}">
        <div class="field">
          <label for="aiassist-provider">Provider</label>
          <select class="select w-full" id="aiassist-provider" name="provider">
            <option value="deterministic"{{if eq .Settings.Provider "deterministic"}} selected{{end}}>Deterministic (workspace records)</option>
            <option value="openai"{{if eq .Settings.Provider "openai"}} selected{{end}}>OpenAI-compatible</option>
          </select>
        </div>
        <div class="field">
          <label for="aiassist-base-url">Base URL</label>
          <input class="input w-full" id="aiassist-base-url" name="base_url" type="url" value="{{.Settings.BaseURL}}" maxlength="2048" placeholder="https://api.openai.com/v1">
          <p class="field-hint">The extension appends /chat/completions to this URL.</p>
        </div>
        <div class="field">
          <label for="aiassist-model">Model</label>
          <input class="input w-full" id="aiassist-model" name="model" type="text" value="{{.Settings.Model}}" maxlength="120" placeholder="gpt-4o-mini">
        </div>
        <div class="field">
          <label for="aiassist-system-prompt">System prompt (optional)</label>
          <textarea class="textarea w-full" id="aiassist-system-prompt" name="system_prompt" rows="3" maxlength="8000" placeholder="Leave blank to use the default CRM assistant prompt.">{{.Settings.SystemPrompt}}</textarea>
        </div>
        <div class="form-actions">
          <button class="btn btn-primary" type="submit">Save settings</button>
        </div>
      </form>
      <div class="divider"></div>
      <form method="post" action="/ext/aiassist/settings/key" class="grid gap-4">
        <input type="hidden" name="csrf_token" value="{{.CSRF}}">
        <div class="field">
          <label for="aiassist-api-key">API key</label>
          <input class="input w-full" id="aiassist-api-key" name="api_key" type="password" autocomplete="new-password" maxlength="4096" placeholder="Enter a new API key">
          <p class="field-hint">Stored write-only. The saved key is never rendered; saving replaces any existing key.</p>
        </div>
        {{if not .SecretStorageAvailable}}<p class="field-hint">API key storage is unavailable; configure MANJA_SECRET_KEY to enable encrypted secret storage.</p>{{end}}
        <div class="form-actions">
          <button class="btn btn-secondary" type="submit">Save API key</button>
        </div>
      </form>
      {{if .APIKeyConfigured}}
      <form method="post" action="/ext/aiassist/settings/key/delete">
        <input type="hidden" name="csrf_token" value="{{.CSRF}}">
        <button class="btn btn-sm btn-error" type="submit">Clear API key</button>
      </form>
      {{end}}
    </div>
  </section>

  <div class="flex items-center justify-between gap-3">
    <p class="field-hint">Replies are generated asynchronously; refresh to see new messages.</p>
    <a class="btn btn-sm btn-ghost" href="/ext/aiassist/">Refresh</a>
  </div>

  {{if .Conversations}}
  {{range .Conversations}}
  <section class="card bg-base-100 shadow-sm">
    <div class="card-body">
      <h2 class="card-title">{{.Title}}</h2>
      {{if .Messages}}
      <div class="space-y-2">
        {{range .Messages}}
        <div class="card bg-base-100 shadow-sm">
          <div class="card-body">
            <span class="badge badge-neutral">{{.Role}}</span>
            <p class="whitespace-pre-wrap">{{.Content}}</p>
          </div>
        </div>
        {{end}}
      </div>
      {{end}}
      <form method="post" action="/ext/aiassist/conversations/{{.ID}}/messages" class="grid gap-4">
        <input type="hidden" name="csrf_token" value="{{$.CSRF}}">
        <input class="input w-full" type="text" name="content" placeholder="Ask about this conversation">
        <button class="btn btn-primary" type="submit">Send message</button>
      </form>
    </div>
  </section>
  {{end}}
  {{else}}
  <section class="empty-state">
    <h2>No conversations yet</h2>
    <p>Create your first conversation above to start chatting with workspace records.</p>
  </section>
  {{end}}
</div>
{{end}}
`))

var enrichButtonsTemplate = template.Must(template.New("aiassist-enrich-buttons").Parse(`
{{define "enrich-buttons"}}
<div class="flex gap-2">
  <form method="post" action="/ext/aiassist/enrich/company/{{.CompanyID}}">
    <input type="hidden" name="csrf_token" value="{{.CSRF}}">
    <button class="btn btn-sm btn-secondary" type="submit">Enrich company</button>
  </form>
  <form method="post" action="/ext/aiassist/enrich/person/{{.PersonID}}">
    <input type="hidden" name="csrf_token" value="{{.CSRF}}">
    <button class="btn btn-sm btn-secondary" type="submit">Enrich person</button>
  </form>
</div>
{{end}}
`))
