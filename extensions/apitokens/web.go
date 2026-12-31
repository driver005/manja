package apitokens

import (
	"bytes"
	"html/template"
	"net/http"
	"net/url"
	"strings"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

type plugin struct {
	deps  extension.Deps
	store TokenStore
	now   func() time.Time
}

type tokenView struct {
	ID        string
	Prefix    string
	Name      string
	Scopes    string
	Created   string
	LastUsed  string
	RevokedAt string
}

type indexPageData struct {
	CSRF         string
	Error        string
	Name         string
	ReadChecked  bool
	WriteChecked bool
	Active       []tokenView
	Revoked      []tokenView
}

type createdPageData struct {
	RawToken string
	Name     string
	Scopes   string
}

var indexTemplate = template.Must(template.New("api-tokens-index").Parse(`
{{if .Error}}
<div class="alert alert-soft alert-error" role="alert"><span class="alert-icon">!</span><span>{{.Error}}</span></div>
{{end}}

<div class="settings-grid">
  <div class="settings-main">
    <section class="card bg-base-100 shadow-sm">
      <header class="card-head">
        <div>
          <h2>Active tokens</h2>
          <p>Tokens that can currently call the Manja API for this workspace</p>
        </div>
        <span class="badge badge-soft badge-neutral">{{len .Active}} active</span>
      </header>
      <div class="card-body">
        {{if .Active}}
        <div class="table-wrap">
          <table class="data-table data-table-compact">
            <thead>
              <tr>
                <th scope="col">Prefix</th>
                <th scope="col">Name</th>
                <th scope="col">Scopes</th>
                <th scope="col">Created</th>
                <th scope="col">Last used</th>
                <th scope="col"><span class="sr-only">Actions</span></th>
              </tr>
            </thead>
            <tbody>
              {{range .Active}}
              <tr>
                <td><code>{{.Prefix}}…</code></td>
                <td><strong>{{.Name}}</strong></td>
                <td><span class="badge badge-ghost badge-sm">{{.Scopes}}</span></td>
                <td>{{.Created}}</td>
                <td>{{.LastUsed}}</td>
                <td class="cell-action">
                  <form method="post" action="/ext/api/tokens/{{.ID}}/revoke" data-confirm="Revoke the token “{{.Name}}”? Any integration using it will stop working.">
                    <input type="hidden" name="csrf_token" value="{{$.CSRF}}">
                    <button class="btn btn-ghost btn-xs text-error" type="submit">Revoke</button>
                  </form>
                </td>
              </tr>
              {{end}}
            </tbody>
          </table>
        </div>
        {{else}}
        <div class="empty-inline-block">
          <span class="empty-inline-icon">API</span>
          <p>No active API tokens yet. Create one to connect a script or integration.</p>
        </div>
        {{end}}
      </div>
    </section>

    <section class="card bg-base-100 shadow-sm">
      <header class="card-head">
        <div>
          <h2>Revoked tokens</h2>
          <p>Tokens that can no longer authenticate</p>
        </div>
        <span class="badge badge-soft badge-neutral">{{len .Revoked}} revoked</span>
      </header>
      <div class="card-body">
        {{if .Revoked}}
        <div class="table-wrap">
          <table class="data-table data-table-compact">
            <thead>
              <tr>
                <th scope="col">Prefix</th>
                <th scope="col">Name</th>
                <th scope="col">Scopes</th>
                <th scope="col">Created</th>
                <th scope="col">Last used</th>
                <th scope="col">Revoked</th>
              </tr>
            </thead>
            <tbody>
              {{range .Revoked}}
              <tr>
                <td><code>{{.Prefix}}…</code></td>
                <td><strong>{{.Name}}</strong></td>
                <td><span class="badge badge-ghost badge-sm">{{.Scopes}}</span></td>
                <td>{{.Created}}</td>
                <td>{{.LastUsed}}</td>
                <td>{{.RevokedAt}}</td>
              </tr>
              {{end}}
            </tbody>
          </table>
        </div>
        {{else}}
        <div class="empty-inline-block">
          <span class="empty-inline-icon">API</span>
          <p>No revoked tokens.</p>
        </div>
        {{end}}
      </div>
    </section>
  </div>

  <aside class="settings-side">
    <section class="card bg-base-100 shadow-sm">
      <header class="card-head">
        <div>
          <h2>Create a token</h2>
          <p>Name it for the integration that will use it</p>
        </div>
      </header>
      <div class="card-body">
        <form class="stack-form" method="post" action="/ext/api/tokens" novalidate>
          <input type="hidden" name="csrf_token" value="{{.CSRF}}">
          <div class="field">
            <label for="api-token-name">Token name <span class="required">*</span></label>
            <input class="input w-full" id="api-token-name" name="name" type="text" value="{{.Name}}" maxlength="120" placeholder="e.g. Reporting sync" required>
          </div>
          <fieldset class="field">
            <legend>Scopes</legend>
            <label class="checkbox-label" for="api-scope-read">
              <input class="checkbox checkbox-primary checkbox-sm" id="api-scope-read" name="scopes" type="checkbox" value="read"{{if .ReadChecked}} checked{{end}}>
              <span>Read — list and view records</span>
            </label>
            <label class="checkbox-label" for="api-scope-write">
              <input class="checkbox checkbox-primary checkbox-sm" id="api-scope-write" name="scopes" type="checkbox" value="write"{{if .WriteChecked}} checked{{end}}>
              <span>Write — add notes and tasks</span>
            </label>
            <span class="field-hint">Use <code>Authorization: Bearer &lt;token&gt;</code> with requests to <code>/ext/api/v1/...</code>.</span>
          </fieldset>
          <button class="btn btn-primary" type="submit">Create token</button>
        </form>
      </div>
    </section>
  </aside>
</div>
`))

var createdTemplate = template.Must(template.New("api-tokens-created").Parse(`
<div class="alert alert-soft alert-success" role="status">
  <span class="alert-icon">✓</span>
  <span><strong>Token created.</strong> Copy it now — it will not be shown again.</span>
</div>

<section class="card bg-base-100 shadow-sm">
  <header class="card-head">
    <div>
      <h2>{{.Name}}</h2>
      <p>Scopes: {{.Scopes}}</p>
    </div>
  </header>
  <div class="card-body">
    <div class="field">
      <label for="api-new-token">Your API token</label>
      <input class="input w-full font-mono" id="api-new-token" type="text" value="{{.RawToken}}" readonly autocomplete="off" spellcheck="false">
      <span class="field-hint">This is the only time the full token is displayed. Store it somewhere safe before leaving this page.</span>
    </div>
    <div class="form-actions">
      <a class="btn btn-secondary" href="/ext/api">Back to API tokens</a>
    </div>
  </div>
</section>
`))

func formatViewTime(t time.Time) string {
	if t.IsZero() {
		return "—"
	}
	return t.UTC().Format("2006-01-02 15:04 UTC")
}

func formatViewTimePtr(t *time.Time) string {
	if t == nil || t.IsZero() {
		return "Never"
	}
	return formatViewTime(*t)
}

func tokenViewOf(token Token) tokenView {
	view := tokenView{
		ID:       token.ID,
		Prefix:   token.Prefix,
		Name:     token.Name,
		Scopes:   strings.Join(token.Scopes, ", "),
		Created:  formatViewTime(token.CreatedAt),
		LastUsed: formatViewTimePtr(token.LastUsedAt),
	}
	if view.Scopes == "" {
		view.Scopes = "—"
	}
	if token.RevokedAt != nil {
		view.RevokedAt = formatViewTime(*token.RevokedAt)
	}
	return view
}

func (p *plugin) renderHTML(w http.ResponseWriter, r *http.Request, body string) {
	if err := extension.RenderPage(w, r, extension.Page{
		Title:    "API tokens",
		Subtitle: "Scoped personal access tokens for the Manja REST API.",
		Body:     template.HTML(body),
	}); err != nil {
		http.Error(w, "could not render API tokens page", http.StatusInternalServerError)
	}
}

func (p *plugin) renderIndex(w http.ResponseWriter, r *http.Request, data indexPageData) {
	tokens, err := p.store.ListTokens(r.Context(), dataWorkspace(r))
	if err != nil {
		http.Error(w, "could not load API tokens", http.StatusInternalServerError)
		return
	}
	for _, token := range tokens {
		view := tokenViewOf(token)
		if token.RevokedAt != nil {
			data.Revoked = append(data.Revoked, view)
		} else {
			data.Active = append(data.Active, view)
		}
	}
	var buf bytes.Buffer
	if err := indexTemplate.Execute(&buf, data); err != nil {
		http.Error(w, "could not render API tokens page", http.StatusInternalServerError)
		return
	}
	p.renderHTML(w, r, buf.String())
}

func dataWorkspace(r *http.Request) string {
	info, _ := extension.RequestInfoFromContext(r.Context())
	return info.WorkspaceID
}

func (p *plugin) handleIndex(w http.ResponseWriter, r *http.Request) {
	info, ok := extension.RequestInfoFromContext(r.Context())
	if !ok || info.WorkspaceID == "" || info.UserID == "" {
		http.Error(w, "missing request context", http.StatusInternalServerError)
		return
	}
	p.renderIndex(w, r, indexPageData{CSRF: info.CSRFToken, ReadChecked: true})
}

func (p *plugin) handleCreate(w http.ResponseWriter, r *http.Request) {
	info, ok := extension.RequestInfoFromContext(r.Context())
	if !ok || info.WorkspaceID == "" || info.UserID == "" {
		http.Error(w, "missing request context", http.StatusInternalServerError)
		return
	}
	if err := r.ParseForm(); err != nil {
		p.renderIndex(w, r, indexPageData{CSRF: info.CSRFToken, Error: "The form could not be read. Try again.", ReadChecked: true})
		return
	}
	name := strings.TrimSpace(r.PostFormValue("name"))
	scopeValues := r.PostForm["scopes"]
	data := indexPageData{CSRF: info.CSRFToken, Name: name}
	for _, scope := range scopeValues {
		switch strings.ToLower(strings.TrimSpace(scope)) {
		case "read":
			data.ReadChecked = true
		case "write":
			data.WriteChecked = true
		}
	}

	scopes, err := NormalizeScopes(scopeValues)
	if err != nil {
		data.Error = "Choose read and/or write access for the token."
		p.renderIndex(w, r, data)
		return
	}
	if name == "" {
		data.Error = "Token name is required."
		p.renderIndex(w, r, data)
		return
	}
	if len([]rune(name)) > 120 {
		data.Error = "Keep the token name under 120 characters."
		p.renderIndex(w, r, data)
		return
	}

	raw, hash, prefix, err := GenerateToken()
	if err != nil {
		http.Error(w, "could not generate API token", http.StatusInternalServerError)
		return
	}
	token, err := p.store.CreateToken(r.Context(), Token{
		WorkspaceID: info.WorkspaceID,
		UserID:      info.UserID,
		Name:        name,
		Prefix:      prefix,
		TokenHash:   hash,
		Scopes:      scopes,
		CreatedAt:   p.now().UTC(),
	})
	if err != nil {
		http.Error(w, "could not save API token", http.StatusInternalServerError)
		return
	}

	var buf bytes.Buffer
	if err := createdTemplate.Execute(&buf, createdPageData{
		RawToken: raw,
		Name:     token.Name,
		Scopes:   strings.Join(token.Scopes, ", "),
	}); err != nil {
		http.Error(w, "could not render API token", http.StatusInternalServerError)
		return
	}
	p.renderHTML(w, r, buf.String())
}

func (p *plugin) handleRevoke(w http.ResponseWriter, r *http.Request) {
	info, ok := extension.RequestInfoFromContext(r.Context())
	if !ok || info.WorkspaceID == "" || info.UserID == "" {
		http.Error(w, "missing request context", http.StatusInternalServerError)
		return
	}
	id := pathParam(r, "id")
	if id == "" {
		http.NotFound(w, r)
		return
	}
	revoked, err := p.store.RevokeToken(r.Context(), info.WorkspaceID, id, p.now().UTC())
	if err != nil {
		http.Error(w, "could not revoke API token", http.StatusInternalServerError)
		return
	}
	if !revoked {
		http.Error(w, "API token not found.", http.StatusNotFound)
		return
	}
	path := "/ext/api?flash=" + url.QueryEscape("API token revoked.")
	http.Redirect(w, r, path, http.StatusSeeOther)
}

func pathParam(r *http.Request, name string) string {
	if value := r.PathValue(name); value != "" {
		return value
	}
	segments := strings.Split(strings.Trim(r.URL.Path, "/"), "/")
	switch name {
	case "id":
		for i := 0; i+1 < len(segments); i++ {
			if segments[i] == "tokens" {
				return segments[i+1]
			}
		}
	case "kind":
		for i := 0; i+2 < len(segments); i++ {
			if segments[i] == "v1" {
				return segments[i+1]
			}
		}
	}
	return ""
}
