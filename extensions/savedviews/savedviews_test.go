package savedviews

import (
	"context"
	"errors"
	"fmt"
	"net/http"
	"net/http/httptest"
	"net/url"
	"sort"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"

	"github.com/driver005/manja/pkg/extension"
)

type fakeRepo struct {
	mu      sync.Mutex
	views   map[string]View
	nextID  int
	lastErr error
}

func newFakeRepo(views ...View) *fakeRepo {
	repo := &fakeRepo{views: make(map[string]View)}
	for _, view := range views {
		repo.views[view.ID] = view
	}
	return repo
}

func (f *fakeRepo) ListForUser(_ context.Context, workspaceID, userID string) ([]View, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.lastErr != nil {
		return nil, f.lastErr
	}
	result := make([]View, 0)
	for _, view := range f.views {
		if view.WorkspaceID == workspaceID && (view.Shared || view.OwnerID == userID) {
			result = append(result, view)
		}
	}
	sort.Slice(result, func(i, j int) bool {
		if result[i].EntityType != result[j].EntityType {
			return result[i].EntityType < result[j].EntityType
		}
		return strings.ToLower(result[i].Name) < strings.ToLower(result[j].Name)
	})
	return result, nil
}

func (f *fakeRepo) GetForUser(_ context.Context, workspaceID, userID, id string) (View, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.lastErr != nil {
		return View{}, f.lastErr
	}
	view, ok := f.views[id]
	if !ok || view.WorkspaceID != workspaceID || (!view.Shared && view.OwnerID != userID) {
		return View{}, ErrNotFound
	}
	return view, nil
}

func (f *fakeRepo) Create(_ context.Context, view View) (View, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.lastErr != nil {
		return View{}, f.lastErr
	}
	for _, existing := range f.views {
		if existing.WorkspaceID == view.WorkspaceID && existing.OwnerID == view.OwnerID &&
			strings.EqualFold(strings.TrimSpace(existing.Name), strings.TrimSpace(view.Name)) {
			return View{}, ErrDuplicateName
		}
	}
	f.nextID++
	if view.ID == "" {
		view.ID = fmt.Sprintf("view-%d", f.nextID)
	}
	if view.CreatedAt.IsZero() {
		view.CreatedAt = time.Unix(1700000000, 0).UTC()
	}
	view.UpdatedAt = view.CreatedAt
	f.views[view.ID] = view
	return view, nil
}

func (f *fakeRepo) UpdateOwned(_ context.Context, workspaceID, userID, id string, view View) (bool, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.lastErr != nil {
		return false, f.lastErr
	}
	existing, ok := f.views[id]
	if !ok || existing.WorkspaceID != workspaceID || existing.OwnerID != userID {
		return false, nil
	}
	for otherID, other := range f.views {
		if otherID == id {
			continue
		}
		if other.WorkspaceID == workspaceID && other.OwnerID == view.OwnerID &&
			strings.EqualFold(strings.TrimSpace(other.Name), strings.TrimSpace(view.Name)) {
			return false, ErrDuplicateName
		}
	}
	view.ID = id
	view.WorkspaceID = existing.WorkspaceID
	view.OwnerID = existing.OwnerID
	view.CreatedAt = existing.CreatedAt
	view.UpdatedAt = existing.CreatedAt.Add(time.Hour)
	f.views[id] = view
	return true, nil
}

func (f *fakeRepo) DeleteOwned(_ context.Context, workspaceID, userID, id string) (bool, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.lastErr != nil {
		return false, f.lastErr
	}
	view, ok := f.views[id]
	if !ok || view.WorkspaceID != workspaceID || view.OwnerID != userID {
		return false, nil
	}
	delete(f.views, id)
	return true, nil
}

func (f *fakeRepo) count() int {
	f.mu.Lock()
	defer f.mu.Unlock()
	return len(f.views)
}

type fakeRecords struct {
	byKind       map[extension.RecordKind][]extension.Record
	err          error
	gotWorkspace string
	gotKind      extension.RecordKind
	gotFilter    extension.RecordFilter
}

func (f *fakeRecords) ListRecords(_ context.Context, workspaceID string, kind extension.RecordKind, filter extension.RecordFilter) ([]extension.Record, error) {
	f.gotWorkspace = workspaceID
	f.gotKind = kind
	f.gotFilter = filter
	if f.err != nil {
		return nil, f.err
	}
	return f.byKind[kind], nil
}

func (f *fakeRecords) ListRecordsPaginated(_ context.Context, workspaceID string, kind extension.RecordKind, filter extension.RecordFilter) ([]extension.Record, int, error) {
	f.gotWorkspace = workspaceID
	f.gotKind = kind
	f.gotFilter = filter
	if f.err != nil {
		return nil, 0, f.err
	}
	records := f.byKind[kind]
	return records, len(records), nil
}

func (f *fakeRecords) GetRecord(context.Context, string, extension.RecordKind, string) (extension.Record, error) {
	return extension.Record{}, errors.New("not implemented")
}

func (f *fakeRecords) AddRecordNoteOnce(context.Context, string, string, extension.RecordKind, string, string, string) error {
	return errors.New("not implemented")
}

func (f *fakeRecords) CreateTask(context.Context, string, string, extension.TaskInput) (string, error) {
	return "", errors.New("not implemented")
}

type stubRow struct{}

func (stubRow) Scan(...any) error { return errors.New("not implemented") }

type stubStorage struct{}

func (stubStorage) Exec(context.Context, string, ...any) (pgconn.CommandTag, error) {
	return pgconn.CommandTag{}, nil
}

func (stubStorage) Query(context.Context, string, ...any) (pgx.Rows, error) {
	return nil, nil
}

func (stubStorage) QueryRow(context.Context, string, ...any) pgx.Row {
	return stubRow{}
}

type testRenderer struct {
	page   extension.Page
	called bool
}

func (r *testRenderer) RenderExtensionPage(w http.ResponseWriter, _ *http.Request, page extension.Page) error {
	r.called = true
	r.page = page
	w.WriteHeader(http.StatusOK)
	_, err := w.Write([]byte(page.Body))
	return err
}

func newRequest(method, target string, info extension.RequestInfo, renderer *testRenderer) *http.Request {
	req := httptest.NewRequest(method, target, nil)
	ctx := extension.WithRequestInfo(req.Context(), info)
	if renderer != nil {
		ctx = extension.WithPageRenderer(ctx, renderer)
	}
	return req.WithContext(ctx)
}

func TestDescriptorAndRegistration(t *testing.T) {
	desc := New().Descriptor()
	if desc.ID != "saved-views" || desc.Name != "Saved views" || desc.Version != "1.0.0" || desc.DefaultEnabled {
		t.Fatalf("unexpected descriptor: %+v", desc)
	}
	if desc.Description == "" {
		t.Fatalf("descriptor missing description")
	}

	registry, err := extension.NewRegistry([]extension.Extension{New()}, extension.Deps{
		Storage: stubStorage{},
		Records: &fakeRecords{},
		Now:     time.Now,
	})
	if err != nil {
		t.Fatalf("NewRegistry: %v", err)
	}
	if registry.DefaultEnabled("saved-views") {
		t.Fatalf("saved-views must default to disabled")
	}
	migrations := registry.Migrations()
	if len(migrations) != 2 {
		t.Fatalf("migrations = %d, want 2", len(migrations))
	}
	if migrations[0].ExtensionID != "saved-views" || !strings.Contains(migrations[0].SQL, "CREATE TABLE saved_views") {
		t.Fatalf("unexpected migration: %+v", migrations[0])
	}
	if migrations[1].Name != "002_rich_filters" || !strings.Contains(migrations[1].SQL, "ADD COLUMN IF NOT EXISTS filters jsonb") {
		t.Fatalf("unexpected rich filters migration: %+v", migrations[1])
	}
	nav := registry.NavItems()
	if len(nav) != 1 || nav[0].Label != "Saved views" || nav[0].Href != "/ext/saved-views" || nav[0].Icon != "list" {
		t.Fatalf("unexpected nav items: %+v", nav)
	}
	wantRoutes := map[string]bool{
		"GET /":             false,
		"GET /edit/{id}":    false,
		"GET /run/{id}":     false,
		"POST /create":      false,
		"POST /update/{id}": false,
		"POST /delete":      false,
	}
	for _, route := range registry.Routes() {
		key := route.Method + " " + route.Path
		if _, ok := wantRoutes[key]; !ok {
			t.Fatalf("unexpected route %s", key)
		}
		wantRoutes[key] = true
	}
	for key, seen := range wantRoutes {
		if !seen {
			t.Errorf("missing route %s", key)
		}
	}

	if _, err := extension.NewRegistry([]extension.Extension{New()}, extension.Deps{Records: &fakeRecords{}}); err == nil {
		t.Fatalf("Register succeeded without storage")
	}
	if _, err := extension.NewRegistry([]extension.Extension{New()}, extension.Deps{Storage: stubStorage{}}); err == nil {
		t.Fatalf("Register succeeded without records")
	}
}

func TestIndexRendersVisibleViewsGroupedAndEscaped(t *testing.T) {
	repo := newFakeRepo(
		View{ID: "v1", WorkspaceID: "ws1", OwnerID: "user1", Name: "My <script>", EntityType: "company", Search: "acme & sons", Sort: "pipeline_desc"},
		View{ID: "v2", WorkspaceID: "ws1", OwnerID: "user2", Name: "Shared People", EntityType: "person", Search: "jane", Sort: "company", Shared: true},
		View{ID: "v3", WorkspaceID: "ws2", OwnerID: "user1", Name: "Other Workspace", EntityType: "company", Shared: false},
		View{ID: "v4", WorkspaceID: "ws1", OwnerID: "user1", Name: "Open Deals", EntityType: "opportunity", Sort: "", Shared: true},
	)
	renderer := &testRenderer{}
	h := &handler{repo: repo, records: &fakeRecords{}}
	info := extension.RequestInfo{WorkspaceID: "ws1", UserID: "user1", CSRFToken: "csrf-123"}
	req := newRequest(http.MethodGet, "/ext/saved-views/", info, renderer)
	rec := httptest.NewRecorder()

	h.index(rec, req)

	if rec.Code != http.StatusOK || !renderer.called {
		t.Fatalf("index status=%d renderer=%v", rec.Code, renderer.called)
	}
	body := string(renderer.page.Body)
	for _, want := range []string{
		`name="csrf_token" value="csrf-123"`,
		`action="/ext/saved-views/create"`,
		`name="entity_type"`,
		`name="sort"`,
		"My &lt;script&gt;",
		"acme &amp; sons",
		"Highest pipeline",
		"Shared People",
		"Company A–Z",
		"Open Deals",
		"Default order",
		"Shared",
		"Personal",
		`href="/ext/saved-views/run/v2"`,
		`name="id" value="v1"`,
		`name="id" value="v4"`,
		"Companies",
		"People",
		"Opportunities",
	} {
		if !strings.Contains(body, want) {
			t.Errorf("index body missing %q", want)
		}
	}
	if strings.Contains(body, "My <script>") || strings.Contains(body, "alert(1)") {
		t.Errorf("index body rendered unescaped user content")
	}
	if strings.Contains(body, "Other Workspace") {
		t.Errorf("index listed a view from another workspace")
	}
	if strings.Contains(body, `name="id" value="v2"`) {
		t.Errorf("index offered delete for a view owned by another user")
	}
}

func postFormRequest(info extension.RequestInfo, form url.Values) *http.Request {
	req := httptest.NewRequest(http.MethodPost, "/ext/saved-views/create", strings.NewReader(form.Encode()))
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	ctx := extension.WithRequestInfo(req.Context(), info)
	return req.WithContext(ctx)
}

func TestCreateValidationAndRedirects(t *testing.T) {
	info := extension.RequestInfo{WorkspaceID: "ws1", UserID: "user1", CSRFToken: "token"}
	repo := newFakeRepo()
	h := &handler{repo: repo, records: &fakeRecords{}}

	cases := []struct {
		name     string
		form     url.Values
		wantErr  string
		wantCode int
	}{
		{
			name:     "missing name",
			form:     url.Values{"name": {"  "}, "entity_type": {"company"}, "sort": {"name_asc"}},
			wantErr:  "Name is required.",
			wantCode: http.StatusSeeOther,
		},
		{
			name:     "bad entity",
			form:     url.Values{"name": {"Mine"}, "entity_type": {"note"}, "sort": {""}},
			wantErr:  "Choose a valid record type.",
			wantCode: http.StatusSeeOther,
		},
		{
			name:     "bad sort for entity",
			form:     url.Values{"name": {"Mine"}, "entity_type": {"company"}, "sort": {"company"}},
			wantErr:  "Choose a valid sort option",
			wantCode: http.StatusSeeOther,
		},
		{
			name:     "name too long",
			form:     url.Values{"name": {strings.Repeat("a", maxNameLen+1)}, "entity_type": {"company"}, "sort": {"name_asc"}},
			wantErr:  "Name must be 120 characters or fewer.",
			wantCode: http.StatusSeeOther,
		},
		{
			name:     "search too long",
			form:     url.Values{"name": {"Mine"}, "entity_type": {"company"}, "sort": {"name_asc"}, "search": {strings.Repeat("s", maxSearch+1)}},
			wantErr:  "Search must be 300 characters or fewer.",
			wantCode: http.StatusSeeOther,
		},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			rec := httptest.NewRecorder()
			h.create(rec, postFormRequest(info, tc.form))
			if rec.Code != tc.wantCode {
				t.Fatalf("status = %d, want %d", rec.Code, tc.wantCode)
			}
			location := rec.Header().Get("Location")
			u, err := url.Parse(location)
			if err != nil {
				t.Fatalf("parse location %q: %v", location, err)
			}
			if u.Path != "/ext/saved-views" || !strings.Contains(u.Query().Get("flash"), tc.wantErr) {
				t.Fatalf("location = %q, want flash containing %q", location, tc.wantErr)
			}
			if repo.count() != 0 {
				t.Fatalf("invalid form created a view")
			}
		})
	}

	// Valid create trims fields and ignores client-supplied tenant/owner values.
	form := url.Values{
		"name":         {"  Pipeline Watch  "},
		"entity_type":  {"company"},
		"search":       {"  acme  "},
		"sort":         {"pipeline_desc"},
		"shared":       {"true"},
		"workspace_id": {"ws2"},
		"owner_id":     {"attacker"},
	}
	rec := httptest.NewRecorder()
	h.create(rec, postFormRequest(info, form))
	if rec.Code != http.StatusSeeOther {
		t.Fatalf("valid create status = %d", rec.Code)
	}
	loc := rec.Header().Get("Location")
	if !strings.HasPrefix(loc, "/ext/saved-views?flash=") || !strings.Contains(loc, "Saved+view+created.") {
		t.Fatalf("valid create location = %q", loc)
	}
	views, _ := repo.ListForUser(context.Background(), "ws1", "user1")
	if len(views) != 1 {
		t.Fatalf("created views = %d, want 1", len(views))
	}
	got := views[0]
	if got.WorkspaceID != "ws1" || got.OwnerID != "user1" || got.Name != "Pipeline Watch" ||
		got.EntityType != "company" || got.Search != "acme" || got.Sort != "pipeline_desc" || !got.Shared {
		t.Fatalf("unexpected created view: %+v", got)
	}

	// Duplicate personal name for same owner is rejected case-insensitively.
	dup := httptest.NewRecorder()
	h.create(dup, postFormRequest(info, url.Values{
		"name": {"pipeline watch"}, "entity_type": {"company"}, "sort": {"newest"},
	}))
	if dup.Code != http.StatusSeeOther {
		t.Fatalf("duplicate status = %d", dup.Code)
	}
	if !strings.Contains(dup.Header().Get("Location"), "already+exists") {
		t.Fatalf("duplicate location = %q", dup.Header().Get("Location"))
	}
	if repo.count() != 1 {
		t.Fatalf("duplicate created another view")
	}

	// Another user may reuse the name, and empty sort defaults per record type.
	otherInfo := extension.RequestInfo{WorkspaceID: "ws1", UserID: "user2"}
	otherRec := httptest.NewRecorder()
	h.create(otherRec, postFormRequest(otherInfo, url.Values{
		"name": {"pipeline watch"}, "entity_type": {"person"}, "sort": {""},
	}))
	if otherRec.Code != http.StatusSeeOther || !strings.Contains(otherRec.Header().Get("Location"), "Saved+view+created.") {
		t.Fatalf("other user create status=%d location=%q", otherRec.Code, otherRec.Header().Get("Location"))
	}
	otherViews, _ := repo.ListForUser(context.Background(), "ws1", "user2")
	var otherOwned []View
	for _, view := range otherViews {
		if view.OwnerID == "user2" {
			otherOwned = append(otherOwned, view)
		}
	}
	if len(otherOwned) != 1 || otherOwned[0].Sort != "name_asc" || otherOwned[0].Shared {
		t.Fatalf("unexpected other user view: %+v", otherOwned)
	}

	// Opportunity default sort stays empty.
	oppRec := httptest.NewRecorder()
	h.create(oppRec, postFormRequest(info, url.Values{
		"name": {"Deals"}, "entity_type": {"opportunity"},
	}))
	if oppRec.Code != http.StatusSeeOther || !strings.Contains(oppRec.Header().Get("Location"), "Saved+view+created.") {
		t.Fatalf("opportunity create status=%d location=%q", oppRec.Code, oppRec.Header().Get("Location"))
	}
	oppViews, _ := repo.ListForUser(context.Background(), "ws1", "user1")
	var foundOpp bool
	for _, view := range oppViews {
		if view.Name == "Deals" {
			foundOpp = true
			if view.EntityType != "opportunity" || view.Sort != "" {
				t.Fatalf("unexpected opportunity view: %+v", view)
			}
		}
	}
	if !foundOpp {
		t.Fatalf("opportunity view not created")
	}
}

func TestDeleteEnforcesOwnershipAndWorkspaceIsolation(t *testing.T) {
	repo := newFakeRepo(
		View{ID: "own", WorkspaceID: "ws1", OwnerID: "user1", Name: "Mine", EntityType: "company"},
		View{ID: "other", WorkspaceID: "ws1", OwnerID: "user2", Name: "Theirs", EntityType: "company", Shared: true},
		View{ID: "otherws", WorkspaceID: "ws2", OwnerID: "user1", Name: "Elsewhere", EntityType: "company"},
	)
	h := &handler{repo: repo, records: &fakeRecords{}}
	info := extension.RequestInfo{WorkspaceID: "ws1", UserID: "user1"}

	postDelete := func(id string) *httptest.ResponseRecorder {
		req := httptest.NewRequest(http.MethodPost, "/ext/saved-views/delete", strings.NewReader(url.Values{"id": {id}}.Encode()))
		req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
		req = req.WithContext(extension.WithRequestInfo(req.Context(), info))
		rec := httptest.NewRecorder()
		h.delete(rec, req)
		return rec
	}

	for _, id := range []string{"other", "otherws", ""} {
		rec := postDelete(id)
		if rec.Code != http.StatusSeeOther {
			t.Fatalf("delete %q status = %d", id, rec.Code)
		}
		if repo.count() != 3 {
			t.Fatalf("delete %q removed a view it should not", id)
		}
	}

	rec := postDelete("own")
	if rec.Code != http.StatusSeeOther || !strings.Contains(rec.Header().Get("Location"), "Saved+view+deleted.") {
		t.Fatalf("own delete status=%d location=%q", rec.Code, rec.Header().Get("Location"))
	}
	if repo.count() != 2 {
		t.Fatalf("own view was not deleted")
	}
}

func TestRunViewUsesFiltersAndRendersEscapedLinks(t *testing.T) {
	repo := newFakeRepo(
		View{ID: "shared", WorkspaceID: "ws1", OwnerID: "user2", Name: "Shared <People>", EntityType: "person", Search: "jane", Sort: "company", Shared: true},
		View{ID: "private", WorkspaceID: "ws1", OwnerID: "user2", Name: "Private", EntityType: "person"},
		View{ID: "company", WorkspaceID: "ws1", OwnerID: "user1", Name: "Companies", EntityType: "company", Sort: "name_desc"},
		View{ID: "opp", WorkspaceID: "ws1", OwnerID: "user1", Name: "Opportunities", EntityType: "opportunity"},
	)
	records := &fakeRecords{byKind: map[extension.RecordKind][]extension.Record{
		extension.RecordPerson: {
			{ID: "p1", Kind: extension.RecordPerson, Title: "Jane <Doe>", Subtitle: "jane@example.com"},
			{ID: "p2", Kind: extension.RecordPerson, Title: "Jane Roe", Subtitle: ""},
		},
		extension.RecordCompany: {
			{ID: "c1", Kind: extension.RecordCompany, Title: "Acme", Subtitle: "Software"},
		},
		extension.RecordOpportunity: {},
	}}
	h := &handler{repo: repo, records: records}
	info := extension.RequestInfo{WorkspaceID: "ws1", UserID: "user1"}
	renderer := &testRenderer{}
	req := newRequest(http.MethodGet, "/ext/saved-views/run/shared", info, renderer)
	req.SetPathValue("id", "shared")
	rec := httptest.NewRecorder()

	h.run(rec, req)

	if rec.Code != http.StatusOK || !renderer.called {
		t.Fatalf("run status=%d renderer=%v", rec.Code, renderer.called)
	}
	if records.gotWorkspace != "ws1" || records.gotKind != extension.RecordPerson {
		t.Fatalf("ListRecords got workspace=%q kind=%q", records.gotWorkspace, records.gotKind)
	}
	if records.gotFilter != (extension.RecordFilter{Search: "jane", Sort: "company", Limit: fetchLimit}) {
		t.Fatalf("ListRecords filter = %+v", records.gotFilter)
	}
	body := string(renderer.page.Body)
	for _, want := range []string{
		"Shared &lt;People&gt;",
		"Jane &lt;Doe&gt;",
		"jane@example.com",
		`href="/people/p1"`,
		`href="/people/p2"`,
		`href="/ext/saved-views"`,
		"Search:",
		"jane",
		"Sort:",
		"Company A–Z",
		`class="table"`,
	} {
		if !strings.Contains(body, want) {
			t.Errorf("run body missing %q", want)
		}
	}
	if strings.Contains(body, "<Doe>") {
		t.Errorf("run body rendered unescaped record title")
	}

	// Other entity result links point at their own sections.
	for _, tc := range []struct {
		id   string
		href string
	}{
		{id: "company", href: `/companies/c1`},
		{id: "opp", href: ""},
	} {
		r := newRequest(http.MethodGet, "/ext/saved-views/run/"+tc.id, info, renderer)
		r.SetPathValue("id", tc.id)
		w := httptest.NewRecorder()
		h.run(w, r)
		if w.Code != http.StatusOK {
			t.Fatalf("run %s status = %d", tc.id, w.Code)
		}
		if tc.href != "" && !strings.Contains(string(renderer.page.Body), tc.href) {
			t.Errorf("run %s missing link %q", tc.id, tc.href)
		}
	}

	// Empty result shows an empty state.
	emptyRenderer := &testRenderer{}
	empty := newRequest(http.MethodGet, "/ext/saved-views/run/opp", info, emptyRenderer)
	empty.SetPathValue("id", "opp")
	emptyRec := httptest.NewRecorder()
	h.run(emptyRec, empty)
	if emptyRec.Code != http.StatusOK || !strings.Contains(string(emptyRenderer.page.Body), "No matching records") {
		t.Fatalf("empty run status=%d body=%q", emptyRec.Code, emptyRenderer.page.Body)
	}

	// Private view owned by someone else and cross-workspace requests are hidden.
	for _, tc := range []struct {
		workspace string
		user      string
		id        string
	}{
		{workspace: "ws1", user: "user1", id: "private"},
		{workspace: "ws2", user: "user2", id: "shared"},
	} {
		req := newRequest(http.MethodGet, "/ext/saved-views/run/"+tc.id, extension.RequestInfo{WorkspaceID: tc.workspace, UserID: tc.user}, renderer)
		req.SetPathValue("id", tc.id)
		rec := httptest.NewRecorder()
		h.run(rec, req)
		if rec.Code != http.StatusNotFound {
			t.Fatalf("hidden run %s/%s status = %d, want 404", tc.workspace, tc.id, rec.Code)
		}
	}
}

func TestStructuredFiltersFromFormAndValidation(t *testing.T) {
	info := extension.RequestInfo{WorkspaceID: "ws1", UserID: "user1", CSRFToken: "csrf"}
	repo := newFakeRepo()
	h := &handler{repo: repo, records: &fakeRecords{}}

	companyForm := url.Values{
		"name":                           {"Big software"},
		"entity_type":                    {"company"},
		"sort":                           {"newest"},
		"shared":                         {"true"},
		"group_by":                       {"industry"},
		"company_industry":               {"Software"},
		"company_city":                   {" Paris "},
		"company_country":                {"France"},
		"company_min_employees":          {"50"},
		"company_max_employees":          {"500"},
		"company_has_open_opportunities": {"yes"},
	}
	rec := httptest.NewRecorder()
	h.create(rec, postFormRequest(info, companyForm))
	if rec.Code != http.StatusSeeOther || !strings.Contains(rec.Header().Get("Location"), "Saved+view+created.") {
		t.Fatalf("company create status=%d location=%q", rec.Code, rec.Header().Get("Location"))
	}
	views, _ := repo.ListForUser(context.Background(), "ws1", "user1")
	if len(views) != 1 {
		t.Fatalf("views = %d, want 1", len(views))
	}
	filters := views[0].Filters
	if filters.Industry != "Software" || filters.City != "Paris" || filters.Country != "France" ||
		filters.MinEmployees == nil || *filters.MinEmployees != 50 ||
		filters.MaxEmployees == nil || *filters.MaxEmployees != 500 ||
		filters.HasOpenOpportunities == nil || !*filters.HasOpenOpportunities ||
		filters.GroupBy != "industry" {
		t.Fatalf("company filters = %+v", filters)
	}

	opportunityForm := url.Values{
		"name":                        {"Open enterprise deals"},
		"entity_type":                 {"opportunity"},
		"sort":                        {"amount_desc"},
		"opportunity_stage_name":      {"Negotiation"},
		"opportunity_owner_id":        {"owner-1"},
		"opportunity_company_id":      {"co-1"},
		"opportunity_close_date_from": {"2026-01-01"},
		"opportunity_close_date_to":   {"2026-12-31"},
		"opportunity_min_amount":      {"1000.5"},
		"opportunity_max_amount":      {"9000"},
		"opportunity_status":          {"open"},
	}
	rec = httptest.NewRecorder()
	h.create(rec, postFormRequest(info, opportunityForm))
	if rec.Code != http.StatusSeeOther || !strings.Contains(rec.Header().Get("Location"), "Saved+view+created.") {
		t.Fatalf("opportunity create status=%d location=%q", rec.Code, rec.Header().Get("Location"))
	}
	views, _ = repo.ListForUser(context.Background(), "ws1", "user1")
	var opp View
	for _, view := range views {
		if view.Name == "Open enterprise deals" {
			opp = view
		}
	}
	if opp.ID == "" || opp.Filters.StageName != "Negotiation" || opp.Filters.Status != "open" ||
		opp.Filters.MinAmount == nil || *opp.Filters.MinAmount != 1000.5 ||
		opp.Filters.MaxAmount == nil || *opp.Filters.MaxAmount != 9000 ||
		opp.Filters.CloseDateFrom != "2026-01-01" || opp.Filters.CloseDateTo != "2026-12-31" {
		t.Fatalf("opportunity view = %+v", opp)
	}

	invalidForms := []struct {
		name string
		form url.Values
		want string
	}{
		{
			name: "non numeric employees",
			form: url.Values{"name": {"Bad"}, "entity_type": {"company"}, "company_min_employees": {"many"}},
			want: "Minimum employees must be a whole number.",
		},
		{
			name: "min above max employees",
			form: url.Values{"name": {"Bad"}, "entity_type": {"company"}, "company_min_employees": {"20"}, "company_max_employees": {"10"}},
			want: "Minimum employees must not exceed maximum employees.",
		},
		{
			name: "non numeric amount",
			form: url.Values{"name": {"Bad"}, "entity_type": {"opportunity"}, "opportunity_min_amount": {"cheap"}},
			want: "Minimum amount must be a number.",
		},
		{
			name: "bad date",
			form: url.Values{"name": {"Bad"}, "entity_type": {"opportunity"}, "opportunity_close_date_from": {"01/02/2026"}},
			want: "Close date from must use YYYY-MM-DD.",
		},
		{
			name: "inverted dates",
			form: url.Values{"name": {"Bad"}, "entity_type": {"opportunity"}, "opportunity_close_date_from": {"2026-12-01"}, "opportunity_close_date_to": {"2026-01-01"}},
			want: "Close date from must not be after close date to.",
		},
		{
			name: "bad status",
			form: url.Values{"name": {"Bad"}, "entity_type": {"opportunity"}, "opportunity_status": {"pending"}},
			want: "Choose a valid opportunity status.",
		},
		{
			name: "bad has open",
			form: url.Values{"name": {"Bad"}, "entity_type": {"company"}, "company_has_open_opportunities": {"maybe"}},
			want: "Choose a valid option for has open opportunities.",
		},
	}
	before := repo.count()
	for _, tc := range invalidForms {
		t.Run(tc.name, func(t *testing.T) {
			rec := httptest.NewRecorder()
			h.create(rec, postFormRequest(info, tc.form))
			if rec.Code != http.StatusSeeOther {
				t.Fatalf("status = %d, want 303", rec.Code)
			}
			loc, _ := url.Parse(rec.Header().Get("Location"))
			if !strings.Contains(loc.Query().Get("flash"), tc.want) {
				t.Fatalf("flash = %q, want %q", loc.Query().Get("flash"), tc.want)
			}
			if repo.count() != before {
				t.Fatal("invalid filter form created a view")
			}
		})
	}

	// Cross-entity filter fields are rejected by validation.
	if err := ValidateViewFilters("company", Filters{StageName: "Won"}); err == nil {
		t.Fatal("company accepted opportunity filter")
	}
	if err := ValidateViewFilters("person", Filters{Industry: "Software"}); err == nil {
		t.Fatal("person accepted company filter")
	}
	if err := ValidateViewFilters("opportunity", Filters{JobTitle: "CEO"}); err == nil {
		t.Fatal("opportunity accepted person filter")
	}
}

func TestRunAppliesStructuredFiltersSortingAndCap(t *testing.T) {
	repo := newFakeRepo(
		View{
			ID: "opps", WorkspaceID: "ws1", OwnerID: "user1", Name: "Filtered deals",
			EntityType: "opportunity", Sort: "amount_desc",
			Filters: Filters{
				StageName: "Negotiation", OwnerID: "owner-1", CompanyID: "co-1",
				MinAmount: floatPtr(1000), MaxAmount: floatPtr(9000),
				CloseDateFrom: "2026-01-01", CloseDateTo: "2026-12-31", Status: "open",
			},
		},
		View{
			ID: "companies", WorkspaceID: "ws1", OwnerID: "user1", Name: "Software cos",
			EntityType: "company",
			Filters: Filters{
				Industry: "Software", MinEmployees: intPtr(10),
				HasOpenOpportunities: boolPtr(true),
			},
		},
	)
	records := &fakeRecords{byKind: map[extension.RecordKind][]extension.Record{
		extension.RecordOpportunity: {
			{ID: "o1", Title: "Small match", Fields: map[string]any{
				"stage_name": "Negotiation", "owner_id": "owner-1", "company_id": "co-1",
				"amount": 1200.0, "close_date": "2026-03-01", "stage_is_won": false, "stage_is_lost": false,
			}},
			{ID: "o2", Title: "Big match", Fields: map[string]any{
				"stage_name": "negotiation", "owner_id": "owner-1", "company_id": "co-1",
				"amount": 8000.0, "close_date": "2026-06-01", "stage_is_won": false, "stage_is_lost": false,
			}},
			{ID: "o3", Title: "Won not open", Fields: map[string]any{
				"stage_name": "Negotiation", "owner_id": "owner-1", "company_id": "co-1",
				"amount": 4000.0, "close_date": "2026-06-01", "stage_is_won": true, "stage_is_lost": false,
			}},
			{ID: "o4", Title: "Too cheap", Fields: map[string]any{
				"stage_name": "Negotiation", "owner_id": "owner-1", "company_id": "co-1",
				"amount": 500.0, "close_date": "2026-06-01", "stage_is_won": false, "stage_is_lost": false,
			}},
			{ID: "o5", Title: "Wrong owner", Fields: map[string]any{
				"stage_name": "Negotiation", "owner_id": "owner-2", "company_id": "co-1",
				"amount": 4000.0, "close_date": "2026-06-01", "stage_is_won": false, "stage_is_lost": false,
			}},
			{ID: "o6", Title: "Won opp for co-2", Fields: map[string]any{
				"stage_name": "Open", "owner_id": "owner-2", "company_id": "co-2",
				"amount": 100.0, "close_date": "2026-02-01", "stage_is_won": true, "stage_is_lost": false,
			}},
		},
		extension.RecordCompany: {
			{ID: "co-1", Title: "Acme Software", Fields: map[string]any{"industry": "software", "employees": 25}},
			{ID: "co-2", Title: "No Open Opps", Fields: map[string]any{"industry": "Software", "employees": 25}},
			{ID: "co-3", Title: "Small Software", Fields: map[string]any{"industry": "Software", "employees": 5}},
			{ID: "co-4", Title: "Hardware", Fields: map[string]any{"industry": "Hardware", "employees": 100}},
		},
	}}
	h := &handler{repo: repo, records: records}
	info := extension.RequestInfo{WorkspaceID: "ws1", UserID: "user1"}
	renderer := &testRenderer{}
	req := newRequest(http.MethodGet, "/ext/saved-views/run/opps", info, renderer)
	req.SetPathValue("id", "opps")
	rec := httptest.NewRecorder()
	h.run(rec, req)
	if rec.Code != http.StatusOK || !renderer.called {
		t.Fatalf("run status=%d called=%v", rec.Code, renderer.called)
	}
	if records.gotFilter != (extension.RecordFilter{Search: "", Sort: "", Limit: fetchLimit}) {
		t.Fatalf("ListRecords filter = %+v", records.gotFilter)
	}
	body := string(renderer.page.Body)
	if !strings.Contains(body, "Big match") || !strings.Contains(body, "Small match") {
		t.Fatalf("filtered results missing: %s", body)
	}
	for _, unwanted := range []string{"Won not open", "Too cheap", "Wrong owner", "Won opp for co-2"} {
		if strings.Contains(body, unwanted) {
			t.Fatalf("unexpected record %q passed filters", unwanted)
		}
	}
	if strings.Index(body, "Big match") > strings.Index(body, "Small match") {
		t.Fatal("records not sorted by amount descending")
	}
	for _, want := range []string{"Stage name: Negotiation", "Status: open", "Min amount: 1000", "Max amount: 9000"} {
		if !strings.Contains(body, want) {
			t.Fatalf("run page missing filter summary %q", want)
		}
	}

	// Company filter with has_open_opportunities uses opportunity records.
	companyRenderer := &testRenderer{}
	companyReq := newRequest(http.MethodGet, "/ext/saved-views/run/companies", info, companyRenderer)
	companyReq.SetPathValue("id", "companies")
	companyRec := httptest.NewRecorder()
	h.run(companyRec, companyReq)
	if companyRec.Code != http.StatusOK {
		t.Fatalf("company run status=%d", companyRec.Code)
	}
	companyBody := string(companyRenderer.page.Body)
	if !strings.Contains(companyBody, "Acme Software") {
		t.Fatalf("company filter did not keep matching company: %s", companyBody)
	}
	for _, unwanted := range []string{"No Open Opps", "Small Software", "Hardware"} {
		if strings.Contains(companyBody, unwanted) {
			t.Fatalf("company filter kept %q", unwanted)
		}
	}
}

func TestEditUpdateOwnershipAndIsolation(t *testing.T) {
	repo := newFakeRepo(
		View{
			ID: "own", WorkspaceID: "ws1", OwnerID: "user1", Name: "Mine",
			EntityType: "company", Sort: "newest",
			Filters: Filters{Industry: "Software", MinEmployees: intPtr(10)},
		},
		View{
			ID: "other", WorkspaceID: "ws1", OwnerID: "user2", Name: "Theirs",
			EntityType: "company", Shared: true,
		},
		View{
			ID: "otherws", WorkspaceID: "ws2", OwnerID: "user1", Name: "Elsewhere",
			EntityType: "company",
		},
	)
	h := &handler{repo: repo, records: &fakeRecords{}}
	info := extension.RequestInfo{WorkspaceID: "ws1", UserID: "user1", CSRFToken: "csrf"}
	renderer := &testRenderer{}
	req := newRequest(http.MethodGet, "/ext/saved-views/edit/own", info, renderer)
	req.SetPathValue("id", "own")
	rec := httptest.NewRecorder()
	h.edit(rec, req)
	if rec.Code != http.StatusOK || !renderer.called {
		t.Fatalf("edit status=%d called=%v", rec.Code, renderer.called)
	}
	body := string(renderer.page.Body)
	for _, want := range []string{
		`action="/ext/saved-views/update/own"`, `value="Mine"`, `value="Software"`,
		`name="company_min_employees"`, `value="10"`, `name="company_industry"`,
	} {
		if !strings.Contains(body, want) {
			t.Fatalf("edit page missing %q", want)
		}
	}
	for _, hiddenID := range []string{"other", "otherws"} {
		r := newRequest(http.MethodGet, "/ext/saved-views/edit/"+hiddenID, info, renderer)
		r.SetPathValue("id", hiddenID)
		w := httptest.NewRecorder()
		h.edit(w, r)
		if w.Code != http.StatusNotFound {
			t.Fatalf("edit %s status=%d, want 404", hiddenID, w.Code)
		}
	}

	updateReq := func(id string, form url.Values) *httptest.ResponseRecorder {
		r := httptest.NewRequest(http.MethodPost, "/ext/saved-views/update/"+id, strings.NewReader(form.Encode()))
		r.Header.Set("Content-Type", "application/x-www-form-urlencoded")
		r.SetPathValue("id", id)
		r = r.WithContext(extension.WithRequestInfo(r.Context(), info))
		w := httptest.NewRecorder()
		h.update(w, r)
		return w
	}

	okForm := url.Values{
		"name":                  {"Mine updated"},
		"entity_type":           {"company"},
		"sort":                  {"pipeline_desc"},
		"shared":                {"true"},
		"company_country":       {"France"},
		"company_max_employees": {"100"},
	}
	w := updateReq("own", okForm)
	if w.Code != http.StatusSeeOther || !strings.Contains(w.Header().Get("Location"), "Saved+view+updated.") {
		t.Fatalf("update status=%d location=%q", w.Code, w.Header().Get("Location"))
	}
	got := repo.views["own"]
	if got.Name != "Mine updated" || got.Sort != "pipeline_desc" || !got.Shared ||
		got.Filters.Country != "France" || got.Filters.MaxEmployees == nil || *got.Filters.MaxEmployees != 100 ||
		got.Filters.Industry != "" {
		t.Fatalf("updated view = %+v", got)
	}

	for _, id := range []string{"other", "otherws"} {
		before := repo.views[id]
		w := updateReq(id, url.Values{
			"name": {"Hacked"}, "entity_type": {"company"}, "sort": {"newest"},
		})
		if w.Code != http.StatusSeeOther {
			t.Fatalf("update %s status=%d", id, w.Code)
		}
		loc, _ := url.Parse(w.Header().Get("Location"))
		if loc.Query().Get("flash") != "Saved view not found." {
			t.Fatalf("update %s flash=%q", id, loc.Query().Get("flash"))
		}
		if repo.views[id].Name != before.Name {
			t.Fatalf("update %s mutated a view it does not own", id)
		}
	}

	// Duplicate name is rejected on update.
	w = updateReq("own", url.Values{
		"name": {"Mine updated"}, "entity_type": {"company"}, "sort": {"newest"},
	})
	if !strings.Contains(w.Header().Get("Location"), "already+exists") {
		// same view, same name is allowed; make another view to collide with
		_, _ = repo.Create(context.Background(), View{
			WorkspaceID: "ws1", OwnerID: "user1", Name: "Collision", EntityType: "person", Sort: "name_asc",
		})
		w = updateReq("own", url.Values{
			"name": {"Collision"}, "entity_type": {"company"}, "sort": {"newest"},
		})
		if !strings.Contains(w.Header().Get("Location"), "already+exists") {
			t.Fatalf("duplicate update location=%q", w.Header().Get("Location"))
		}
	}

	// Invalid filter validation still applies on update.
	w = updateReq("own", url.Values{
		"name": {"Mine updated"}, "entity_type": {"company"}, "sort": {"newest"},
		"company_min_employees": {"oops"},
	})
	loc, _ := url.Parse(w.Header().Get("Location"))
	if !strings.Contains(loc.Query().Get("flash"), "whole number") {
		t.Fatalf("invalid update flash=%q", loc.Query().Get("flash"))
	}
}

func floatPtr(value float64) *float64 { return &value }
func intPtr(value int) *int           { return &value }
func boolPtr(value bool) *bool        { return &value }
