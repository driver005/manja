package customobjects

import (
	"context"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"net/url"
	"strings"
	"testing"

	"github.com/driver005/manja/pkg/extension"
)

func testRequestWithRole(method, target string, form url.Values, workspaceID, role string) *http.Request {
	var req *http.Request
	if form != nil {
		req = httptest.NewRequest(method, target, strings.NewReader(form.Encode()))
		req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	} else {
		req = httptest.NewRequest(method, target, nil)
	}
	info := extension.RequestInfo{
		WorkspaceID: workspaceID, WorkspaceName: "Test Workspace",
		UserID: "user-1", UserName: "Test User", CSRFToken: "csrf-test", Path: target,
		Role: role,
	}
	ctx := extension.WithRequestInfo(req.Context(), info)
	ctx = extension.WithPageRenderer(ctx, testRenderer{})
	return req.WithContext(ctx)
}

func newPermissionTestEnv(t *testing.T) (*handlers, Repository, string) {
	t.Helper()
	repo := newMemoryRepository()
	h := newHandlers(repo, nil, slog.Default())
	req := testRequest(http.MethodGet, "/ext/custom-objects/", nil, "ws-1")
	rec := httptest.NewRecorder()
	h.list(rec, req)
	if rec.Code != http.StatusOK {
		t.Fatalf("list status = %d", rec.Code)
	}
	objectID := createTestObject(t, h, "ws-1", "Tickets", "tickets")
	ctx := context.Background()
	fields := []fieldInput{
		{Name: "Public", FieldKey: "public", Type: "text"},
		{Name: "Secret", FieldKey: "secret", Type: "text", ReadRoles: []string{"admin"}, WriteRoles: []string{"admin"}},
		{Name: "MemberOnly", FieldKey: "member_only", Type: "text", ReadRoles: []string{"member"}, WriteRoles: []string{"member"}},
	}
	for _, input := range fields {
		if _, err := repo.CreateField(ctx, "ws-1", objectID, input); err != nil {
			t.Fatalf("CreateField %s: %v", input.FieldKey, err)
		}
	}
	return h, repo, objectID
}

func TestDetailFieldReadFiltering(t *testing.T) {
	h, _, objectID := newPermissionTestEnv(t)
	req := testRequestWithRole(http.MethodGet, "/ext/custom-objects/objects/"+objectID, nil, "ws-1", "member")
	req.SetPathValue("id", objectID)
	rec := httptest.NewRecorder()
	h.detail(rec, req)
	if rec.Code != http.StatusOK {
		t.Fatalf("detail status = %d body=%s", rec.Code, rec.Body.String())
	}
	body := rec.Body.String()
	if !strings.Contains(body, "Public") || !strings.Contains(body, "MemberOnly") {
		t.Fatalf("detail for member should show public and member_only fields: %s", body)
	}
	if strings.Contains(body, "Secret") {
		t.Fatalf("detail for member should hide secret field: %s", body)
	}
}

func TestDetailFieldReadFilteringAdmin(t *testing.T) {
	h, _, objectID := newPermissionTestEnv(t)
	req := testRequestWithRole(http.MethodGet, "/ext/custom-objects/objects/"+objectID, nil, "ws-1", "admin")
	req.SetPathValue("id", objectID)
	rec := httptest.NewRecorder()
	h.detail(rec, req)
	if rec.Code != http.StatusOK {
		t.Fatalf("detail status = %d", rec.Code)
	}
	body := rec.Body.String()
	for _, name := range []string{"Public", "Secret"} {
		if !strings.Contains(body, name) {
			t.Fatalf("admin detail should show %s: %s", name, body)
		}
	}
	// Schema management table still lists every field for admins, but the record
	// table and record form must respect field read/write roles.
	if strings.Contains(body, `name="member_only"`) {
		t.Fatalf("admin record form should not offer non-writable member_only field: %s", body)
	}
	if !strings.Contains(body, "<strong>MemberOnly</strong>") {
		t.Fatalf("admin schema table should list all fields for management")
	}
}

func TestRecordFormWriteFiltering(t *testing.T) {
	h, repo, objectID := newPermissionTestEnv(t)
	// A record with values for all three fields.
	if _, err := repo.CreateRecord(context.Background(), "ws-1", objectID, map[string]any{
		"public": "hello", "secret": "hidden", "member_only": "visible",
	}); err != nil {
		t.Fatalf("CreateRecord: %v", err)
	}
	req := testRequestWithRole(http.MethodGet, "/ext/custom-objects/objects/"+objectID, nil, "ws-1", "member")
	req.SetPathValue("id", objectID)
	rec := httptest.NewRecorder()
	h.detail(rec, req)
	if rec.Code != http.StatusOK {
		t.Fatalf("detail status = %d", rec.Code)
	}
	body := rec.Body.String()
	if !strings.Contains(body, `name="public"`) {
		t.Fatalf("member record form should include writable field public: %s", body)
	}
	if !strings.Contains(body, `name="member_only"`) {
		t.Fatalf("member record form should include writable field member_only: %s", body)
	}
	if strings.Contains(body, `name="secret"`) {
		t.Fatalf("member record form should exclude non-writable field secret: %s", body)
	}
	if strings.Contains(body, "Secret") {
		t.Fatalf("member detail should hide secret field values: %s", body)
	}
}

func TestCreateRecordRejectsNonWritableField(t *testing.T) {
	h, repo, objectID := newPermissionTestEnv(t)
	form := url.Values{}
	form.Set("public", "hello")
	form.Set("secret", "sneaky")
	req := testRequestWithRole(http.MethodPost, "/ext/custom-objects/objects/"+objectID+"/records", form, "ws-1", "member")
	req.SetPathValue("id", objectID)
	rec := httptest.NewRecorder()
	h.createRecord(rec, req)
	if rec.Code != http.StatusBadRequest {
		t.Fatalf("create record status = %d, want 400: %s", rec.Code, rec.Body.String())
	}
	if !strings.Contains(rec.Body.String(), "cannot be written by your role") {
		t.Fatalf("expected non-writable field rejection, got: %s", rec.Body.String())
	}
	records, err := repo.ListRecords(context.Background(), "ws-1", objectID)
	if err != nil {
		t.Fatalf("ListRecords: %v", err)
	}
	if len(records) != 0 {
		t.Fatalf("record should not have been created: %+v", records)
	}
}

func TestCreateRecordAllowsWritableFields(t *testing.T) {
	h, repo, objectID := newPermissionTestEnv(t)
	form := url.Values{}
	form.Set("public", "hello")
	form.Set("member_only", "member value")
	req := testRequestWithRole(http.MethodPost, "/ext/custom-objects/objects/"+objectID+"/records", form, "ws-1", "member")
	req.SetPathValue("id", objectID)
	rec := httptest.NewRecorder()
	h.createRecord(rec, req)
	if rec.Code != http.StatusSeeOther {
		t.Fatalf("create record status = %d, want 303: %s", rec.Code, rec.Body.String())
	}
	records, err := repo.ListRecords(context.Background(), "ws-1", objectID)
	if err != nil || len(records) != 1 {
		t.Fatalf("records = %+v, %v", records, err)
	}
	if _, ok := records[0].Data["secret"]; ok {
		t.Fatalf("secret should not be in record data: %+v", records[0].Data)
	}
}
