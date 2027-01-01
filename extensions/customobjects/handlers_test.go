package customobjects

import (
	"context"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"net/url"
	"strings"
	"testing"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"

	"github.com/driver005/manja/pkg/extension"
)

type testRenderer struct{}

func (testRenderer) RenderExtensionPage(w http.ResponseWriter, r *http.Request, page extension.Page) error {
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	w.WriteHeader(http.StatusOK)
	_, err := io.WriteString(w, string(page.Body))
	return err
}

type stubStorage struct{}

func (stubStorage) Exec(ctx context.Context, sql string, args ...any) (pgconn.CommandTag, error) {
	return pgconn.CommandTag{}, nil
}

func (stubStorage) Query(ctx context.Context, sql string, args ...any) (pgx.Rows, error) {
	return nil, nil
}

func (stubStorage) QueryRow(ctx context.Context, sql string, args ...any) pgx.Row {
	return nil
}

func testRequest(method, target string, form url.Values, workspaceID string) *http.Request {
	var body io.Reader
	if form != nil {
		body = strings.NewReader(form.Encode())
	}
	req := httptest.NewRequest(method, target, body)
	if form != nil {
		req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	}
	info := extension.RequestInfo{
		WorkspaceID: workspaceID, WorkspaceName: "Test Workspace",
		UserID: "user-1", UserName: "Test User", CSRFToken: "csrf-test", Path: target, Role: "owner",
	}
	ctx := extension.WithRequestInfo(req.Context(), info)
	ctx = extension.WithPageRenderer(ctx, testRenderer{})
	return req.WithContext(ctx)
}

func createTestObject(t *testing.T, h *handlers, workspaceID, name, slug string) string {
	t.Helper()
	req := testRequest(http.MethodPost, "/ext/custom-objects/objects",
		url.Values{"name": {name}, "slug": {slug}}, workspaceID)
	rec := httptest.NewRecorder()
	h.createObject(rec, req)
	if rec.Code != http.StatusSeeOther {
		t.Fatalf("create object status = %d, body = %s", rec.Code, rec.Body.String())
	}
	location := rec.Header().Get("Location")
	if query := strings.IndexByte(location, '?'); query >= 0 {
		location = location[:query]
	}
	const prefix = "/ext/custom-objects/objects/"
	if !strings.HasPrefix(location, prefix) {
		t.Fatalf("unexpected redirect location %q", location)
	}
	return strings.TrimPrefix(location, prefix)
}

func addTestField(t *testing.T, h *handlers, workspaceID, objectID string, form url.Values) *httptest.ResponseRecorder {
	t.Helper()
	req := testRequest(http.MethodPost, "/ext/custom-objects/objects/"+objectID+"/fields", form, workspaceID)
	req.SetPathValue("id", objectID)
	rec := httptest.NewRecorder()
	h.createField(rec, req)
	return rec
}

func TestRegistration(t *testing.T) {
	registry, err := extension.NewRegistry(
		[]extension.Extension{New()},
		extension.Deps{Storage: stubStorage{}},
	)
	if err != nil {
		t.Fatalf("NewRegistry: %v", err)
	}
	descriptor, ok := registry.Descriptor("custom-objects")
	if !ok {
		t.Fatal("custom-objects descriptor missing")
	}
	if descriptor.Name != "Custom objects" || descriptor.Version != "1.0.0" || descriptor.DefaultEnabled {
		t.Fatalf("unexpected descriptor: %+v", descriptor)
	}
	navItems := registry.NavItems()
	if len(navItems) != 1 || navItems[0].Label != "Custom objects" || navItems[0].Icon != "layers" {
		t.Fatalf("unexpected nav items: %+v", navItems)
	}
	routes := registry.Routes()
	wantRoutes := map[string]bool{
		"GET /":                                          false,
		"POST /objects":                                  false,
		"GET /objects/{id}":                              false,
		"POST /objects/{id}/update":                      false,
		"POST /objects/{id}/fields":                      false,
		"POST /objects/{id}/fields/{fieldID}/update":     false,
		"POST /objects/{id}/fields/{fieldID}/move":       false,
		"POST /objects/{id}/fields/{fieldID}/delete":     false,
		"POST /objects/{id}/records":                     false,
		"GET /objects/{id}/records/{recordID}":           false,
		"GET /objects/{id}/records/{recordID}/edit":      false,
		"POST /objects/{id}/records/{recordID}/update":   false,
		"POST /objects/{id}/records/{recordID}/delete":   false,
		"POST /objects/{id}/delete":                      false,
	}
	for _, route := range routes {
		key := route.Method + " " + route.Path
		if _, ok := wantRoutes[key]; !ok {
			t.Errorf("unexpected route %s", key)
			continue
		}
		wantRoutes[key] = true
	}
	for route, seen := range wantRoutes {
		if !seen {
			t.Errorf("missing route %s", route)
		}
	}
	migrations := registry.Migrations()
	if len(migrations) != 2 {
		t.Fatalf("migrations = %d, want 2", len(migrations))
	}
	sql := migrations[0].SQL
	for _, want := range []string{
		"CREATE TABLE IF NOT EXISTS objects",
		"CREATE TABLE IF NOT EXISTS fields",
		"CREATE TABLE IF NOT EXISTS records",
		"UNIQUE (workspace_id, slug)",
		"(object_id, field_key)",
		"field_type IN ('text', 'number', 'date', 'checkbox', 'select')",
	} {
		if !strings.Contains(sql, want) {
			t.Errorf("migration missing %q", want)
		}
	}
	if _, err := extension.NewRegistry([]extension.Extension{New()}, extension.Deps{}); err == nil {
		t.Fatal("expected registration without storage to fail")
	}
}

func TestObjectListCreateAndIsolation(t *testing.T) {
	repo := newMemoryRepository()
	h := newHandlers(repo, nil, slog.Default())

	req := testRequest(http.MethodGet, "/ext/custom-objects/", nil, "ws-1")
	rec := httptest.NewRecorder()
	h.list(rec, req)
	if rec.Code != http.StatusOK || !strings.Contains(rec.Body.String(), "Create object") || !strings.Contains(rec.Body.String(), "No custom objects yet") {
		t.Fatalf("empty list = %d body=%s", rec.Code, rec.Body.String())
	}

	req = testRequest(http.MethodPost, "/ext/custom-objects/objects",
		url.Values{"name": {"Vendors"}, "slug": {"Bad Slug"}, "csrf_token": {"csrf-test"}}, "ws-1")
	rec = httptest.NewRecorder()
	h.createObject(rec, req)
	if rec.Code != http.StatusBadRequest || !strings.Contains(rec.Body.String(), "Slug must use lowercase letters") {
		t.Fatalf("invalid object = %d body=%s", rec.Code, rec.Body.String())
	}
	if !strings.Contains(rec.Body.String(), `value="Bad Slug"`) {
		t.Fatal("invalid object form did not retain slug")
	}

	xssName := `<script>alert(1)</script>`
	objectID := createTestObject(t, h, "ws-1", xssName, "")
	object, err := repo.GetObject(context.Background(), "ws-1", objectID)
	if err != nil {
		t.Fatalf("GetObject: %v", err)
	}
	if object.Slug == "" || object.Slug != "script-alert-1-script" {
		t.Fatalf("derived slug = %q", object.Slug)
	}

	req = testRequest(http.MethodGet, "/ext/custom-objects/objects/"+objectID, nil, "ws-1")
	req.SetPathValue("id", objectID)
	rec = httptest.NewRecorder()
	h.detail(rec, req)
	if rec.Code != http.StatusOK {
		t.Fatalf("detail status = %d", rec.Code)
	}
	body := rec.Body.String()
	if strings.Contains(body, xssName) || !strings.Contains(body, "&lt;script&gt;alert(1)&lt;/script&gt;") {
		t.Fatalf("detail did not escape object name: %s", body)
	}

	createTestObject(t, h, "ws-1", "Tickets", "tickets")
	req = testRequest(http.MethodPost, "/ext/custom-objects/objects",
		url.Values{"name": {"Other Tickets"}, "slug": {"tickets"}}, "ws-1")
	rec = httptest.NewRecorder()
	h.createObject(rec, req)
	if rec.Code != http.StatusBadRequest || !strings.Contains(rec.Body.String(), "already exists") {
		t.Fatalf("duplicate object = %d body=%s", rec.Code, rec.Body.String())
	}

	// Every lookup and mutation is scoped by workspace.
	req = testRequest(http.MethodGet, "/ext/custom-objects/", nil, "ws-2")
	rec = httptest.NewRecorder()
	h.list(rec, req)
	if strings.Contains(rec.Body.String(), "Tickets") || strings.Contains(rec.Body.String(), "script-alert") {
		t.Fatal("workspace 2 list leaked workspace 1 objects")
	}

	req = testRequest(http.MethodGet, "/ext/custom-objects/objects/"+objectID, nil, "ws-2")
	req.SetPathValue("id", objectID)
	rec = httptest.NewRecorder()
	h.detail(rec, req)
	if rec.Code != http.StatusNotFound {
		t.Fatalf("cross-workspace detail = %d, want 404", rec.Code)
	}

	rec = addTestField(t, h, "ws-2", objectID, url.Values{"name": {"Secret"}, "field_type": {"text"}})
	if rec.Code != http.StatusNotFound {
		t.Fatalf("cross-workspace field create = %d, want 404", rec.Code)
	}

	req = testRequest(http.MethodPost, "/ext/custom-objects/objects/"+objectID+"/delete", url.Values{}, "ws-2")
	req.SetPathValue("id", objectID)
	rec = httptest.NewRecorder()
	h.deleteObject(rec, req)
	if rec.Code != http.StatusNotFound {
		t.Fatalf("cross-workspace object delete = %d, want 404", rec.Code)
	}

	req = testRequest(http.MethodPost, "/ext/custom-objects/objects/"+objectID+"/delete", url.Values{}, "ws-1")
	req.SetPathValue("id", objectID)
	rec = httptest.NewRecorder()
	h.deleteObject(rec, req)
	if rec.Code != http.StatusSeeOther {
		t.Fatalf("delete object = %d body=%s", rec.Code, rec.Body.String())
	}
	req = testRequest(http.MethodGet, "/ext/custom-objects/objects/"+objectID, nil, "ws-1")
	req.SetPathValue("id", objectID)
	rec = httptest.NewRecorder()
	h.detail(rec, req)
	if rec.Code != http.StatusNotFound {
		t.Fatalf("deleted object detail = %d, want 404", rec.Code)
	}
}

func TestFieldsAndRecordsLifecycle(t *testing.T) {
	repo := newMemoryRepository()
	h := newHandlers(repo, nil, slog.Default())
	workspaceID := "ws-1"
	objectID := createTestObject(t, h, workspaceID, "Tickets", "tickets")

	fields := []url.Values{
		{"name": {"Title"}, "field_type": {"text"}, "required": {"1"}},
		{"name": {"Amount"}, "type": {"number"}},
		{"name": {"Due Date"}, "field_type": {"date"}},
		{"name": {"Approved"}, "field_type": {"checkbox"}, "required": {"1"}},
		{"name": {"Status"}, "field_type": {"select"}, "options": {"Open, In Progress, Done"}, "required": {"1"}},
	}
	for _, form := range fields {
		rec := addTestField(t, h, workspaceID, objectID, form)
		if rec.Code != http.StatusSeeOther {
			t.Fatalf("create field %v = %d body=%s", form, rec.Code, rec.Body.String())
		}
	}
	storedFields, err := repo.ListFields(context.Background(), workspaceID, objectID)
	if err != nil || len(storedFields) != 5 {
		t.Fatalf("ListFields = %d, %v", len(storedFields), err)
	}
	keys := []string{}
	for _, field := range storedFields {
		keys = append(keys, field.FieldKey)
	}
	if got, want := strings.Join(keys, ","), "title,amount,due_date,approved,status"; got != want {
		t.Fatalf("field keys = %q, want %q", got, want)
	}

	rec := addTestField(t, h, workspaceID, objectID, url.Values{"name": {"Title"}, "field_type": {"text"}})
	if rec.Code != http.StatusBadRequest || !strings.Contains(rec.Body.String(), "already exists") {
		t.Fatalf("duplicate field = %d body=%s", rec.Code, rec.Body.String())
	}
	rec = addTestField(t, h, workspaceID, objectID, url.Values{"name": {"Score"}, "field_type": {"rating"}})
	if rec.Code != http.StatusBadRequest || !strings.Contains(rec.Body.String(), "Field type must be") {
		t.Fatalf("invalid field type = %d body=%s", rec.Code, rec.Body.String())
	}
	rec = addTestField(t, h, workspaceID, objectID, url.Values{"name": {"Stage"}, "field_type": {"select"}, "options": {" , "}})
	if rec.Code != http.StatusBadRequest || !strings.Contains(rec.Body.String(), "at least one option") {
		t.Fatalf("empty select options = %d body=%s", rec.Code, rec.Body.String())
	}

	postRecord := func(form url.Values) *httptest.ResponseRecorder {
		req := testRequest(http.MethodPost, "/ext/custom-objects/objects/"+objectID+"/records", form, workspaceID)
		req.SetPathValue("id", objectID)
		out := httptest.NewRecorder()
		h.createRecord(out, req)
		return out
	}

	bad := postRecord(url.Values{
		"csrf_token": {"csrf-test"}, "title": {""}, "amount": {"abc"},
		"due_date": {"2026-02-30"}, "approved": {"0"}, "status": {"Closed"},
	})
	badBody := bad.Body.String()
	if bad.Code != http.StatusBadRequest {
		t.Fatalf("invalid record status = %d, want 400", bad.Code)
	}
	for _, want := range []string{
		"Please correct the highlighted errors.",
		"This field is required.",
		"Enter a valid number.",
		"Enter a valid date in YYYY-MM-DD format.",
		"This checkbox must be checked.",
		"Choose one of the available options.",
		`value="abc"`,
		`value="2026-02-30"`,
	} {
		if !strings.Contains(badBody, want) {
			t.Errorf("invalid record body missing %q", want)
		}
	}
	if records, _ := repo.ListRecords(context.Background(), workspaceID, objectID); len(records) != 0 {
		t.Fatalf("invalid record was stored: %+v", records)
	}

	long := postRecord(url.Values{
		"title": {strings.Repeat("x", maxTextLength+1)}, "amount": {"5"},
		"due_date": {""}, "approved": {"1"}, "status": {"Done"},
	})
	if long.Code != http.StatusBadRequest || !strings.Contains(long.Body.String(), "Keep this value under 1000 characters.") {
		t.Fatalf("long text = %d body=%s", long.Code, long.Body.String())
	}

	good := postRecord(url.Values{
		"csrf_token": {"csrf-test"}, "title": {"Printer broken"}, "amount": {"12.50"},
		"due_date": {"2026-12-31"}, "approved": {"0", "1"}, "status": {"In Progress"},
	})
	if good.Code != http.StatusSeeOther {
		t.Fatalf("valid record = %d body=%s", good.Code, good.Body.String())
	}
	records, err := repo.ListRecords(context.Background(), workspaceID, objectID)
	if err != nil || len(records) != 1 {
		t.Fatalf("ListRecords = %d, %v", len(records), err)
	}
	record := records[0]
	if record.Data["title"] != "Printer broken" || record.Data["amount"] != float64(12.5) ||
		record.Data["due_date"] != "2026-12-31" || record.Data["approved"] != true ||
		record.Data["status"] != "In Progress" {
		t.Fatalf("stored record data = %+v", record.Data)
	}

	req := testRequest(http.MethodGet, "/ext/custom-objects/objects/"+objectID, nil, workspaceID)
	req.SetPathValue("id", objectID)
	rec = httptest.NewRecorder()
	h.detail(rec, req)
	if rec.Code != http.StatusOK {
		t.Fatalf("detail = %d body=%s", rec.Code, rec.Body.String())
	}
	for _, want := range []string{"Printer broken", "12.5", "2026-12-31", "Yes", "In Progress"} {
		if !strings.Contains(rec.Body.String(), want) {
			t.Errorf("detail body missing %q", want)
		}
	}

	// A record or field cannot be deleted through another object in the same workspace.
	otherObjectID := createTestObject(t, h, workspaceID, "Other", "other")
	req = testRequest(http.MethodPost, "/ext/custom-objects/objects/"+otherObjectID+"/records/"+record.ID+"/delete", url.Values{}, workspaceID)
	req.SetPathValue("id", otherObjectID)
	req.SetPathValue("recordID", record.ID)
	rec = httptest.NewRecorder()
	h.deleteRecord(rec, req)
	if rec.Code != http.StatusNotFound {
		t.Fatalf("wrong-object record delete = %d, want 404", rec.Code)
	}
	if _, err := repo.GetObject(context.Background(), workspaceID, objectID); err != nil {
		t.Fatalf("GetObject after rejected delete: %v", err)
	}

	req = testRequest(http.MethodPost, "/ext/custom-objects/objects/"+actionPath(objectID, "records", record.ID, "delete"), url.Values{}, workspaceID)
	req.SetPathValue("id", objectID)
	req.SetPathValue("recordID", record.ID)
	rec = httptest.NewRecorder()
	h.deleteRecord(rec, req)
	if rec.Code != http.StatusSeeOther {
		t.Fatalf("delete record = %d body=%s", rec.Code, rec.Body.String())
	}
	if records, _ := repo.ListRecords(context.Background(), workspaceID, objectID); len(records) != 0 {
		t.Fatalf("record still present after delete: %+v", records)
	}
	req = testRequest(http.MethodPost, "/ext/custom-objects/objects/"+objectID+"/records/"+record.ID+"/delete", url.Values{}, workspaceID)
	req.SetPathValue("id", objectID)
	req.SetPathValue("recordID", record.ID)
	rec = httptest.NewRecorder()
	h.deleteRecord(rec, req)
	if rec.Code != http.StatusNotFound {
		t.Fatalf("second record delete = %d, want 404", rec.Code)
	}

	fieldID := storedFields[0].ID
	req = testRequest(http.MethodPost, "/ext/custom-objects/objects/"+actionPath(otherObjectID, "fields", fieldID, "delete"), url.Values{}, workspaceID)
	req.SetPathValue("id", otherObjectID)
	req.SetPathValue("fieldID", fieldID)
	rec = httptest.NewRecorder()
	h.deleteField(rec, req)
	if rec.Code != http.StatusNotFound {
		t.Fatalf("wrong-object field delete = %d, want 404", rec.Code)
	}
	req = testRequest(http.MethodPost, "/ext/custom-objects/objects/"+actionPath(objectID, "fields", fieldID, "delete"), url.Values{}, workspaceID)
	req.SetPathValue("id", objectID)
	req.SetPathValue("fieldID", fieldID)
	rec = httptest.NewRecorder()
	h.deleteField(rec, req)
	if rec.Code != http.StatusSeeOther {
		t.Fatalf("delete field = %d body=%s", rec.Code, rec.Body.String())
	}
	if remaining, _ := repo.ListFields(context.Background(), workspaceID, objectID); len(remaining) != 4 {
		t.Fatalf("fields after delete = %d, want 4", len(remaining))
	}
}

func actionPath(parts ...string) string {
	escaped := make([]string, len(parts))
	for i, part := range parts {
		escaped[i] = url.PathEscape(part)
	}
	return strings.Join(escaped, "/")
}
