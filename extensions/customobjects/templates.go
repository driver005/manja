package customobjects

import "html/template"

var pageTemplates = template.Must(template.New("custom-objects").Parse(`
{{define "list"}}
<div class="page-head">
  <div>
    <p class="eyebrow">Extensions</p>
    <h1>Custom objects</h1>
    <p class="page-sub">Define your own records, fields, and data for this workspace.</p>
  </div>
</div>

{{if .Error}}
<div class="alert alert-error" role="alert"><span>{{.Error}}</span></div>
{{end}}

<section class="card bg-base-100 shadow-sm">
  <div class="card-body">
    <h2 class="card-title">Create object</h2>
    <form method="post" action="/ext/custom-objects/objects">
      <input type="hidden" name="csrf_token" value="{{.CSRFToken}}">
      <div class="form-grid">
        <div class="field">
          <label for="object-name">Name</label>
          <input class="input w-full" id="object-name" name="name" type="text" value="{{.Form.Name}}" maxlength="120" placeholder="Service tickets" required>
        </div>
        <div class="field">
          <label for="object-slug">Slug</label>
          <input class="input w-full" id="object-slug" name="slug" type="text" value="{{.Form.Slug}}" maxlength="80" placeholder="service-tickets">
          <span class="field-hint">Lowercase letters, numbers, and hyphens. Leave blank to derive from the name.</span>
        </div>
      </div>
      <div class="form-actions">
        <button class="btn btn-primary" type="submit">Create object</button>
      </div>
    </form>
  </div>
</section>

<section class="card bg-base-100 shadow-sm">
  <header class="card-head">
    <div>
      <h2>Objects <span class="count-badge">{{len .Objects}}</span></h2>
      <p>Workspace custom object definitions</p>
    </div>
  </header>
  {{if .Objects}}
  <div class="table-wrap">
    <table class="table data-table">
      <thead>
        <tr>
          <th>Name</th>
          <th>Slug</th>
          <th class="num">Records</th>
          <th></th>
        </tr>
      </thead>
      <tbody>
        {{range .Objects}}
        <tr>
          <td><a class="strong-link" href="/ext/custom-objects/objects/{{.ID}}">{{.Name}}</a></td>
          <td><code>{{.Slug}}</code></td>
          <td class="num"><span class="badge badge-ghost">{{.RecordCount}}</span></td>
          <td class="cell-action"><a class="btn btn-ghost btn-sm" href="/ext/custom-objects/objects/{{.ID}}">Open</a></td>
        </tr>
        {{end}}
      </tbody>
    </table>
  </div>
  {{else}}
  <div class="empty-state">
    <span class="empty-icon">&#9633;</span>
    <h2>No custom objects yet</h2>
    <p>Create an object above, then add fields and records that fit your workflow.</p>
  </div>
  {{end}}
</section>
{{end}}

{{define "detail"}}
<nav class="breadcrumb" aria-label="Breadcrumb">
  <a href="/ext/custom-objects/">&larr; Custom objects</a>
  <span class="breadcrumb-sep">/</span>
  <span>{{.Object.Name}}</span>
</nav>

<div class="page-head">
  <div>
    <p class="eyebrow">Custom object</p>
    <h1>{{.Object.Name}}</h1>
    <p class="page-sub"><code>{{.Object.Slug}}</code></p>
  </div>
  <div class="page-actions">
    <form method="post" action="/ext/custom-objects/objects/{{.Object.ID}}/delete">
      <input type="hidden" name="csrf_token" value="{{.CSRFToken}}">
      <button class="btn btn-error btn-soft btn-sm" type="submit">Delete object</button>
    </form>
  </div>
</div>

{{if .FieldError}}
<div class="alert alert-error" role="alert"><span>{{.FieldError}}</span></div>
{{end}}
{{if .RecordError}}
<div class="alert alert-error" role="alert"><span>{{.RecordError}}</span></div>
{{end}}

<section class="card bg-base-100 shadow-sm">
  <header class="card-head">
    <div>
      <h2>Fields <span class="count-badge">{{len .Fields}}</span></h2>
      <p>Fields define the shape of every record in this object.</p>
    </div>
  </header>
  <div class="card-body">
    {{if .Fields}}
    <div class="table-wrap">
      <table class="table data-table">
        <thead>
          <tr><th>Field</th><th>Type</th><th>Options</th><th>Required</th><th></th></tr>
        </thead>
        <tbody>
          {{range .Fields}}
          <tr>
            <td><strong>{{.Name}}</strong><br><code>{{.FieldKey}}</code></td>
            <td><span class="badge badge-ghost">{{.FieldType}}</span></td>
            <td>{{if .Options}}{{range $i, $option := .Options}}{{if $i}}, {{end}}{{$option}}{{end}}{{else}}<span class="muted">—</span>{{end}}</td>
            <td>{{if .Required}}<span class="badge badge-warning">Required</span>{{else}}<span class="muted">Optional</span>{{end}}</td>
            <td class="cell-action">
              <form method="post" action="/ext/custom-objects/objects/{{$.Object.ID}}/fields/{{.ID}}/delete">
                <input type="hidden" name="csrf_token" value="{{$.CSRFToken}}">
                <button class="btn btn-ghost btn-xs" type="submit">Delete</button>
              </form>
            </td>
          </tr>
          {{end}}
        </tbody>
      </table>
    </div>
    {{else}}
    <p class="muted">No fields yet. Add the first field below.</p>
    {{end}}

    <h3>Add field</h3>
    <form method="post" action="/ext/custom-objects/objects/{{.Object.ID}}/fields">
      <input type="hidden" name="csrf_token" value="{{.CSRFToken}}">
      <div class="form-grid">
        <div class="field">
          <label for="field-name">Name</label>
          <input class="input w-full" id="field-name" name="name" type="text" value="{{.FieldForm.Name}}" maxlength="120" placeholder="Priority" required>
        </div>
        <div class="field">
          <label for="field-type">Type</label>
          <select class="select w-full" id="field-type" name="field_type">
            {{range .FieldTypes}}<option value="{{.}}"{{if eq . $.FieldForm.Type}} selected{{end}}>{{.}}</option>{{end}}
          </select>
        </div>
        <div class="field field-span-2">
          <label for="field-options">Options</label>
          <input class="input w-full" id="field-options" name="options" type="text" value="{{.FieldForm.Options}}" placeholder="Low, Medium, High">
          <span class="field-hint">Comma-separated options, used for select fields.</span>
        </div>
        <div class="field">
          <label class="label cursor-pointer">
            <span>Required</span>
            <input class="checkbox checkbox-primary" name="required" type="checkbox" value="1"{{if .FieldForm.Required}} checked{{end}}>
          </label>
        </div>
      </div>
      <div class="form-actions">
        <button class="btn btn-secondary" type="submit">Add field</button>
      </div>
    </form>
  </div>
</section>

<section class="card bg-base-100 shadow-sm">
  <header class="card-head">
    <div>
      <h2>Records <span class="count-badge">{{len .RecordRows}}</span></h2>
      <p>Stored values for {{.Object.Name}}</p>
    </div>
  </header>
  <div class="card-body">
    {{if .Fields}}
    {{if .RecordRows}}
    <div class="table-wrap">
      <table class="table data-table">
        <thead>
          <tr>
            {{range .Fields}}<th>{{.Name}}</th>{{end}}
            <th>Created</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {{range .RecordRows}}
          <tr>
            {{range .Cells}}<td>{{if .Value}}{{.Value}}{{else}}<span class="muted">—</span>{{end}}</td>{{end}}
            <td>{{.CreatedAt}}</td>
            <td class="cell-action">
              <form method="post" action="/ext/custom-objects/objects/{{$.Object.ID}}/records/{{.ID}}/delete">
                <input type="hidden" name="csrf_token" value="{{$.CSRFToken}}">
                <button class="btn btn-ghost btn-xs" type="submit">Delete</button>
              </form>
            </td>
          </tr>
          {{end}}
        </tbody>
      </table>
    </div>
    {{else}}
    <p class="muted">No records yet. Add the first record below.</p>
    {{end}}

    <h3>Add record</h3>
    <form method="post" action="/ext/custom-objects/objects/{{.Object.ID}}/records">
      <input type="hidden" name="csrf_token" value="{{.CSRFToken}}">
      <div class="form-grid">
        {{range .FieldInputs}}
        {{$field := .}}
        <div class="field{{if .Error}} has-error{{end}}">
          <label for="record-{{.Field.FieldKey}}">{{.Field.Name}}{{if .Field.Required}} <span class="required">*</span>{{end}}</label>
          {{if eq .Field.FieldType "text"}}
          <input class="input w-full" id="record-{{.Field.FieldKey}}" name="{{.Field.FieldKey}}" type="text" value="{{.Value}}" maxlength="1000"{{if .Field.Required}} required{{end}}>
          {{else if eq .Field.FieldType "number"}}
          <input class="input w-full" id="record-{{.Field.FieldKey}}" name="{{.Field.FieldKey}}" type="number" step="any" value="{{.Value}}"{{if .Field.Required}} required{{end}}>
          {{else if eq .Field.FieldType "date"}}
          <input class="input w-full" id="record-{{.Field.FieldKey}}" name="{{.Field.FieldKey}}" type="date" value="{{.Value}}"{{if .Field.Required}} required{{end}}>
          {{else if eq .Field.FieldType "checkbox"}}
          <input type="hidden" name="{{.Field.FieldKey}}" value="0">
          <input class="checkbox checkbox-primary" id="record-{{.Field.FieldKey}}" name="{{.Field.FieldKey}}" type="checkbox" value="1"{{if .Checked}} checked{{end}}>
          {{else if eq .Field.FieldType "select"}}
          <select class="select w-full" id="record-{{.Field.FieldKey}}" name="{{.Field.FieldKey}}"{{if .Field.Required}} required{{end}}>
            <option value="">Choose…</option>
            {{range .Field.Options}}<option value="{{.}}"{{if eq . $field.Value}} selected{{end}}>{{.}}</option>{{end}}
          </select>
          {{end}}
          {{if .Error}}<span class="field-error">{{.Error}}</span>{{end}}
        </div>
        {{end}}
      </div>
      <div class="form-actions">
        <button class="btn btn-primary" type="submit">Add record</button>
      </div>
    </form>
    {{else}}
    <div class="alert alert-info" role="status"><span>Add a field before adding records.</span></div>
    {{end}}
  </div>
</section>
{{end}}

{{define "error"}}
<section class="card bg-base-100 shadow-sm">
  <div class="card-body">
    <h1>{{.Title}}</h1>
    <p>{{.Message}}</p>
    {{if .BackURL}}<div><a class="btn btn-primary" href="{{.BackURL}}">Back to custom objects</a></div>{{end}}
  </div>
</section>
{{end}}
`))
