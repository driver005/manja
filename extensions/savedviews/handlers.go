package savedviews

import (
	"bytes"
	"errors"
	"fmt"
	"html/template"
	"net/http"
	"net/url"
	"strings"
	"time"
	"unicode/utf8"

	"github.com/driver005/manja/pkg/extension"
)

const (
	resultLimit = 100
	maxNameLen  = 120
	maxSearch   = 300
)

type handler struct {
	repo    Repository
	records extension.RecordService
	now     func() time.Time
}

type sortOption struct {
	Value string
	Label string
}

type entitySortMenu struct {
	Entity  string
	Label   string
	Options []sortOption
}

var sortMenu = []entitySortMenu{
	{Entity: "company", Label: "Companies", Options: []sortOption{
		{Value: "name_asc", Label: "Name A–Z"},
		{Value: "name_desc", Label: "Name Z–A"},
		{Value: "newest", Label: "Newest first"},
		{Value: "pipeline_desc", Label: "Highest pipeline"},
	}},
	{Entity: "person", Label: "People", Options: []sortOption{
		{Value: "name_asc", Label: "Name A–Z"},
		{Value: "newest", Label: "Newest first"},
		{Value: "company", Label: "Company A–Z"},
	}},
	{Entity: "opportunity", Label: "Opportunities", Options: []sortOption{
		{Value: "", Label: "Default order"},
		{Value: "newest", Label: "Newest first"},
	}},
}

var entityLabels = map[string]string{
	"company":     "Companies",
	"person":      "People",
	"opportunity": "Opportunities",
}

var defaultSort = map[string]string{
	"company":     "name_asc",
	"person":      "name_asc",
	"opportunity": "",
}

type viewItem struct {
	View      View
	SortLabel string
	Owned     bool
}

type viewGroup struct {
	Entity string
	Label  string
	Items  []viewItem
}

type indexData struct {
	CSRF   string
	Groups []viewGroup
	Menu   []entitySortMenu
}

type recordRow struct {
	ID       string
	Title    string
	Subtitle string
	URL      string
}

type runData struct {
	View        View
	EntityLabel string
	SortLabel   string
	Rows        []recordRow
}

var indexTemplate = template.Must(template.New("saved-views-index").Parse(`
{{define "index"}}
<div class="stack">
  <section class="card bg-base-100 shadow-sm">
    <div class="card-body">
      <h2 class="card-title">Create saved view</h2>
      <form method="post" action="/ext/saved-views/create" class="grid gap-4">
        <input type="hidden" name="csrf_token" value="{{.CSRF}}">
        <label class="form-control">
          <span class="label-text">Name</span>
          <input class="input w-full" type="text" name="name" maxlength="120" required>
        </label>
        <label class="form-control">
          <span class="label-text">Record type</span>
          <select class="select w-full" name="entity_type">
            <option value="company">Companies</option>
            <option value="person">People</option>
            <option value="opportunity">Opportunities</option>
          </select>
        </label>
        <label class="form-control">
          <span class="label-text">Search</span>
          <input class="input w-full" type="search" name="search" maxlength="300" placeholder="Optional search text">
        </label>
        <label class="form-control">
          <span class="label-text">Sort</span>
          <select class="select w-full" name="sort">
            {{range .Menu}}
            <optgroup label="{{.Label}}">
              {{range .Options}}
              <option value="{{.Value}}">{{.Label}}</option>
              {{end}}
            </optgroup>
            {{end}}
          </select>
        </label>
        <label class="label cursor-pointer">
          <input class="checkbox checkbox-primary" type="checkbox" name="shared" value="true">
          <span class="label-text">Share with workspace</span>
        </label>
        <div>
          <button class="btn btn-primary" type="submit">Save view</button>
        </div>
      </form>
    </div>
  </section>

  {{range .Groups}}
  <section class="card bg-base-100 shadow-sm">
    <div class="card-body">
      <h2 class="card-title">{{.Label}} <span class="badge badge-neutral">{{len .Items}}</span></h2>
      <div class="table-wrap">
        <table class="table">
          <thead>
            <tr>
              <th>View</th>
              <th>Search</th>
              <th>Sort</th>
              <th>Visibility</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {{range .Items}}
            <tr>
              <td><strong>{{.View.Name}}</strong></td>
              <td>{{if .View.Search}}{{.View.Search}}{{else}}<span class="muted">No search</span>{{end}}</td>
              <td>{{.SortLabel}}</td>
              <td>{{if .View.Shared}}<span class="badge badge-primary badge-sm">Shared</span>{{else}}<span class="badge badge-ghost badge-sm">Personal</span>{{end}}</td>
              <td>
                <a class="btn btn-primary btn-sm" href="/ext/saved-views/run/{{.View.ID}}">Run</a>
                {{if .Owned}}
                <form method="post" action="/ext/saved-views/delete">
                  <input type="hidden" name="csrf_token" value="{{$.CSRF}}">
                  <input type="hidden" name="id" value="{{.View.ID}}">
                  <button class="btn btn-ghost btn-sm text-error" type="submit">Delete</button>
                </form>
                {{end}}
              </td>
            </tr>
            {{end}}
          </tbody>
        </table>
      </div>
    </div>
  </section>
  {{end}}

  {{if not .Groups}}
  <section class="empty-state">
    <h2>No saved views yet</h2>
    <p>Create your first saved view above to keep a search and sort handy.</p>
  </section>
  {{end}}
</div>
{{end}}
`))

var runTemplate = template.Must(template.New("saved-views-run").Parse(`
{{define "run"}}
<nav class="breadcrumb" aria-label="Breadcrumb">
  <a class="btn btn-ghost btn-sm" href="/ext/saved-views">Back to saved views</a>
</nav>
<section class="card bg-base-100 shadow-sm">
  <div class="card-body">
    <div class="card-title">
      <h2>{{.View.Name}}</h2>
      <span class="badge badge-primary">{{.EntityLabel}}</span>
      {{if .View.Shared}}<span class="badge badge-info">Shared</span>{{else}}<span class="badge badge-ghost">Personal</span>{{end}}
    </div>
    <p><strong>Search:</strong> {{if .View.Search}}{{.View.Search}}{{else}}None{{end}}</p>
    <p><strong>Sort:</strong> {{.SortLabel}}</p>
  </div>
</section>
<section class="card bg-base-100 shadow-sm">
  {{if .Rows}}
  <div class="table-wrap">
    <table class="table">
      <thead>
        <tr>
          <th>Record</th>
          <th>Details</th>
        </tr>
      </thead>
      <tbody>
        {{range .Rows}}
        <tr>
          <td><a href="{{.URL}}">{{.Title}}</a></td>
          <td>{{if .Subtitle}}{{.Subtitle}}{{else}}<span class="muted">—</span>{{end}}</td>
        </tr>
        {{end}}
      </tbody>
    </table>
  </div>
  {{else}}
  <div class="empty-state">
    <h2>No matching records</h2>
    <p>Nothing matches this saved view’s filters yet.</p>
  </div>
  {{end}}
</section>
{{end}}
`))

func (h *handler) requestInfo(w http.ResponseWriter, r *http.Request) (extension.RequestInfo, bool) {
	info, ok := extension.RequestInfoFromContext(r.Context())
	if !ok || info.WorkspaceID == "" || info.UserID == "" {
		http.Error(w, "missing request context", http.StatusInternalServerError)
		return extension.RequestInfo{}, false
	}
	return info, true
}

func (h *handler) index(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	views, err := h.repo.ListForUser(r.Context(), info.WorkspaceID, info.UserID)
	if err != nil {
		http.Error(w, "could not load saved views", http.StatusInternalServerError)
		return
	}
	body, err := executeTemplate(indexTemplate, "index", indexData{
		CSRF:   info.CSRFToken,
		Groups: groupViews(views, info.UserID),
		Menu:   sortMenu,
	})
	if err != nil {
		http.Error(w, "could not render saved views", http.StatusInternalServerError)
		return
	}
	page := extension.Page{
		Title:    "Saved views",
		Subtitle: "Reusable filters for companies, people, and opportunities.",
		Body:     body,
	}
	if err := extension.RenderPage(w, r, page); err != nil {
		http.Error(w, "could not render page", http.StatusInternalServerError)
	}
}

func (h *handler) run(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	id := strings.TrimSpace(r.PathValue("id"))
	if id == "" {
		http.Error(w, "Saved view not found", http.StatusNotFound)
		return
	}
	view, err := h.repo.GetForUser(r.Context(), info.WorkspaceID, info.UserID, id)
	if errors.Is(err, ErrNotFound) {
		http.Error(w, "Saved view not found", http.StatusNotFound)
		return
	}
	if err != nil {
		http.Error(w, "could not load saved view", http.StatusInternalServerError)
		return
	}
	records, err := h.records.ListRecords(r.Context(), info.WorkspaceID, extension.RecordKind(view.EntityType), extension.RecordFilter{
		Search: view.Search,
		Sort:   view.Sort,
		Limit:  resultLimit,
	})
	if err != nil {
		http.Error(w, "could not run saved view", http.StatusInternalServerError)
		return
	}
	prefix := recordPathPrefix(view.EntityType)
	rows := make([]recordRow, 0, len(records))
	for _, record := range records {
		rows = append(rows, recordRow{
			ID:       record.ID,
			Title:    record.Title,
			Subtitle: record.Subtitle,
			URL:      prefix + url.PathEscape(record.ID),
		})
	}
	body, err := executeTemplate(runTemplate, "run", runData{
		View:        view,
		EntityLabel: entityLabel(view.EntityType),
		SortLabel:   sortLabel(view.EntityType, view.Sort),
		Rows:        rows,
	})
	if err != nil {
		http.Error(w, "could not render saved view", http.StatusInternalServerError)
		return
	}
	page := extension.Page{
		Title:    view.Name,
		Subtitle: entityLabel(view.EntityType) + " saved view",
		Body:     body,
	}
	if err := extension.RenderPage(w, r, page); err != nil {
		http.Error(w, "could not render page", http.StatusInternalServerError)
	}
}

func (h *handler) create(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	if err := r.ParseForm(); err != nil {
		redirectFlash(w, r, "The form could not be read. Please try again.")
		return
	}
	view, err := viewFromForm(r, info)
	if err != nil {
		redirectFlash(w, r, err.Error())
		return
	}
	existing, err := h.repo.ListForUser(r.Context(), info.WorkspaceID, info.UserID)
	if err != nil {
		http.Error(w, "could not check saved views", http.StatusInternalServerError)
		return
	}
	for _, candidate := range existing {
		if candidate.OwnerID == info.UserID && strings.EqualFold(strings.TrimSpace(candidate.Name), view.Name) {
			redirectFlash(w, r, "A saved view with that name already exists.")
			return
		}
	}
	if _, err := h.repo.Create(r.Context(), view); err != nil {
		if errors.Is(err, ErrDuplicateName) {
			redirectFlash(w, r, "A saved view with that name already exists.")
			return
		}
		http.Error(w, "could not create saved view", http.StatusInternalServerError)
		return
	}
	redirectFlash(w, r, "Saved view created.")
}

func (h *handler) delete(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	if err := r.ParseForm(); err != nil {
		redirectFlash(w, r, "The form could not be read. Please try again.")
		return
	}
	id := strings.TrimSpace(r.PostFormValue("id"))
	if id == "" {
		redirectFlash(w, r, "Choose a saved view to delete.")
		return
	}
	deleted, err := h.repo.DeleteOwned(r.Context(), info.WorkspaceID, info.UserID, id)
	if err != nil {
		http.Error(w, "could not delete saved view", http.StatusInternalServerError)
		return
	}
	if !deleted {
		redirectFlash(w, r, "Saved view not found.")
		return
	}
	redirectFlash(w, r, "Saved view deleted.")
}

func viewFromForm(r *http.Request, info extension.RequestInfo) (View, error) {
	name := strings.TrimSpace(r.PostFormValue("name"))
	if name == "" {
		return View{}, errors.New("Name is required.")
	}
	if utf8.RuneCountInString(name) > maxNameLen {
		return View{}, fmt.Errorf("Name must be %d characters or fewer.", maxNameLen)
	}
	entityType := strings.ToLower(strings.TrimSpace(r.PostFormValue("entity_type")))
	if _, ok := entityLabels[entityType]; !ok {
		return View{}, errors.New("Choose a valid record type.")
	}
	search := strings.TrimSpace(r.PostFormValue("search"))
	if utf8.RuneCountInString(search) > maxSearch {
		return View{}, fmt.Errorf("Search must be %d characters or fewer.", maxSearch)
	}
	sortValue := strings.TrimSpace(r.PostFormValue("sort"))
	if sortValue == "" {
		sortValue = defaultSort[entityType]
	}
	if !validSort(entityType, sortValue) {
		return View{}, errors.New("Choose a valid sort option for this record type.")
	}
	sharedValue := strings.ToLower(strings.TrimSpace(r.PostFormValue("shared")))
	shared := sharedValue == "true" || sharedValue == "on" || sharedValue == "1" || sharedValue == "yes"
	return View{
		WorkspaceID: info.WorkspaceID,
		OwnerID:     info.UserID,
		Name:        name,
		EntityType:  entityType,
		Search:      search,
		Sort:        sortValue,
		Shared:      shared,
	}, nil
}

func validSort(entityType, value string) bool {
	for _, menu := range sortMenu {
		if menu.Entity != entityType {
			continue
		}
		for _, option := range menu.Options {
			if option.Value == value {
				return true
			}
		}
		return false
	}
	return false
}

func groupViews(views []View, userID string) []viewGroup {
	byEntity := make(map[string][]viewItem)
	for _, view := range views {
		if _, ok := entityLabels[view.EntityType]; !ok {
			continue
		}
		byEntity[view.EntityType] = append(byEntity[view.EntityType], viewItem{
			View:      view,
			SortLabel: sortLabel(view.EntityType, view.Sort),
			Owned:     view.OwnerID != "" && view.OwnerID == userID,
		})
	}
	groups := make([]viewGroup, 0, len(byEntity))
	for _, menu := range sortMenu {
		items := byEntity[menu.Entity]
		if len(items) == 0 {
			continue
		}
		groups = append(groups, viewGroup{
			Entity: menu.Entity,
			Label:  entityLabels[menu.Entity],
			Items:  items,
		})
	}
	return groups
}

func entityLabel(entityType string) string {
	if label, ok := entityLabels[entityType]; ok {
		return label
	}
	return entityType
}

func sortLabel(entityType, value string) string {
	for _, menu := range sortMenu {
		if menu.Entity != entityType {
			continue
		}
		for _, option := range menu.Options {
			if option.Value == value {
				return option.Label
			}
		}
	}
	if value == "" {
		return "Default order"
	}
	return value
}

func recordPathPrefix(entityType string) string {
	switch entityType {
	case "company":
		return "/companies/"
	case "person":
		return "/people/"
	case "opportunity":
		return "/opportunities/"
	default:
		return "/"
	}
}

func executeTemplate(tmpl *template.Template, name string, data any) (template.HTML, error) {
	var buf bytes.Buffer
	if err := tmpl.ExecuteTemplate(&buf, name, data); err != nil {
		return "", err
	}
	return template.HTML(buf.String()), nil
}

func redirectFlash(w http.ResponseWriter, r *http.Request, message string) {
	http.Redirect(w, r, "/ext/saved-views?flash="+url.QueryEscape(message), http.StatusSeeOther)
}
