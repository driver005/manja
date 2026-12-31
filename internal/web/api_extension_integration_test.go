package web_test

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/driver005/manja/extensions/apitokens"
	"github.com/driver005/manja/extensions/customobjects"
	"github.com/driver005/manja/internal/extensionhost"
	"github.com/driver005/manja/internal/store"
	webapp "github.com/driver005/manja/internal/web"
	"github.com/driver005/manja/pkg/extension"
)

func issueAPIToken(t *testing.T, pool *pgxpool.Pool, workspaceID, userID string, scopes ...string) string {
	t.Helper()
	raw, hash, prefix, err := apitokens.GenerateToken()
	if err != nil {
		t.Fatalf("generate api token: %v", err)
	}
	if _, err := pool.Exec(context.Background(), `
		INSERT INTO ext_api.api_tokens (workspace_id, user_id, name, prefix, token_hash, scopes)
		VALUES ($1, $2, $3, $4, $5, $6)`,
		workspaceID, userID, "integration", prefix, hash, scopes); err != nil {
		t.Fatalf("insert api token: %v", err)
	}
	return raw
}

func apiCall(t *testing.T, serverURL, method, path, token, body string) (int, []byte) {
	t.Helper()
	var reader io.Reader
	if body != "" {
		reader = strings.NewReader(body)
	}
	req, err := http.NewRequest(method, serverURL+path, reader)
	if err != nil {
		t.Fatalf("build api request: %v", err)
	}
	if token != "" {
		req.Header.Set("Authorization", "Bearer "+token)
	}
	if body != "" {
		req.Header.Set("Content-Type", "application/json")
	}
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatalf("api request %s %s: %v", method, path, err)
	}
	defer resp.Body.Close()
	payload, err := io.ReadAll(resp.Body)
	if err != nil {
		t.Fatalf("read api response: %v", err)
	}
	return resp.StatusCode, payload
}

func TestExtensionJSONAPIRecordsAndCustomObjects(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	host := extensionhost.NewHost(st)
	registry, err := extension.NewRegistry([]extension.Extension{customobjects.New(), apitokens.New()}, host.Deps())
	if err != nil {
		t.Fatalf("build registry: %v", err)
	}
	if err := extensionhost.Migrate(context.Background(), pool, registry); err != nil {
		t.Fatalf("migrate extensions: %v", err)
	}
	handler, err := webapp.New(st, webapp.Options{Extensions: registry})
	if err != nil {
		t.Fatalf("build web server: %v", err)
	}
	server := httptest.NewServer(handler.Handler())
	defer server.Close()

	stamp := time.Now().UnixNano()
	clientA := newHTTPClient(t)
	identityA := signup(t, server.URL, clientA, st, "API Owner",
		fmt.Sprintf("api-owner-%d@manja.test", stamp), "API Workspace", "test-password")
	clientB := newHTTPClient(t)
	identityB := signup(t, server.URL, clientB, st, "Other API Owner",
		fmt.Sprintf("api-other-%d@manja.test", stamp), "Other API Workspace", "test-password")
	ctx := context.Background()
	for _, workspaceID := range []string{identityA.Workspace.ID, identityB.Workspace.ID} {
		if err := st.SetExtensionEnabled(ctx, workspaceID, "api", true); err != nil {
			t.Fatalf("enable API extension: %v", err)
		}
	}

	// Seed a custom object with typed fields directly, mirroring the extension's
	// schema, then exercise it through the bearer-token JSON API.
	var objectID string
	if err := pool.QueryRow(ctx, `
		INSERT INTO ext_custom_objects.objects (workspace_id, name, slug)
		VALUES ($1, 'Service tickets', 'service-tickets') RETURNING id::text`, identityA.Workspace.ID).Scan(&objectID); err != nil {
		t.Fatalf("insert custom object: %v", err)
	}
	if _, err := pool.Exec(ctx, `
		INSERT INTO ext_custom_objects.fields (workspace_id, object_id, name, field_key, field_type, options, required, position)
		VALUES
		  ($1, $2, 'Status', 'status', 'select', '["Open","Done"]'::jsonb, true, 0),
		  ($1, $2, 'Summary', 'summary', 'text', '[]'::jsonb, true, 1),
		  ($1, $2, 'Cost', 'cost', 'number', '[]'::jsonb, false, 2)`,
		identityA.Workspace.ID, objectID); err != nil {
		t.Fatalf("insert custom fields: %v", err)
	}

	readTokenA := issueAPIToken(t, pool, identityA.Workspace.ID, identityA.User.ID, "read")
	writeTokenA := issueAPIToken(t, pool, identityA.Workspace.ID, identityA.User.ID, "write")
	readWriteTokenA := issueAPIToken(t, pool, identityA.Workspace.ID, identityA.User.ID, "read", "write")
	readWriteTokenB := issueAPIToken(t, pool, identityB.Workspace.ID, identityB.User.ID, "read", "write")

	status, body := apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/custom-objects", readTokenA, "")
	if status != http.StatusOK {
		t.Fatalf("list custom objects status=%d body=%s", status, body)
	}
	var objects struct {
		Data []extension.CustomObject `json:"data"`
	}
	if err := json.Unmarshal(body, &objects); err != nil || len(objects.Data) != 1 ||
		objects.Data[0].Slug != "service-tickets" || len(objects.Data[0].Fields) != 3 {
		t.Fatalf("custom objects = %+v err=%v", objects.Data, err)
	}
	if status, _ := apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/custom-objects", writeTokenA, ""); status != http.StatusForbidden {
		t.Fatalf("write-only list custom objects status=%d, want 403", status)
	}
	if status, _ := apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/custom-objects", "", ""); status != http.StatusUnauthorized {
		t.Fatalf("anonymous list custom objects status=%d, want 401", status)
	}

	status, body = apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/custom-objects", readWriteTokenB, "")
	if status != http.StatusOK || strings.Contains(string(body), "service-tickets") {
		t.Fatalf("other workspace list custom objects = %d %s", status, body)
	}

	status, body = apiCall(t, server.URL, http.MethodPost, "/ext/api/v1/custom-objects/service-tickets/records", readWriteTokenA,
		`{"status":"Open","summary":"Printer jam","cost":12.5}`)
	if status != http.StatusCreated {
		t.Fatalf("create custom record status=%d body=%s", status, body)
	}
	var created extension.CustomObjectRecord
	if err := json.Unmarshal(body, &created); err != nil || created.ID == "" || created.ObjectSlug != "service-tickets" {
		t.Fatalf("created record = %+v err=%v", created, err)
	}
	if created.Data["status"] != "Open" || created.Data["summary"] != "Printer jam" || created.Data["cost"] != 12.5 {
		t.Fatalf("created record data = %#v", created.Data)
	}
	for _, bad := range []string{
		`{"summary":"missing required status"}`,
		`{"status":"Invalid","summary":"bad option"}`,
		`{"status":"Open","summary":"unknown extra","extra":"x"}`,
		`{"status":"Open","summary":"bad cost","cost":"cheap"}`,
		`[]`,
	} {
		if status, payload := apiCall(t, server.URL, http.MethodPost, "/ext/api/v1/custom-objects/service-tickets/records", readWriteTokenA, bad); status != http.StatusBadRequest {
			t.Fatalf("invalid custom record %s status=%d body=%s, want 400", bad, status, payload)
		}
	}
	if status, _ := apiCall(t, server.URL, http.MethodPost, "/ext/api/v1/custom-objects/service-tickets/records", readTokenA,
		`{"status":"Open","summary":"nope"}`); status != http.StatusForbidden {
		t.Fatalf("read token create status=%d, want 403", status)
	}
	if status, _ := apiCall(t, server.URL, http.MethodPost, "/ext/api/v1/custom-objects/service-tickets/records", readWriteTokenB,
		`{"status":"Open","summary":"intrusion"}`); status != http.StatusNotFound {
		t.Fatalf("cross-workspace create status=%d, want 404", status)
	}

	status, body = apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/custom-objects/service-tickets/records?limit=2", readTokenA, "")
	if status != http.StatusOK {
		t.Fatalf("list custom records status=%d body=%s", status, body)
	}
	var list struct {
		Data []extension.CustomObjectRecord `json:"data"`
	}
	if err := json.Unmarshal(body, &list); err != nil || len(list.Data) != 1 || list.Data[0].ID != created.ID {
		t.Fatalf("custom records = %+v err=%v", list.Data, err)
	}
	if status, _ := apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/custom-objects/service-tickets/records?limit=0", readTokenA, ""); status != http.StatusBadRequest {
		t.Fatalf("invalid limit status=%d, want 400", status)
	}
	if status, _ := apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/custom-objects/missing/records", readTokenA, ""); status != http.StatusNotFound {
		t.Fatalf("missing object list status=%d, want 404", status)
	}

	recordPath := "/ext/api/v1/custom-objects/service-tickets/records/" + created.ID
	status, body = apiCall(t, server.URL, http.MethodGet, recordPath, readTokenA, "")
	if status != http.StatusOK {
		t.Fatalf("get custom record status=%d body=%s", status, body)
	}
	if err := json.Unmarshal(body, &list.Data[0]); err != nil || list.Data[0].ID != created.ID {
		t.Fatalf("get custom record body=%s err=%v", body, err)
	}
	status, body = apiCall(t, server.URL, http.MethodPatch, recordPath, readWriteTokenA, `{"status":"Done"}`)
	if status != http.StatusOK {
		t.Fatalf("patch custom record status=%d body=%s", status, body)
	}
	var patched extension.CustomObjectRecord
	if err := json.Unmarshal(body, &patched); err != nil || patched.Data["status"] != "Done" || patched.Data["summary"] != "Printer jam" {
		t.Fatalf("patched record = %+v err=%v", patched, err)
	}
	if status, _ := apiCall(t, server.URL, http.MethodPut, recordPath, writeTokenA, `{"status":"Open"}`); status != http.StatusOK {
		t.Fatalf("write token put status=%d, want 200", status)
	}
	if status, _ := apiCall(t, server.URL, http.MethodPatch, recordPath, readTokenA, `{"status":"Open"}`); status != http.StatusForbidden {
		t.Fatalf("read token patch status=%d, want 403", status)
	}
	if status, _ := apiCall(t, server.URL, http.MethodGet, recordPath, readWriteTokenB, ""); status != http.StatusNotFound {
		t.Fatalf("cross-workspace get custom record status=%d, want 404", status)
	}
	if status, _ := apiCall(t, server.URL, http.MethodDelete, recordPath, readWriteTokenB, ""); status != http.StatusNotFound {
		t.Fatalf("cross-workspace delete custom record status=%d, want 404", status)
	}
	if status, body := apiCall(t, server.URL, http.MethodDelete, recordPath, readWriteTokenA, ""); status != http.StatusNoContent {
		t.Fatalf("delete custom record status=%d body=%s", status, body)
	}
	if status, _ := apiCall(t, server.URL, http.MethodGet, recordPath, readTokenA, ""); status != http.StatusNotFound {
		t.Fatalf("deleted custom record status=%d, want 404", status)
	}

	// Core record update and archive endpoints reuse the same workspace-scoped
	// store semantics as the CRM UI.
	companyID, err := st.CreateCompany(ctx, identityA.Workspace.ID, identityA.User.ID, store.CompanyInput{
		Name: "API Co", Domain: "api.test",
	})
	if err != nil {
		t.Fatalf("create company: %v", err)
	}
	companyPath := "/ext/api/v1/companies/" + companyID
	status, body = apiCall(t, server.URL, http.MethodPatch, companyPath, readWriteTokenA,
		`{"name":"API Co Updated","industry":"Software","custom_fields":{"tier":"enterprise"}}`)
	if status != http.StatusOK {
		t.Fatalf("patch company status=%d body=%s", status, body)
	}
	var updated extension.Record
	if err := json.Unmarshal(body, &updated); err != nil || updated.Title != "API Co Updated" ||
		updated.Fields["domain"] != "api.test" || updated.Fields["industry"] != "Software" {
		t.Fatalf("updated company = %+v err=%v", updated, err)
	}
	if custom, ok := updated.Fields["custom_fields"].(map[string]any); !ok || custom["tier"] != "enterprise" {
		t.Fatalf("updated company custom fields = %#v", updated.Fields["custom_fields"])
	}
	status, body = apiCall(t, server.URL, http.MethodGet, companyPath, readTokenA, "")
	if status != http.StatusOK || !strings.Contains(string(body), "API Co Updated") {
		t.Fatalf("get updated company status=%d body=%s", status, body)
	}
	if status, _ := apiCall(t, server.URL, http.MethodPatch, companyPath, readTokenA, `{"name":"Nope"}`); status != http.StatusForbidden {
		t.Fatalf("read token patch company status=%d, want 403", status)
	}
	if status, _ := apiCall(t, server.URL, http.MethodPatch, companyPath, readWriteTokenA, `{"bogus":1}`); status != http.StatusBadRequest {
		t.Fatalf("invalid company field status=%d, want 400", status)
	}
	if status, _ := apiCall(t, server.URL, http.MethodPut, companyPath, readWriteTokenA, `[]`); status != http.StatusBadRequest {
		t.Fatalf("array company body status=%d, want 400", status)
	}
	if status, _ := apiCall(t, server.URL, http.MethodPatch, "/ext/api/v1/companies/not-a-uuid", readWriteTokenA, `{"name":"Missing"}`); status != http.StatusNotFound {
		t.Fatalf("invalid company id status=%d, want 404", status)
	}
	if status, _ := apiCall(t, server.URL, http.MethodPatch, companyPath, readWriteTokenB, `{"name":"Intrusion"}`); status != http.StatusNotFound {
		t.Fatalf("cross-workspace company patch status=%d, want 404", status)
	}
	if status, _ := apiCall(t, server.URL, http.MethodDelete, companyPath, readWriteTokenB, ""); status != http.StatusNotFound {
		t.Fatalf("cross-workspace company delete status=%d, want 404", status)
	}
	if status, body := apiCall(t, server.URL, http.MethodDelete, companyPath, readWriteTokenA, ""); status != http.StatusNoContent {
		t.Fatalf("delete company status=%d body=%s", status, body)
	}
	if status, _ := apiCall(t, server.URL, http.MethodGet, companyPath, readTokenA, ""); status != http.StatusNotFound {
		t.Fatalf("deleted company status=%d, want 404", status)
	}
	if _, err := st.GetCompany(ctx, identityA.Workspace.ID, companyID); !errors.Is(err, store.ErrNotFound) {
		t.Fatalf("archived company lookup err = %v, want not found", err)
	}

	// Disabling the API extension makes existing tokens return not found.
	if err := st.SetExtensionEnabled(ctx, identityA.Workspace.ID, "api", false); err != nil {
		t.Fatalf("disable API extension: %v", err)
	}
	if status, _ := apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/custom-objects", readTokenA, ""); status != http.StatusNotFound {
		t.Fatalf("disabled API list status=%d, want 404", status)
	}
}

func TestExtensionJSONAPINotesAndTasks(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	host := extensionhost.NewHost(st)
	registry, err := extension.NewRegistry([]extension.Extension{customobjects.New(), apitokens.New()}, host.Deps())
	if err != nil {
		t.Fatalf("build registry: %v", err)
	}
	if err := extensionhost.Migrate(context.Background(), pool, registry); err != nil {
		t.Fatalf("migrate extensions: %v", err)
	}
	handler, err := webapp.New(st, webapp.Options{Extensions: registry})
	if err != nil {
		t.Fatalf("build web server: %v", err)
	}
	server := httptest.NewServer(handler.Handler())
	defer server.Close()

	stamp := time.Now().UnixNano()
	clientA := newHTTPClient(t)
	identityA := signup(t, server.URL, clientA, st, "API Owner",
		fmt.Sprintf("api-owner-%d@manja.test", stamp), "API Workspace", "test-password")
	clientB := newHTTPClient(t)
	identityB := signup(t, server.URL, clientB, st, "Other API Owner",
		fmt.Sprintf("api-other-%d@manja.test", stamp), "Other API Workspace", "test-password")
	ctx := context.Background()
	for _, workspaceID := range []string{identityA.Workspace.ID, identityB.Workspace.ID} {
		if err := st.SetExtensionEnabled(ctx, workspaceID, "api", true); err != nil {
			t.Fatalf("enable API extension: %v", err)
		}
	}

	readTokenA := issueAPIToken(t, pool, identityA.Workspace.ID, identityA.User.ID, "read")
	writeTokenA := issueAPIToken(t, pool, identityA.Workspace.ID, identityA.User.ID, "write")
	_ = issueAPIToken(t, pool, identityA.Workspace.ID, identityA.User.ID, "read", "write")
	readWriteTokenB := issueAPIToken(t, pool, identityB.Workspace.ID, identityB.User.ID, "read", "write")

	// Create a company to attach notes/tasks to
	companyID, err := st.CreateCompany(ctx, identityA.Workspace.ID, identityA.User.ID, store.CompanyInput{
		Name: "Note Task Co", Domain: "notetask.test",
	})
	if err != nil {
		t.Fatalf("create company: %v", err)
	}

	// Create some notes and tasks directly via store for listing tests
	for i := 0; i < 3; i++ {
		_, err = st.CreateNote(ctx, identityA.Workspace.ID, identityA.User.ID, "company", companyID, fmt.Sprintf("Note %d", i+1))
		if err != nil {
			t.Fatalf("create note %d: %v", i, err)
		}
	}
	for i := 0; i < 3; i++ {
		due := time.Date(2026, 3, 1+i, 0, 0, 0, 0, time.UTC)
		_, err = st.CreateTask(ctx, identityA.Workspace.ID, identityA.User.ID, store.TaskInput{
			Title:       fmt.Sprintf("Task %d", i+1),
			Description: fmt.Sprintf("Description %d", i+1),
			DueDate:     &due,
			RelatedType: "company",
			RelatedID:   companyID,
		})
		if err != nil {
			t.Fatalf("create task %d: %v", i, err)
		}
	}

	// --- Notes tests ---

	// List notes with pagination
	status, body := apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/notes?limit=2&offset=0", readTokenA, "")
	if status != http.StatusOK {
		t.Fatalf("list notes status=%d body=%s", status, body)
	}
	var list struct {
		Data []extension.NoteRecord `json:"data"`
		Meta struct {
			Limit  int `json:"limit"`
			Offset int `json:"offset"`
			Count  int `json:"count"`
		} `json:"meta"`
	}
	if err := json.Unmarshal(body, &list); err != nil || len(list.Data) != 2 || list.Meta.Count != 3 || list.Meta.Limit != 2 || list.Meta.Offset != 0 {
		t.Fatalf("list notes = %+v meta=%+v err=%v", list.Data, list.Meta, err)
	}

	// List notes with company filter
	status, body = apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/notes?company_id="+companyID, readTokenA, "")
	if status != http.StatusOK {
		t.Fatalf("list notes by company status=%d body=%s", status, body)
	}
	if err := json.Unmarshal(body, &list); err != nil || len(list.Data) != 3 {
		t.Fatalf("filtered notes = %+v err=%v", list.Data, err)
	}

	// List notes with search
	status, body = apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/notes?search=Note+2", readTokenA, "")
	if status != http.StatusOK {
		t.Fatalf("search notes status=%d body=%s", status, body)
	}
	if err := json.Unmarshal(body, &list); err != nil || len(list.Data) != 1 || !strings.Contains(list.Data[0].Body, "Note 2") {
		t.Fatalf("search notes = %+v err=%v", list.Data, err)
	}

	// Get single note
	noteID := list.Data[0].ID
	status, body = apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/notes/"+noteID, readTokenA, "")
	if status != http.StatusOK {
		t.Fatalf("get note status=%d body=%s", status, body)
	}
	var note extension.NoteRecord
	if err := json.Unmarshal(body, &note); err != nil || note.ID != noteID {
		t.Fatalf("get note = %+v err=%v", note, err)
	}

	// Update note (write scope required)
	status, body = apiCall(t, server.URL, http.MethodPatch, "/ext/api/v1/notes/"+noteID, writeTokenA, `{"body":"Updated via API"}`)
	if status != http.StatusOK {
		t.Fatalf("patch note status=%d body=%s", status, body)
	}
	if err := json.Unmarshal(body, &note); err != nil || note.Body != "Updated via API" {
		t.Fatalf("updated note = %+v err=%v", note, err)
	}

	// Read scope cannot update
	if status, _ := apiCall(t, server.URL, http.MethodPatch, "/ext/api/v1/notes/"+noteID, readTokenA, `{"body":"Nope"}`); status != http.StatusForbidden {
		t.Fatalf("read token patch note status=%d, want 403", status)
	}

	// Delete note
	status, body = apiCall(t, server.URL, http.MethodDelete, "/ext/api/v1/notes/"+noteID, writeTokenA, "")
	if status != http.StatusNoContent {
		t.Fatalf("delete note status=%d body=%s", status, body)
	}
	// Verify deleted
	if status, _ := apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/notes/"+noteID, readTokenA, ""); status != http.StatusNotFound {
		t.Fatalf("deleted note still accessible status=%d", status)
	}

	// Cross-workspace isolation
	status, body = apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/notes", readWriteTokenB, "")
	if status != http.StatusOK {
		t.Fatalf("other workspace list notes status=%d", status)
	}
	if err := json.Unmarshal(body, &list); err != nil || len(list.Data) != 0 {
		t.Fatalf("other workspace notes not empty = %+v err=%v", list.Data, err)
	}

	// --- Tasks tests ---

	// List tasks with pagination
	status, body = apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/tasks?limit=2&offset=0", readTokenA, "")
	if status != http.StatusOK {
		t.Fatalf("list tasks status=%d body=%s", status, body)
	}
	var taskList struct {
		Data []extension.TaskRecord `json:"data"`
		Meta struct {
			Limit  int `json:"limit"`
			Offset int `json:"offset"`
			Count  int `json:"count"`
		} `json:"meta"`
	}
	if err := json.Unmarshal(body, &taskList); err != nil || len(taskList.Data) != 2 || taskList.Meta.Count != 3 || taskList.Meta.Limit != 2 || taskList.Meta.Offset != 0 {
		t.Fatalf("list tasks = %+v meta=%+v err=%v", taskList.Data, taskList.Meta, err)
	}

	// List tasks with status filter
	status, body = apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/tasks?status=open", readTokenA, "")
	if status != http.StatusOK {
		t.Fatalf("list open tasks status=%d body=%s", status, body)
	}
	if err := json.Unmarshal(body, &taskList); err != nil || len(taskList.Data) != 3 {
		t.Fatalf("open tasks = %+v err=%v", taskList.Data, err)
	}
	for _, task := range taskList.Data {
		if task.Status != "open" {
			t.Fatalf("task %s not open: %s", task.ID, task.Status)
		}
	}

	// List tasks with related filter
	status, body = apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/tasks?related_type=company&related_id="+companyID, readTokenA, "")
	if status != http.StatusOK {
		t.Fatalf("list tasks by related status=%d body=%s", status, body)
	}
	if err := json.Unmarshal(body, &taskList); err != nil || len(taskList.Data) != 3 {
		t.Fatalf("related tasks = %+v err=%v", taskList.Data, err)
	}

	// List tasks with search
	status, body = apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/tasks?search=Task+2", readTokenA, "")
	if status != http.StatusOK {
		t.Fatalf("search tasks status=%d body=%s", status, body)
	}
	if err := json.Unmarshal(body, &taskList); err != nil || len(taskList.Data) != 1 || !strings.Contains(taskList.Data[0].Title, "Task 2") {
		t.Fatalf("search tasks = %+v err=%v", taskList.Data, err)
	}

	// Get single task
	taskID := taskList.Data[0].ID
	status, body = apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/tasks/"+taskID, readTokenA, "")
	if status != http.StatusOK {
		t.Fatalf("get task status=%d body=%s", status, body)
	}
	var task extension.TaskRecord
	if err := json.Unmarshal(body, &task); err != nil || task.ID != taskID {
		t.Fatalf("get task = %+v err=%v", task, err)
	}

	// Update task (write scope required)
	status, body = apiCall(t, server.URL, http.MethodPatch, "/ext/api/v1/tasks/"+taskID, writeTokenA, `{"title":"Updated via API","description":"New desc","due_date":"2026-05-01"}`)
	if status != http.StatusOK {
		t.Fatalf("patch task status=%d body=%s", status, body)
	}
	if err := json.Unmarshal(body, &task); err != nil || task.Title != "Updated via API" || task.Description != "New desc" || task.DueDate == nil || task.DueDate.Format("2006-01-02") != "2026-05-01" {
		t.Fatalf("updated task = %+v err=%v", task, err)
	}

	// Complete task via completed field
	status, body = apiCall(t, server.URL, http.MethodPatch, "/ext/api/v1/tasks/"+taskID, writeTokenA, `{"completed":true}`)
	if status != http.StatusOK {
		t.Fatalf("complete task status=%d body=%s", status, body)
	}
	if err := json.Unmarshal(body, &task); err != nil || task.Status != "done" || task.CompletedAt == nil {
		t.Fatalf("completed task = %+v err=%v", task, err)
	}

	// Reopen task
	status, body = apiCall(t, server.URL, http.MethodPatch, "/ext/api/v1/tasks/"+taskID, writeTokenA, `{"completed":false}`)
	if status != http.StatusOK {
		t.Fatalf("reopen task status=%d body=%s", status, body)
	}
	task = extension.TaskRecord{}
	if err := json.Unmarshal(body, &task); err != nil || task.Status != "open" || task.CompletedAt != nil {
		t.Fatalf("reopened task = %+v err=%v", task, err)
	}

	// Clear due_date
	status, body = apiCall(t, server.URL, http.MethodPatch, "/ext/api/v1/tasks/"+taskID, writeTokenA, `{"due_date":""}`)
	if status != http.StatusOK {
		t.Fatalf("clear due_date status=%d body=%s", status, body)
	}
	task = extension.TaskRecord{}
	if err := json.Unmarshal(body, &task); err != nil || task.DueDate != nil {
		t.Fatalf("cleared due_date task = %+v err=%v", task, err)
	}

	// Read scope cannot update
	if status, _ := apiCall(t, server.URL, http.MethodPatch, "/ext/api/v1/tasks/"+taskID, readTokenA, `{"title":"Nope"}`); status != http.StatusForbidden {
		t.Fatalf("read token patch task status=%d, want 403", status)
	}

	// Validation errors
	for _, bad := range []string{
		`{"title":""}`,
		`{"due_date":"01-05-2026"}`,
		`{"completed":"yes"}`,
		`{"related_type":"deal","related_id":"` + companyID + `"}`,
	} {
		if status, _ := apiCall(t, server.URL, http.MethodPatch, "/ext/api/v1/tasks/"+taskID, writeTokenA, bad); status != http.StatusBadRequest {
			t.Fatalf("invalid task update %s status=%d, want 400", bad, status)
		}
	}

	// Delete task
	status, body = apiCall(t, server.URL, http.MethodDelete, "/ext/api/v1/tasks/"+taskID, writeTokenA, "")
	if status != http.StatusNoContent {
		t.Fatalf("delete task status=%d body=%s", status, body)
	}
	// Verify deleted
	if status, _ := apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/tasks/"+taskID, readTokenA, ""); status != http.StatusNotFound {
		t.Fatalf("deleted task still accessible status=%d", status)
	}

	// Cross-workspace isolation
	status, body = apiCall(t, server.URL, http.MethodGet, "/ext/api/v1/tasks", readWriteTokenB, "")
	if status != http.StatusOK {
		t.Fatalf("other workspace list tasks status=%d", status)
	}
	if err := json.Unmarshal(body, &taskList); err != nil || len(taskList.Data) != 0 {
		t.Fatalf("other workspace tasks not empty = %+v err=%v", taskList.Data, err)
	}


}
