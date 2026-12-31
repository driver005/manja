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
	if len(migrations) != 1 {
		t.Fatalf("migrations = %d, want 1", len(migrations))
	}
	if migrations[0].ExtensionID != "saved-views" || !strings.Contains(migrations[0].SQL, "CREATE TABLE saved_views") {
		t.Fatalf("unexpected migration: %+v", migrations[0])
	}
	nav := registry.NavItems()
	if len(nav) != 1 || nav[0].Label != "Saved views" || nav[0].Href != "/ext/saved-views" || nav[0].Icon != "list" {
		t.Fatalf("unexpected nav items: %+v", nav)
	}
	wantRoutes := map[string]bool{
		"GET /":         false,
		"GET /run/{id}": false,
		"POST /create":  false,
		"POST /delete":  false,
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
	if strings.Contains(body, "<script>") {
		t.Errorf("index body rendered unescaped script tag")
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
	if records.gotFilter != (extension.RecordFilter{Search: "jane", Sort: "company", Limit: resultLimit}) {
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
