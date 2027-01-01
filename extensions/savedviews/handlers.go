package savedviews

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"html/template"
	"net/http"
	"net/url"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"

	"github.com/driver005/manja/pkg/extension"
)

const (
	resultLimit = 100
	fetchLimit  = 500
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
		{Value: "oldest", Label: "Oldest first"},
		{Value: "name", Label: "Name A–Z"},
		{Value: "amount_desc", Label: "Amount high to low"},
		{Value: "amount_asc", Label: "Amount low to high"},
		{Value: "close_date_asc", Label: "Close date soonest"},
		{Value: "close_date_desc", Label: "Close date latest"},
		{Value: "stage", Label: "Stage name"},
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
	View           View
	SortLabel      string
	FiltersSummary string
	Owned          bool
}

type viewGroup struct {
	Entity string
	Label  string
	Items  []viewItem
}

type viewFormData struct {
	CSRF           string
	Heading        string
	Action         string
	SubmitLabel    string
	View           View
	Menu           []entitySortMenu
	CompanyVisible bool
	PersonVisible  bool
	OppVisible     bool
}

type indexData struct {
	CSRF   string
	Groups []viewGroup
	Menu   []entitySortMenu
	Form   viewFormData
}

type editData struct {
	Form viewFormData
}

type recordRow struct {
	ID       string
	Title    string
	Subtitle string
	URL      string
}

type runData struct {
	View         View
	EntityLabel  string
	SortLabel    string
	GroupBy      string
	FilterLabels []string
	Rows         []recordRow
	Total        int
	Truncated    bool
}

var pagesTemplate = template.Must(template.New("saved-views").Parse(`
{{define "viewForm"}}
<section class="card bg-base-100 shadow-sm">
  <div class="card-body">
    <h2 class="card-title">{{.Heading}}</h2>
    <form method="post" action="{{.Action}}" class="grid gap-4">
      <input type="hidden" name="csrf_token" value="{{.CSRF}}">
      <label class="form-control">
        <span class="label-text">Name</span>
        <input class="input w-full" type="text" name="name" maxlength="120" value="{{.View.Name}}" required>
      </label>
      <label class="form-control">
        <span class="label-text">Record type</span>
        <select class="select w-full" name="entity_type">
          <option value="company"{{if eq .View.EntityType "company"}} selected{{end}}>Companies</option>
          <option value="person"{{if eq .View.EntityType "person"}} selected{{end}}>People</option>
          <option value="opportunity"{{if eq .View.EntityType "opportunity"}} selected{{end}}>Opportunities</option>
        </select>
      </label>
      <label class="form-control">
        <span class="label-text">Search</span>
        <input class="input w-full" type="search" name="search" maxlength="300" value="{{.View.Search}}" placeholder="Optional search text">
      </label>
      <label class="form-control">
        <span class="label-text">Sort</span>
        <select class="select w-full" name="sort">
          {{range .Menu}}
          <optgroup label="{{.Label}}" data-entity="{{.Entity}}">
            {{range .Options}}
            <option value="{{.Value}}"{{if eq .Value $.View.Sort}} selected{{end}}>{{.Label}}</option>
            {{end}}
          </optgroup>
          {{end}}
        </select>
      </label>
      <label class="form-control">
        <span class="label-text">Group by (optional)</span>
        <input class="input w-full" type="text" name="group_by" value="{{.View.Filters.GroupBy}}" placeholder="e.g. industry, country, stage">
      </label>

      <fieldset class="grid gap-3">
        <legend class="label-text">Filters (optional)</legend>
        <div class="grid gap-2" data-entity-fields="company"{{if not .CompanyVisible}} hidden{{end}}>
          <h3 class="font-semibold">Company filters</h3>
          <div class="grid grid-cols-2 gap-2">
            <label class="form-control">
              <span class="label-text">Industry</span>
              <input class="input input-sm w-full" type="text" name="company_industry" maxlength="200" value="{{.View.Filters.Industry}}">
            </label>
            <label class="form-control">
              <span class="label-text">City</span>
              <input class="input input-sm w-full" type="text" name="company_city" maxlength="200" value="{{.View.Filters.City}}">
            </label>
            <label class="form-control">
              <span class="label-text">Country</span>
              <input class="input input-sm w-full" type="text" name="company_country" maxlength="200" value="{{.View.Filters.Country}}">
            </label>
            <label class="form-control">
              <span class="label-text">Min employees</span>
              <input class="input input-sm w-full" type="number" min="0" name="company_min_employees" value="{{.View.Filters.MinEmployeesValue}}">
            </label>
            <label class="form-control">
              <span class="label-text">Max employees</span>
              <input class="input input-sm w-full" type="number" min="0" name="company_max_employees" value="{{.View.Filters.MaxEmployeesValue}}">
            </label>
            <label class="form-control">
              <span class="label-text">Has open opportunities</span>
              <select class="select select-sm w-full" name="company_has_open_opportunities">
                <option value=""{{if eq .View.Filters.HasOpenOpportunitiesValue ""}} selected{{end}}>Any</option>
                <option value="yes"{{if eq .View.Filters.HasOpenOpportunitiesValue "yes"}} selected{{end}}>Yes</option>
                <option value="no"{{if eq .View.Filters.HasOpenOpportunitiesValue "no"}} selected{{end}}>No</option>
              </select>
            </label>
          </div>
        </div>
        <div class="grid gap-2" data-entity-fields="person"{{if not .PersonVisible}} hidden{{end}}>
          <h3 class="font-semibold">Person filters</h3>
          <div class="grid grid-cols-2 gap-2">
            <label class="form-control">
              <span class="label-text">Company ID</span>
              <input class="input input-sm w-full" type="text" name="person_company_id" maxlength="100" value="{{.View.Filters.CompanyID}}">
            </label>
            <label class="form-control">
              <span class="label-text">Job title</span>
              <input class="input input-sm w-full" type="text" name="person_job_title" maxlength="200" value="{{.View.Filters.JobTitle}}">
            </label>
            <label class="form-control">
              <span class="label-text">City</span>
              <input class="input input-sm w-full" type="text" name="person_city" maxlength="200" value="{{.View.Filters.City}}">
            </label>
            <label class="form-control">
              <span class="label-text">Country</span>
              <input class="input input-sm w-full" type="text" name="person_country" maxlength="200" value="{{.View.Filters.Country}}">
            </label>
          </div>
        </div>
        <div class="grid gap-2" data-entity-fields="opportunity"{{if not .OppVisible}} hidden{{end}}>
          <h3 class="font-semibold">Opportunity filters</h3>
          <div class="grid grid-cols-2 gap-2">
            <label class="form-control">
              <span class="label-text">Stage ID</span>
              <input class="input input-sm w-full" type="text" name="opportunity_stage_id" maxlength="100" value="{{.View.Filters.StageID}}">
            </label>
            <label class="form-control">
              <span class="label-text">Stage name</span>
              <input class="input input-sm w-full" type="text" name="opportunity_stage_name" maxlength="200" value="{{.View.Filters.StageName}}">
            </label>
            <label class="form-control">
              <span class="label-text">Owner ID</span>
              <input class="input input-sm w-full" type="text" name="opportunity_owner_id" maxlength="100" value="{{.View.Filters.OwnerID}}">
            </label>
            <label class="form-control">
              <span class="label-text">Company ID</span>
              <input class="input input-sm w-full" type="text" name="opportunity_company_id" maxlength="100" value="{{.View.Filters.CompanyID}}">
            </label>
            <label class="form-control">
              <span class="label-text">Close date from</span>
              <input class="input input-sm w-full" type="date" name="opportunity_close_date_from" value="{{.View.Filters.CloseDateFrom}}">
            </label>
            <label class="form-control">
              <span class="label-text">Close date to</span>
              <input class="input input-sm w-full" type="date" name="opportunity_close_date_to" value="{{.View.Filters.CloseDateTo}}">
            </label>
            <label class="form-control">
              <span class="label-text">Min amount</span>
              <input class="input input-sm w-full" type="number" min="0" step="any" name="opportunity_min_amount" value="{{.View.Filters.MinAmountValue}}">
            </label>
            <label class="form-control">
              <span class="label-text">Max amount</span>
              <input class="input input-sm w-full" type="number" min="0" step="any" name="opportunity_max_amount" value="{{.View.Filters.MaxAmountValue}}">
            </label>
            <label class="form-control">
              <span class="label-text">Status</span>
              <select class="select select-sm w-full" name="opportunity_status">
                <option value=""{{if eq .View.Filters.Status ""}} selected{{end}}>Any</option>
                <option value="open"{{if eq .View.Filters.Status "open"}} selected{{end}}>Open</option>
                <option value="won"{{if eq .View.Filters.Status "won"}} selected{{end}}>Won</option>
                <option value="lost"{{if eq .View.Filters.Status "lost"}} selected{{end}}>Lost</option>
              </select>
            </label>
          </div>
        </div>
      </fieldset>

      <label class="label cursor-pointer">
        <input class="checkbox checkbox-primary" type="checkbox" name="shared" value="true"{{if .View.Shared}} checked{{end}}>
        <span class="label-text">Share with workspace</span>
      </label>
      <div>
        <button class="btn btn-primary" type="submit">{{.SubmitLabel}}</button>
      </div>
    </form>
  </div>
</section>
<script>
(function () {
  var select = document.querySelector('select[name="entity_type"]');
  if (!select) { return; }
  var sort = document.querySelector('select[name="sort"]');
  function syncSort() {
    if (!sort) { return; }
    var options = sort.querySelectorAll('option');
    var firstEnabled = null;
    for (var i = 0; i < options.length; i++) {
      var group = options[i].parentElement;
      var match = !group || group.getAttribute('data-entity') === select.value;
      options[i].disabled = !match;
      options[i].hidden = !match;
      if (match && !firstEnabled) { firstEnabled = options[i]; }
    }
    if (!sort.selectedOptions.length || sort.selectedOptions[0].disabled) {
      if (firstEnabled) { sort.value = firstEnabled.value; }
    }
  }
  function sync() {
    var groups = document.querySelectorAll('[data-entity-fields]');
    for (var i = 0; i < groups.length; i++) {
      groups[i].hidden = groups[i].getAttribute('data-entity-fields') !== select.value;
    }
    syncSort();
  }
  select.addEventListener('change', sync);
  sync();
})();
</script>
{{end}}

{{define "index"}}
<div class="stack">
  {{template "viewForm" .Form}}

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
              <th>Filters</th>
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
              <td>{{.FiltersSummary}}</td>
              <td>{{.SortLabel}}</td>
              <td>{{if .View.Shared}}<span class="badge badge-primary badge-sm">Shared</span>{{else}}<span class="badge badge-ghost badge-sm">Personal</span>{{end}}</td>
              <td>
                <a class="btn btn-primary btn-sm" href="/ext/saved-views/run/{{.View.ID}}">Run</a>
                {{if .Owned}}
                <a class="btn btn-ghost btn-sm" href="/ext/saved-views/edit/{{.View.ID}}">Edit</a>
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

{{define "edit"}}
<nav class="breadcrumb" aria-label="Breadcrumb">
  <a class="btn btn-ghost btn-sm" href="/ext/saved-views">Back to saved views</a>
</nav>
{{template "viewForm" .Form}}
{{end}}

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
    {{if .FilterLabels}}
    <div>
      <strong>Filters:</strong>
      <ul class="list-disc pl-5">
        {{range .FilterLabels}}<li>{{.}}</li>{{end}}
      </ul>
    </div>
    {{else}}
    <p><strong>Filters:</strong> None</p>
    {{end}}
    {{if .Truncated}}<p class="muted">Showing first {{len .Rows}} of {{.Total}} matching records.</p>{{end}}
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
	body, err := executeTemplate(pagesTemplate, "index", indexData{
		CSRF:   info.CSRFToken,
		Groups: groupViews(views, info.UserID),
		Menu:   sortMenu,
		Form:   createFormData(info.CSRFToken),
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

func createFormData(csrf string) viewFormData {
	return viewFormData{
		CSRF:           csrf,
		Heading:        "Create saved view",
		Action:         "/ext/saved-views/create",
		SubmitLabel:    "Save view",
		View:           View{EntityType: "company", Sort: defaultSort["company"]},
		Menu:           sortMenu,
		CompanyVisible: true,
	}
}

func editFormData(csrf string, view View) viewFormData {
	return viewFormData{
		CSRF:           csrf,
		Heading:        "Edit saved view",
		Action:         "/ext/saved-views/update/" + url.PathEscape(view.ID),
		SubmitLabel:    "Update view",
		View:           view,
		Menu:           sortMenu,
		CompanyVisible: view.EntityType == "company",
		PersonVisible:  view.EntityType == "person",
		OppVisible:     view.EntityType == "opportunity",
	}
}

func (h *handler) edit(w http.ResponseWriter, r *http.Request) {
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
	if view.OwnerID == "" || view.OwnerID != info.UserID {
		http.Error(w, "Saved view not found", http.StatusNotFound)
		return
	}
	body, err := executeTemplate(pagesTemplate, "edit", editData{Form: editFormData(info.CSRFToken, view)})
	if err != nil {
		http.Error(w, "could not render saved view", http.StatusInternalServerError)
		return
	}
	page := extension.Page{
		Title:    "Edit saved view",
		Subtitle: "Update filters, sorting, and sharing.",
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
		Sort:   hostSort(view.EntityType, view.Sort),
		Limit:  fetchLimit,
	})
	if err != nil {
		http.Error(w, "could not run saved view", http.StatusInternalServerError)
		return
	}
	var openCompanyIDs map[string]bool
	if view.EntityType == "company" && view.Filters.HasOpenOpportunities != nil {
		openCompanyIDs, err = h.loadOpenCompanyIDs(r.Context(), info.WorkspaceID)
		if err != nil {
			http.Error(w, "could not run saved view", http.StatusInternalServerError)
			return
		}
	}
	filtered := make([]extension.Record, 0, len(records))
	for _, record := range records {
		if matchesFilters(view.EntityType, record, view.Filters, openCompanyIDs) {
			filtered = append(filtered, record)
		}
	}
	if needsPluginSort(view.EntityType, view.Sort) {
		sortRecords(view.EntityType, view.Sort, filtered)
	}
	total := len(filtered)
	if len(filtered) > resultLimit {
		filtered = filtered[:resultLimit]
	}
	prefix := recordPathPrefix(view.EntityType)
	rows := make([]recordRow, 0, len(filtered))
	for _, record := range filtered {
		rows = append(rows, recordRow{
			ID:       record.ID,
			Title:    record.Title,
			Subtitle: record.Subtitle,
			URL:      prefix + url.PathEscape(record.ID),
		})
	}
	body, err := executeTemplate(pagesTemplate, "run", runData{
		View:         view,
		EntityLabel:  entityLabel(view.EntityType),
		SortLabel:    sortLabel(view.EntityType, view.Sort),
		GroupBy:      view.Filters.GroupBy,
		FilterLabels: filterLabels(view.EntityType, view.Filters),
		Rows:         rows,
		Total:        total,
		Truncated:    total > len(rows),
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

func (h *handler) loadOpenCompanyIDs(ctx context.Context, workspaceID string) (map[string]bool, error) {
	opportunities, err := h.records.ListRecords(ctx, workspaceID, extension.RecordOpportunity, extension.RecordFilter{Limit: fetchLimit})
	if err != nil {
		return nil, err
	}
	ids := make(map[string]bool)
	for _, opportunity := range opportunities {
		if !matchesStatus(opportunity.Fields, "open") {
			continue
		}
		if companyID := fieldString(opportunity.Fields, "company_id"); companyID != "" {
			ids[companyID] = true
		}
	}
	return ids, nil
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

func (h *handler) update(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	if err := r.ParseForm(); err != nil {
		redirectFlash(w, r, "The form could not be read. Please try again.")
		return
	}
	id := strings.TrimSpace(r.PathValue("id"))
	if id == "" {
		id = strings.TrimSpace(r.PostFormValue("id"))
	}
	if id == "" {
		redirectFlash(w, r, "Saved view not found.")
		return
	}
	view, err := viewFromForm(r, info)
	if err != nil {
		redirectFlash(w, r, err.Error())
		return
	}
	updated, err := h.repo.UpdateOwned(r.Context(), info.WorkspaceID, info.UserID, id, view)
	if errors.Is(err, ErrDuplicateName) {
		redirectFlash(w, r, "A saved view with that name already exists.")
		return
	}
	if err != nil {
		http.Error(w, "could not update saved view", http.StatusInternalServerError)
		return
	}
	if !updated {
		redirectFlash(w, r, "Saved view not found.")
		return
	}
	redirectFlash(w, r, "Saved view updated.")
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
	filters, err := filtersFromForm(r, entityType)
	if err != nil {
		return View{}, err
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
		Filters:     filters,
	}, nil
}

func filtersFromForm(r *http.Request, entityType string) (Filters, error) {
	filters := Filters{}
	switch entityType {
	case "company":
		filters.Industry = firstFormValue(r, "company_industry", "industry")
		filters.City = firstFormValue(r, "company_city", "city")
		filters.Country = firstFormValue(r, "company_country", "country")
		minRaw := firstFormValue(r, "company_min_employees", "min_employees")
		if minRaw != "" {
			value, err := strconv.Atoi(minRaw)
			if err != nil {
				return Filters{}, errors.New("Minimum employees must be a whole number.")
			}
			filters.MinEmployees = &value
		}
		maxRaw := firstFormValue(r, "company_max_employees", "max_employees")
		if maxRaw != "" {
			value, err := strconv.Atoi(maxRaw)
			if err != nil {
				return Filters{}, errors.New("Maximum employees must be a whole number.")
			}
			filters.MaxEmployees = &value
		}
		hasOpen := strings.ToLower(firstFormValue(r, "company_has_open_opportunities", "has_open_opportunities"))
		switch hasOpen {
		case "":
		case "yes", "true", "1", "on":
			value := true
			filters.HasOpenOpportunities = &value
		case "no", "false", "0":
			value := false
			filters.HasOpenOpportunities = &value
		default:
			return Filters{}, errors.New("Choose a valid option for has open opportunities.")
		}
	case "person":
		filters.CompanyID = firstFormValue(r, "person_company_id", "company_id")
		filters.JobTitle = firstFormValue(r, "person_job_title", "job_title")
		filters.City = firstFormValue(r, "person_city", "city")
		filters.Country = firstFormValue(r, "person_country", "country")
	case "opportunity":
		filters.StageID = firstFormValue(r, "opportunity_stage_id", "stage_id")
		filters.StageName = firstFormValue(r, "opportunity_stage_name", "stage_name")
		filters.OwnerID = firstFormValue(r, "opportunity_owner_id", "owner_id")
		filters.CompanyID = firstFormValue(r, "opportunity_company_id", "company_id")
		filters.CloseDateFrom = firstFormValue(r, "opportunity_close_date_from", "close_date_from")
		filters.CloseDateTo = firstFormValue(r, "opportunity_close_date_to", "close_date_to")
		minRaw := firstFormValue(r, "opportunity_min_amount", "min_amount")
		if minRaw != "" {
			value, err := strconv.ParseFloat(minRaw, 64)
			if err != nil {
				return Filters{}, errors.New("Minimum amount must be a number.")
			}
			filters.MinAmount = &value
		}
		maxRaw := firstFormValue(r, "opportunity_max_amount", "max_amount")
		if maxRaw != "" {
			value, err := strconv.ParseFloat(maxRaw, 64)
			if err != nil {
				return Filters{}, errors.New("Maximum amount must be a number.")
			}
			filters.MaxAmount = &value
		}
		filters.Status = strings.ToLower(firstFormValue(r, "opportunity_status", "status"))
	}
	filters.GroupBy = firstFormValue(r, "group_by")
	if err := ValidateViewFilters(entityType, filters); err != nil {
		return Filters{}, err
	}
	return filters, nil
}

// ValidateViewFilters validates structured filters for an entity type.
func ValidateViewFilters(entityType string, filters Filters) error {
	return validateFilters(entityType, filters)
}

func firstFormValue(r *http.Request, keys ...string) string {
	for _, key := range keys {
		if value := strings.TrimSpace(r.PostFormValue(key)); value != "" {
			return value
		}
	}
	return ""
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

func hostSort(entityType, value string) string {
	switch entityType {
	case "company":
		switch value {
		case "name_desc", "newest", "pipeline_desc":
			return value
		default:
			return ""
		}
	case "person":
		switch value {
		case "newest", "company":
			return value
		default:
			return ""
		}
	case "opportunity":
		return ""
	default:
		return ""
	}
}

func groupViews(views []View, userID string) []viewGroup {
	byEntity := make(map[string][]viewItem)
	for _, view := range views {
		if _, ok := entityLabels[view.EntityType]; !ok {
			continue
		}
		filterSummary := "None"
		if labels := filterLabels(view.EntityType, view.Filters); len(labels) > 0 {
			filterSummary = strings.Join(labels, ", ")
		}
		byEntity[view.EntityType] = append(byEntity[view.EntityType], viewItem{
			View:           view,
			SortLabel:      sortLabel(view.EntityType, view.Sort),
			FiltersSummary: filterSummary,
			Owned:          view.OwnerID != "" && view.OwnerID == userID,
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
