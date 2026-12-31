package aiassist

import "html/template"

var indexTemplate = template.Must(template.New("aiassist-index").Parse(`
{{define "index"}}
<div class="stack">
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
            <p>{{.Content}}</p>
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
