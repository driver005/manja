package customobjects

import (
	"html/template"
	"strings"
)

var iconPaths = map[string]string{
	"dashboard":     `<rect width="7" height="9" x="3" y="3" rx="1"/><rect width="7" height="5" x="14" y="3" rx="1"/><rect width="7" height="9" x="14" y="12" rx="1"/><rect width="7" height="5" x="3" y="16" rx="1"/>`,
	"building":      `<path d="M6 22V4a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v18Z"/><path d="M6 12H4a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2h2"/><path d="M18 9h2a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-2"/><path d="M10 6h4"/><path d="M10 10h4"/><path d="M10 14h4"/><path d="M10 18h4"/>`,
	"users":         `<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/>`,
	"user-plus":     `<path d="M2 21a8 8 0 0 1 13.292-6"/><circle cx="10" cy="8" r="5"/><path d="M19 16v6"/><path d="M22 19h-6"/>`,
	"target":        `<circle cx="12" cy="12" r="10"/><circle cx="12" cy="12" r="6"/><circle cx="12" cy="12" r="2"/>`,
	"check-square":  `<path d="m9 11 3 3L22 4"/><path d="M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11"/>`,
	"settings":      `<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>`,
	"plus":          `<path d="M5 12h14"/><path d="M12 5v14"/>`,
	"search":        `<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>`,
	"arrow-left":    `<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>`,
	"arrow-right":   `<path d="M5 12h14"/><path d="m12 5 7 7-7 7"/>`,
	"pencil":        `<path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"/><path d="m15 5 4 4"/>`,
	"archive":       `<rect width="20" height="5" x="2" y="3" rx="1"/><path d="M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8"/><path d="M10 12h4"/>`,
	"trash":         `<path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 1v2"/><line x1="10" x2="10" y1="11" y2="17"/><line x1="14" x2="14" y1="11" y2="17"/>`,
	"check":         `<path d="M20 6 9 17l-5-5"/>`,
	"x":             `<path d="M18 6 6 18"/><path d="m6 6 12 12"/>`,
	"calendar":      `<path d="M8 2v4"/><path d="M16 2v4"/><rect width="18" height="18" x="3" y="4" rx="2"/><path d="M3 10h18"/>`,
	"clock":         `<circle cx="12" cy="12" r="10"/><polyline points="12 6 12 12 16 14"/>`,
	"mail":          `<rect width="20" height="16" x="2" y="4" rx="2"/><path d="m22 7-8.97 5.7a1.94 1.94 0 0 1-2.06 0L2 7"/>`,
	"phone":         `<path d="M22 16.92v3a2 2 0 0 1-2.18 2 19.79 19.79 0 0 1-8.63-3.07 19.5 19.5 0 0 1-6-6 19.79 19.79 0 0 1-3.07-8.67A2 2 0 0 1 4.11 2h3a2 2 0 0 1 2 1.72 12.84 12.84 0 0 0 .7 2.81 2 2 0 0 1-.45 2.11L8.09 9.91a16 16 0 0 0 6 6l1.27-1.27a2 2 0 0 1 2.11-.45 12.84 12.84 0 0 0 2.81.7A2 2 0 0 1 22 16.92z"/>`,
	"globe":         `<circle cx="12" cy="12" r="10"/><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"/><path d="M2 12h20"/>`,
	"map-pin":       `<path d="M20 10c0 4.993-5.539 10.193-7.399 11.799a1 1 0 0 1-1.202 0C9.539 20.193 4 14.993 4 10a8 8 0 0 1 16 0"/><circle cx="12" cy="10" r="3"/>`,
	"briefcase":     `<path d="M16 20V4a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v16"/><rect width="20" height="14" x="2" y="6" rx="2"/>`,
	"dollar":        `<line x1="12" x2="12" y1="2" y2="22"/><path d="M17 5H9.5a3.5 3.5 0 0 0 0 7h5a3.5 3.5 0 0 1 0 7H6"/>`,
	"note":          `<path d="M16 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V8Z"/><path d="M15 3v4a2 2 0 0 0 2 2h4"/><path d="M8 13h6"/><path d="M8 17h4"/>`,
	"logout":        `<path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"/><polyline points="16 17 21 12 16 7"/><line x1="21" x2="9" y1="12" y2="12"/>`,
	"chevron-down":  `<path d="m6 9 6 6 6-6"/>`,
	"chevron-left":  `<path d="m15 18-6-6 6-6"/>`,
	"chevron-right": `<path d="m9 18 6-6-6-6"/>`,
	"menu":          `<line x1="4" x2="20" y1="12" y2="12"/><line x1="4" x2="20" y1="6" y2="6"/><line x1="4" x2="20" y1="18" y2="18"/>`,
	"sparkle":       `<path d="m12 3-1.912 5.813a2 2 0 0 1-1.275 1.275L3 12l5.813 1.912a2 2 0 0 1 1.275 1.275L12 21l1.912-5.813a2 2 0 0 1 1.275 1.275L21 12l-5.813-1.912a2 2 0 0 1-1.275-1.275L12 3Z"/>`,
	"trending-up":   `<polyline points="22 7 13.5 15.5 8.5 10.5 2 17"/><polyline points="16 7 22 7 22 13"/>`,
	"alert-circle":  `<circle cx="12" cy="12" r="10"/><line x1="12" x2="12" y1="8" y2="12"/><line x1="12" x2="12.01" y1="16" y2="16"/>`,
	"list":          `<line x1="8" x2="21" y1="6" y2="6"/><line x1="8" x2="21" y1="12" y2="12"/><line x1="8" x2="21" y1="18" y2="18"/><line x1="3" x2="3.01" y1="6" y2="6"/><line x1="3" x2="3.01" y1="12" y2="12"/><line x1="3" x2="3.01" y1="18" y2="18"/>`,
	"kanban":        `<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M8 7v7"/><path d="M12 7v4"/><path d="M16 7v9"/>`,
	"external-link": `<path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>`,
	"layers":        `<path d="M12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83Z"/><path d="m22 17.65-9.17 4.16a2 2 0 0 1-1.66 0L2 17.65"/><path d="m22 12.65-9.17 4.16a2 2 0 0 1-1.66 0L2 12.65"/>`,
	"download":      `<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" x2="12" y1="15" y2="3"/>`,
	"upload":        `<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" x2="12" y1="3" y2="15"/>`,
	"command":       `<path d="M15 6v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3V6a3 3 0 1 0-3 3h12a3 3 0 1 0-3 3"/>`,
	"inbox":         `<polyline points="22 12 16 12 14 15 10 15 8 12 2 12"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/>`,
	"lock":          `<rect width="18" height="11" x="3" y="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>`,
	"more":          `<circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/><circle cx="5" cy="12" r="1"/>`,
	"building-plus": `<path d="M12 9v6"/><path d="M16 12h-8"/><path d="M3 21h18"/><path d="M6 21V5a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v16"/>`,
}

func icon(name string) template.HTML {
	body, ok := iconPaths[name]
	if !ok {
		body = iconPaths["sparkle"]
	}
	return template.HTML(`<svg class="icon" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">` + body + `</svg>`)
}

var pageTemplates = template.Must(template.New("custom-objects").Funcs(template.FuncMap{
	"icon": icon,
	"add":  func(a, b int) int { return a + b },
	"sub":  func(a, b int) int { return a - b },
	"joinRoles": func(roles []string) string {
		return strings.Join(roles, ",")
	},
}).Parse(`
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

{{if .CanManageSchema}}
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
{{else}}
<div class="alert alert-info" role="status"><span>Only workspace owners and admins can create custom objects.</span></div>
{{end}}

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
  {{if .CanManageSchema}}
  <div class="page-actions">
    <button class="btn btn-ghost btn-sm" onclick="toggleEditObject()">Edit object</button>
    <form method="post" action="/ext/custom-objects/objects/{{.Object.ID}}/delete">
      <input type="hidden" name="csrf_token" value="{{.CSRFToken}}">
      <button class="btn btn-error btn-soft btn-sm" type="submit">Delete object</button>
    </form>
  </div>
  {{end}}
</div>

{{if .FieldError}}
<div class="alert alert-error" role="alert"><span>{{.FieldError}}</span></div>
{{end}}
{{if .RecordError}}
<div class="alert alert-error" role="alert"><span>{{.RecordError}}</span></div>
{{end}}

{{if .CanManageSchema}}
<!-- Edit Object Form (hidden by default) -->
<div id="edit-object-form" class="card bg-base-100 shadow-sm" style="display: none;">
  <div class="card-body">
    <h2 class="card-title">Edit object</h2>
    <form method="post" action="/ext/custom-objects/objects/{{.Object.ID}}/update">
      <input type="hidden" name="csrf_token" value="{{.CSRFToken}}">
      <div class="form-grid">
        <div class="field">
          <label for="edit-object-name">Name</label>
          <input class="input w-full" id="edit-object-name" name="name" type="text" value="{{.Object.Name}}" maxlength="120" required>
        </div>
        <div class="field">
          <label for="edit-object-slug">Slug</label>
          <input class="input w-full" id="edit-object-slug" name="slug" type="text" value="{{.Object.Slug}}" maxlength="80" required>
          <span class="field-hint">Lowercase letters, numbers, and hyphens only.</span>
        </div>
      </div>
      <div class="form-actions">
        <button class="btn btn-primary" type="submit">Save changes</button>
        <button type="button" class="btn btn-ghost" onclick="toggleEditObject()">Cancel</button>
      </div>
    </form>
  </div>
</div>

{{end}}

{{if .CanManageSchema}}
<section class="card bg-base-100 shadow-sm">
  <header class="card-head">
    <div>
      <h2>Fields <span class="count-badge">{{len .SchemaFields}}</span></h2>
      <p>Fields define the shape of every record in this object.</p>
    </div>
  </header>
  <div class="card-body">
    {{if .SchemaFields}}
    <div class="table-wrap">
      <table class="table data-table">
        <thead>
          <tr><th>Field</th><th>Type</th><th>Options</th><th>Required</th><th></th></tr>
        </thead>
        <tbody>
          {{range .SchemaFields}}
          <tr>
            <td><strong>{{.Name}}</strong><br><code>{{.FieldKey}}</code></td>
            <td><span class="badge badge-ghost">{{.FieldType}}</span></td>
            <td>{{if .Options}}{{range $i, $option := .Options}}{{if $i}}, {{end}}{{$option}}{{end}}{{else}}<span class="muted">—</span>{{end}}</td>
            <td>{{if .Required}}<span class="badge badge-warning">Required</span>{{else}}<span class="muted">Optional</span>{{end}}</td>
            <td class="cell-action">
              <button class="btn btn-ghost btn-xs" onclick="toggleEditField('{{.ID}}')">Edit</button>
              <form method="post" action="/ext/custom-objects/objects/{{$.Object.ID}}/fields/{{.ID}}/delete" style="display: inline;">
                <input type="hidden" name="csrf_token" value="{{$.CSRFToken}}">
                <button class="btn btn-ghost btn-xs" type="submit">Delete</button>
              </form>
              <form method="post" action="/ext/custom-objects/objects/{{$.Object.ID}}/fields/{{.ID}}/move" style="display: inline;">
                <input type="hidden" name="csrf_token" value="{{$.CSRFToken}}">
                <input type="hidden" name="direction" value="up">
                <button class="btn btn-ghost btn-xs" type="submit" {{if eq $.FirstFieldID .ID}}disabled{{end}}>↑</button>
              </form>
              <form method="post" action="/ext/custom-objects/objects/{{$.Object.ID}}/fields/{{.ID}}/move" style="display: inline;">
                <input type="hidden" name="csrf_token" value="{{$.CSRFToken}}">
                <input type="hidden" name="direction" value="down">
                <button class="btn btn-ghost btn-xs" type="submit" {{if eq $.LastFieldID .ID}}disabled{{end}}>↓</button>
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

    <!-- Edit Field Forms (hidden by default) -->
    {{range .SchemaFields}}
    <div id="edit-field-{{.ID}}" class="card bg-base-200 mt-4" style="display: none;">
      <div class="card-body">
        <h3>Edit field: {{.Name}}</h3>
        <form method="post" action="/ext/custom-objects/objects/{{$.Object.ID}}/fields/{{.ID}}/update">
          <input type="hidden" name="csrf_token" value="{{$.CSRFToken}}">
          <div class="form-grid">
            <div class="field">
              <label for="edit-field-name-{{.ID}}">Name</label>
              <input class="input w-full" id="edit-field-name-{{.ID}}" name="name" type="text" value="{{.Name}}" maxlength="120" required>
            </div>
            {{if eq .FieldType "select"}}
            <div class="field field-span-2">
              <label for="edit-field-options-{{.ID}}">Options</label>
              <input class="input w-full" id="edit-field-options-{{.ID}}" name="options" type="text" value="{{range $i, $option := .Options}}{{if $i}}, {{end}}{{$option}}{{end}}" placeholder="Low, Medium, High">
              <span class="field-hint">Comma-separated options.</span>
            </div>
            {{end}}
            <div class="field">
              <label class="label cursor-pointer">
                <span>Required</span>
                <input class="checkbox checkbox-primary" name="required" type="checkbox" value="1"{{if .Required}} checked{{end}}>
              </label>
            </div>
            <div class="field field-span-2">
              <label for="edit-field-read-roles-{{.ID}}">Read roles</label>
              <input class="input w-full" id="edit-field-read-roles-{{.ID}}" name="read_roles" type="text" value="{{joinRoles .ReadRoles}}" placeholder="admin, owner (comma-separated)">
              <span class="field-hint">Leave empty to allow all roles.</span>
            </div>
            <div class="field field-span-2">
              <label for="edit-field-write-roles-{{.ID}}">Write roles</label>
              <input class="input w-full" id="edit-field-write-roles-{{.ID}}" name="write_roles" type="text" value="{{joinRoles .WriteRoles}}" placeholder="admin, owner (comma-separated)">
              <span class="field-hint">Leave empty to allow all roles.</span>
            </div>
          </div>
          <div class="form-actions">
            <button class="btn btn-primary" type="submit">Save changes</button>
            <button type="button" class="btn btn-ghost" onclick="toggleEditField('{{.ID}}')">Cancel</button>
          </div>
        </form>
      </div>
    </div>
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
        <div class="field field-span-2">
          <label for="field-read-roles">Read roles</label>
          <input class="input w-full" id="field-read-roles" name="read_roles" type="text" value="{{joinRoles .FieldForm.ReadRoles}}" placeholder="admin, owner (comma-separated)">
          <span class="field-hint">Comma-separated role names that may read this field. Empty means all roles.</span>
        </div>
        <div class="field field-span-2">
          <label for="field-write-roles">Write roles</label>
          <input class="input w-full" id="field-write-roles" name="write_roles" type="text" value="{{joinRoles .FieldForm.WriteRoles}}" placeholder="admin, owner (comma-separated)">
          <span class="field-hint">Comma-separated role names that may write this field. Empty means all roles.</span>
        </div>
      </div>
      <div class="form-actions">
        <button class="btn btn-secondary" type="submit">Add field</button>
      </div>
    </form>
  </div>
</section>

{{end}}

<section class="card bg-base-100 shadow-sm">
  <header class="card-head">
    <div>
      <h2>Records <span class="count-badge">{{.TotalRecords}}</span></h2>
      <p>Stored values for {{.Object.Name}}</p>
    </div>
  </header>
  <div class="card-body">
    {{if .Fields}}
    <div class="mb-4 flex flex-wrap items-center gap-2 justify-between">
      <form method="get" class="flex items-center gap-2">
        <input type="hidden" name="page" value="1">
        {{if .BoardMode}}<input type="hidden" name="view" value="board">{{end}}
        {{if .GroupBy}}<input type="hidden" name="group_by" value="{{.GroupBy}}">{{end}}
        <div class="form-control w-full max-w-xs">
          <input class="input input-bordered" type="search" name="q" placeholder="Search records…" value="{{.SearchQuery}}">
        </div>
        <button class="btn btn-ghost btn-sm" type="submit">Search</button>
        {{if .SearchQuery}}<a class="btn btn-ghost btn-sm" href="/ext/custom-objects/objects/{{.Object.ID}}{{if .BoardMode}}?view=board{{if .GroupBy}}&amp;group_by={{.GroupBy}}{{end}}{{end}}">Clear</a>{{end}}
      </form>
      <div class="flex items-center gap-2">
        <a class="btn btn-sm {{if not .BoardMode}}btn-primary{{else}}btn-ghost{{end}}" href="/ext/custom-objects/objects/{{.Object.ID}}?q={{.SearchQuery}}">Table</a>
        {{if .GroupByOptions}}
        <form method="get" class="flex items-center gap-2">
          <input type="hidden" name="view" value="board">
          <input type="hidden" name="q" value="{{.SearchQuery}}">
          <select class="select select-bordered select-sm" name="group_by">
            {{range .GroupByOptions}}<option value="{{.FieldKey}}" {{if eq $.GroupBy .FieldKey}}selected{{end}}>{{.Name}}</option>{{end}}
          </select>
          <button class="btn btn-sm {{if .BoardMode}}btn-primary{{else}}btn-ghost{{end}}" type="submit">Board</button>
        </form>
        {{end}}
      </div>
    </div>

    {{if .BoardMode}}
      {{if .BoardGroups}}
      <div class="grid gap-4 md:grid-cols-2 xl:grid-cols-4">
        {{range .BoardGroups}}
        <section class="rounded-box border border-base-300 bg-base-200/40 p-3">
          <div class="flex items-center justify-between mb-2">
            <h4 class="font-semibold text-sm">{{.Label}}</h4>
            <span class="badge badge-neutral badge-sm">{{.Count}}</span>
          </div>
          <div class="space-y-2">
            {{range .Rows}}
            <a class="card bg-base-100 shadow-sm block" href="/ext/custom-objects/objects/{{$.Object.ID}}/records/{{.ID}}">
              <div class="card-body p-3">
                <div class="font-medium text-sm">{{.Title}}</div>
                <div class="text-xs text-base-content/60">{{.CreatedAt}}</div>
              </div>
            </a>
            {{end}}
            {{if not .Rows}}<p class="text-xs text-base-content/50">No records</p>{{end}}
          </div>
        </section>
        {{end}}
      </div>
      {{else}}
      <p class="muted">No board groups available. Add a select/checkbox field.</p>
      {{end}}
    {{else if .RecordRows}}
    <div class="table-wrap">
      <table class="table data-table">
        <thead>
          <tr>
            {{range .Fields}}<th>{{.Name}}</th>{{end}}
            <th>Created</th>
            <th>Updated</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {{range .RecordRows}}
          <tr>
            {{range .Cells}}<td>{{if .Value}}{{.Value}}{{else}}<span class="muted">—</span>{{end}}</td>{{end}}
            <td>{{.CreatedAt}}</td>
            <td>{{if .UpdatedAt}}{{.UpdatedAt}}{{else}}<span class="muted">—</span>{{end}}</td>
            <td class="cell-action">
              <a class="btn btn-ghost btn-xs" href="/ext/custom-objects/objects/{{$.Object.ID}}/records/{{.ID}}">View</a>
              <form method="post" action="/ext/custom-objects/objects/{{$.Object.ID}}/records/{{.ID}}/delete" style="display: inline;">
                <input type="hidden" name="csrf_token" value="{{$.CSRFToken}}">
                <button class="btn btn-ghost btn-xs" type="submit">Delete</button>
              </form>
            </td>
          </tr>
          {{end}}
        </tbody>
      </table>
    </div>

    <!-- Pagination -->
    {{if gt .TotalPages 1}}
    <div class="flex justify-center gap-2 mt-4">
      {{if gt .Page 1}}
      <a class="btn btn-ghost btn-sm" href="/ext/custom-objects/objects/{{.Object.ID}}?q={{.SearchQuery}}&page={{.PrevPage}}">← Prev</a>
      {{end}}
      <span class="btn btn-disabled btn-sm">{{.Page}} / {{.TotalPages}}</span>
      {{if lt .Page .TotalPages}}
      <a class="btn btn-ghost btn-sm" href="/ext/custom-objects/objects/{{.Object.ID}}?q={{.SearchQuery}}&page={{.NextPage}}">Next →</a>
      {{end}}
    </div>
    {{end}}
    {{else}}
    {{if .SearchQuery}}<p class="muted">No records match “{{.SearchQuery}}”.</p>{{else}}<p class="muted">No records yet. Add the first record below.</p>{{end}}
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

{{if .CanManageSchema}}
<script>
function toggleEditObject() {
  const form = document.getElementById('edit-object-form');
  form.style.display = form.style.display === 'none' ? 'block' : 'none';
}
function toggleEditField(fieldID) {
  const form = document.getElementById('edit-field-' + fieldID);
  form.style.display = form.style.display === 'none' ? 'block' : 'none';
}
</script>
{{end}}
{{end}}

{{define "record_detail"}}
<nav class="breadcrumb" aria-label="Breadcrumb">
  <a href="/ext/custom-objects/">&larr; Custom objects</a>
  <span class="breadcrumb-sep">/</span>
  <a href="/ext/custom-objects/objects/{{.Object.ID}}">{{.Object.Name}}</a>
  <span class="breadcrumb-sep">/</span>
  <span>Record</span>
</nav>

<div class="page-head">
  <div>
    <p class="eyebrow">Record</p>
    <h1>{{.Object.Name}}</h1>
    <p class="page-sub">Record ID: <code>{{.Record.ID}}</code></p>
  </div>
  <div class="page-actions">
    {{if .CanWrite}}<a class="btn btn-primary btn-sm" href="/ext/custom-objects/objects/{{.Object.ID}}/records/{{.Record.ID}}/edit">Edit record</a>{{end}}
    <a class="btn btn-ghost btn-sm" href="/ext/custom-objects/objects/{{.Object.ID}}">Back to object</a>
  </div>
</div>

<section class="card bg-base-100 shadow-sm">
  <div class="card-body">
    {{if .Fields}}
    <dl class="grid grid-cols-1 md:grid-cols-2 gap-4">
      {{range .Fields}}
      <div>
        <dt class="text-sm font-medium text-base-content/70">{{.Name}}</dt>
        <dd class="mt-1 font-mono text-base-content">{{$val := index $.Values .FieldKey}}{{if $val}}{{$val}}{{else}}<span class="muted">—</span>{{end}}</dd>
      </div>
      {{end}}
      <div>
        <dt class="text-sm font-medium text-base-content/70">Created</dt>
        <dd class="mt-1 font-mono text-base-content">{{.Record.CreatedAt.UTC.Format "2006-01-02 15:04"}}</dd>
      </div>
      <div>
        <dt class="text-sm font-medium text-base-content/70">Updated</dt>
        <dd class="mt-1 font-mono text-base-content">{{.Record.UpdatedAt.UTC.Format "2006-01-02 15:04"}}</dd>
      </div>
    </dl>
    {{else}}
    <p class="muted">No fields defined for this object.</p>
    {{end}}
  </div>
</section>
{{end}}

{{define "record_edit"}}
<nav class="breadcrumb" aria-label="Breadcrumb">
  <a href="/ext/custom-objects/">&larr; Custom objects</a>
  <span class="breadcrumb-sep">/</span>
  <a href="/ext/custom-objects/objects/{{.Object.ID}}">{{.Object.Name}}</a>
  <span class="breadcrumb-sep">/</span>
  <span>Edit record</span>
</nav>

<div class="page-head">
  <div>
    <p class="eyebrow">Edit record</p>
    <h1>{{.Object.Name}}</h1>
  </div>
  <div class="page-actions">
    <a class="btn btn-ghost btn-sm" href="/ext/custom-objects/objects/{{.Object.ID}}/records/{{.Record.ID}}">Cancel</a>
  </div>
</div>

{{if .FieldError}}
<div class="alert alert-error" role="alert"><span>{{.FieldError}}</span></div>
{{end}}

<section class="card bg-base-100 shadow-sm">
  <div class="card-body">
    <form method="post" action="/ext/custom-objects/objects/{{.Object.ID}}/records/{{.Record.ID}}/update">
      <input type="hidden" name="csrf_token" value="{{.CSRFToken}}">
      <div class="form-grid">
        {{range .FieldInputs}}
        {{$field := .}}
        <div class="field{{if .Error}} has-error{{end}}">
          <label for="edit-record-{{.Field.FieldKey}}">{{.Field.Name}}{{if .Field.Required}} <span class="required">*</span>{{end}}</label>
          {{if eq .Field.FieldType "text"}}
          <input class="input w-full" id="edit-record-{{.Field.FieldKey}}" name="{{.Field.FieldKey}}" type="text" value="{{.Value}}" maxlength="1000"{{if .Field.Required}} required{{end}}>
          {{else if eq .Field.FieldType "number"}}
          <input class="input w-full" id="edit-record-{{.Field.FieldKey}}" name="{{.Field.FieldKey}}" type="number" step="any" value="{{.Value}}"{{if .Field.Required}} required{{end}}>
          {{else if eq .Field.FieldType "date"}}
          <input class="input w-full" id="edit-record-{{.Field.FieldKey}}" name="{{.Field.FieldKey}}" type="date" value="{{.Value}}"{{if .Field.Required}} required{{end}}>
          {{else if eq .Field.FieldType "checkbox"}}
          <input type="hidden" name="{{.Field.FieldKey}}" value="0">
          <input class="checkbox checkbox-primary" id="edit-record-{{.Field.FieldKey}}" name="{{.Field.FieldKey}}" type="checkbox" value="1"{{if .Checked}} checked{{end}}>
          {{else if eq .Field.FieldType "select"}}
          <select class="select w-full" id="edit-record-{{.Field.FieldKey}}" name="{{.Field.FieldKey}}"{{if .Field.Required}} required{{end}}>
            <option value="">Choose…</option>
            {{range .Field.Options}}<option value="{{.}}"{{if eq . $field.Value}} selected{{end}}>{{.}}</option>{{end}}
          </select>
          {{end}}
          {{if .Error}}<span class="field-error">{{.Error}}</span>{{end}}
        </div>
        {{end}}
      </div>
      <div class="form-actions">
        <button class="btn btn-primary" type="submit">Save changes</button>
      </div>
    </form>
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

// joinRoles joins a role list for template rendering.
func joinRoles(roles []string) string {
	return strings.Join(roles, ",")
}
