package apitokens

import (
	"context"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"net/http/httptest"
	"net/url"
	"strings"
	"testing"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"

	"github.com/driver005/manja/pkg/extension"
)

var testNow = time.Date(2026, 1, 2, 3, 4, 5, 0, time.UTC)

type fakeTokenStore struct {
	tokens map[string]Token
	order  []string
	nextID int
}

func newFakeTokenStore() *fakeTokenStore {
	return &fakeTokenStore{tokens: map[string]Token{}}
}

func (s *fakeTokenStore) ListTokens(_ context.Context, workspaceID string) ([]Token, error) {
	result := make([]Token, 0)
	for i := len(s.order) - 1; i >= 0; i-- {
		token := s.tokens[s.order[i]]
		if token.WorkspaceID == workspaceID {
			result = append(result, token)
		}
	}
	return result, nil
}

func (s *fakeTokenStore) CreateToken(_ context.Context, token Token) (Token, error) {
	if token.ID == "" {
		s.nextID++
		token.ID = "token-" + string(rune('0'+s.nextID))
	}
	if token.CreatedAt.IsZero() {
		token.CreatedAt = testNow
	}
	s.tokens[token.ID] = token
	s.order = append(s.order, token.ID)
	return token, nil
}

func (s *fakeTokenStore) LookupActiveToken(_ context.Context, tokenHash string) (Token, error) {
	for _, token := range s.tokens {
		if token.TokenHash == tokenHash && token.RevokedAt == nil {
			return token, nil
		}
	}
	return Token{}, ErrTokenNotFound
}

func (s *fakeTokenStore) TouchToken(_ context.Context, id string, at time.Time) error {
	token, ok := s.tokens[id]
	if !ok || token.RevokedAt != nil {
		return nil
	}
	when := at
	token.LastUsedAt = &when
	s.tokens[id] = token
	return nil
}

func (s *fakeTokenStore) RevokeToken(_ context.Context, workspaceID, id string, at time.Time) (bool, error) {
	token, ok := s.tokens[id]
	if !ok || token.WorkspaceID != workspaceID || token.RevokedAt != nil {
		return false, nil
	}
	when := at
	token.RevokedAt = &when
	s.tokens[id] = token
	return true, nil
}

type noteCall struct {
	workspaceID, actorID string
	kind                 extension.RecordKind
	id, body, key        string
}

type taskCall struct {
	workspaceID, actorID string
	input                extension.TaskInput
}

type listCall struct {
	workspaceID string
	kind        extension.RecordKind
	filter      extension.RecordFilter
}

type fakeRecords struct {
	records      map[string]map[string]extension.Record
	listCalls    []listCall
	getCalls     []listCall
	noteCalls    []noteCall
	taskCalls    []taskCall
	createTaskID string
}

func newFakeRecords() *fakeRecords {
	return &fakeRecords{records: map[string]map[string]extension.Record{}, createTaskID: "task-1"}
}

func recordKey(kind extension.RecordKind, id string) string {
	return string(kind) + ":" + id
}

func (f *fakeRecords) put(workspaceID string, record extension.Record) {
	if f.records[workspaceID] == nil {
		f.records[workspaceID] = map[string]extension.Record{}
	}
	f.records[workspaceID][recordKey(record.Kind, record.ID)] = record
}

func (f *fakeRecords) ListRecords(_ context.Context, workspaceID string, kind extension.RecordKind, filter extension.RecordFilter) ([]extension.Record, error) {
	f.listCalls = append(f.listCalls, listCall{workspaceID: workspaceID, kind: kind, filter: filter})
	result := make([]extension.Record, 0)
	for _, record := range f.records[workspaceID] {
		if record.Kind != kind {
			continue
		}
		if filter.Search != "" && !strings.Contains(strings.ToLower(record.Title), strings.ToLower(filter.Search)) {
			continue
		}
		result = append(result, record)
		if filter.Limit > 0 && len(result) >= filter.Limit {
			break
		}
	}
	return result, nil
}

func (f *fakeRecords) GetRecord(_ context.Context, workspaceID string, kind extension.RecordKind, id string) (extension.Record, error) {
	f.getCalls = append(f.getCalls, listCall{workspaceID: workspaceID, kind: kind})
	record, ok := f.records[workspaceID][recordKey(kind, id)]
	if !ok {
		return extension.Record{}, errors.New("not found")
	}
	return record, nil
}

func (f *fakeRecords) AddRecordNoteOnce(_ context.Context, workspaceID, actorID string, kind extension.RecordKind, id, body, idempotencyKey string) error {
	f.noteCalls = append(f.noteCalls, noteCall{
		workspaceID: workspaceID, actorID: actorID, kind: kind, id: id, body: body, key: idempotencyKey,
	})
	if _, ok := f.records[workspaceID][recordKey(kind, id)]; !ok {
		return errors.New("not found")
	}
	return nil
}

func (f *fakeRecords) CreateTask(_ context.Context, workspaceID, actorID string, input extension.TaskInput) (string, error) {
	f.taskCalls = append(f.taskCalls, taskCall{workspaceID: workspaceID, actorID: actorID, input: input})
	if input.RelatedID != "" {
		if _, ok := f.records[workspaceID][recordKey(extension.RecordKind(input.RelatedType), input.RelatedID)]; !ok {
			return "", errors.New("not found")
		}
	}
	return f.createTaskID, nil
}

type fakeEnablement struct {
	enabled map[string]bool
	err     error
}

func (f *fakeEnablement) ExtensionEnabled(_ context.Context, workspaceID, extensionID string, defaultEnabled bool) (bool, error) {
	if f.err != nil {
		return false, f.err
	}
	if value, ok := f.enabled[workspaceID]; ok {
		return value, nil
	}
	return defaultEnabled, nil
}

type fakeRenderer struct {
	pages []extension.Page
}

func (f *fakeRenderer) RenderExtensionPage(w http.ResponseWriter, _ *http.Request, page extension.Page) error {
	f.pages = append(f.pages, page)
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	w.WriteHeader(http.StatusOK)
	_, err := io.WriteString(w, string(page.Body))
	return err
}

func newTestPlugin(store TokenStore, records *fakeRecords, enablement *fakeEnablement) *plugin {
	return &plugin{
		deps: extension.Deps{
			Records:    records,
			Enablement: enablement,
			Now:        func() time.Time { return testNow },
		},
		store: store,
		now:   func() time.Time { return testNow },
	}
}

func seedToken(t *testing.T, store *fakeTokenStore, workspaceID, userID string, scopes []string) (string, Token) {
	t.Helper()
	raw, hash, prefix, err := GenerateToken()
	if err != nil {
		t.Fatalf("GenerateToken: %v", err)
	}
	token, err := store.CreateToken(context.Background(), Token{
		WorkspaceID: workspaceID, UserID: userID, Name: "Seed",
		Prefix: prefix, TokenHash: hash, Scopes: scopes, CreatedAt: testNow,
	})
	if err != nil {
		t.Fatalf("CreateToken: %v", err)
	}
	return raw, token
}

func TestGenerateTokenHashScopesAndValidation(t *testing.T) {
	raw, hash, prefix, err := GenerateToken()
	if err != nil {
		t.Fatalf("GenerateToken: %v", err)
	}
	if !strings.HasPrefix(raw, "manja_pat_") || len(raw) != len("manja_pat_")+43 {
		t.Fatalf("unexpected raw token format: %q (len %d)", raw, len(raw))
	}
	if strings.ContainsAny(raw, "+/=") {
		t.Fatalf("raw token is not unpadded base64url: %q", raw)
	}
	if hash != HashToken(raw) || len(hash) != 64 {
		t.Fatalf("hash mismatch: %q", hash)
	}
	if prefix != raw[:16] || len(prefix) != 16 {
		t.Fatalf("prefix = %q, want first 16 chars", prefix)
	}
	raw2, hash2, _, err := GenerateToken()
	if err != nil || raw2 == raw || hash2 == hash {
		t.Fatalf("tokens should be unique: err=%v", err)
	}
	if TokenPrefixOf("short") != "short" {
		t.Fatal("short prefix should not panic")
	}

	scopes, err := NormalizeScopes([]string{"write", " read ", "read"})
	if err != nil {
		t.Fatalf("NormalizeScopes: %v", err)
	}
	if strings.Join(scopes, ",") != "read,write" {
		t.Fatalf("scopes = %v, want canonical read,write", scopes)
	}
	if !HasScope(scopes, "read") || !HasScope(scopes, "write") || HasScope(scopes, "admin") {
		t.Fatal("HasScope returned unexpected result")
	}
	if _, err := NormalizeScopes(nil); err == nil {
		t.Fatal("empty scopes should fail")
	}
	if _, err := NormalizeScopes([]string{"admin"}); err == nil {
		t.Fatal("unknown scope should fail")
	}

	note, err := validateNoteRequest(noteRequest{Kind: "company", ID: " c1 ", Body: " hello "}, " header-key ")
	if err != nil {
		t.Fatalf("validateNoteRequest: %v", err)
	}
	if note.Kind != extension.RecordCompany || note.ID != "c1" || note.Body != "hello" || note.IdempotencyKey != "header-key" || !note.ExplicitKey {
		t.Fatalf("unexpected note input: %+v", note)
	}
	for _, bad := range []noteRequest{
		{Kind: "deal", ID: "c1", Body: "hello"},
		{Kind: "company", ID: "", Body: "hello"},
		{Kind: "company", ID: "c1", Body: "  "},
		{Kind: "company", ID: "c1", Body: strings.Repeat("x", maxNoteBodyLen+1)},
	} {
		if _, err := validateNoteRequest(bad, ""); err == nil {
			t.Fatalf("expected invalid note request for %+v", bad)
		}
	}

	task, err := validateTaskRequest(taskRequest{
		Title: " Follow up ", Description: " Details ", DueDate: "2026-02-03",
		RelatedType: "company", RelatedID: "c1",
	})
	if err != nil {
		t.Fatalf("validateTaskRequest: %v", err)
	}
	if task.Title != "Follow up" || task.DueDate == nil || task.DueDate.Format("2006-01-02") != "2026-02-03" ||
		task.RelatedType != "company" || task.RelatedID != "c1" {
		t.Fatalf("unexpected task input: %+v", task)
	}
	for _, bad := range []taskRequest{
		{Title: ""},
		{Title: strings.Repeat("x", 201)},
		{Title: "Task", DueDate: "2026/02/03"},
		{Title: "Task", RelatedType: "company"},
		{Title: "Task", RelatedID: "c1"},
		{Title: "Task", RelatedType: "deal", RelatedID: "c1"},
	} {
		if _, err := validateTaskRequest(bad); err == nil {
			t.Fatalf("expected invalid task request for %+v", bad)
		}
	}
}

func TestDecodeJSONBodyRejectsBadRequests(t *testing.T) {
	t.Run("wrong content type", func(t *testing.T) {
		req := httptest.NewRequest(http.MethodPost, "/", strings.NewReader(`{}`))
		req.Header.Set("Content-Type", "text/plain")
		var dst map[string]any
		if err := decodeJSONBody(httptest.NewRecorder(), req, &dst); err == nil {
			t.Fatal("expected content-type error")
		}
	})
	t.Run("invalid json", func(t *testing.T) {
		req := httptest.NewRequest(http.MethodPost, "/", strings.NewReader(`{"kind":`))
		req.Header.Set("Content-Type", "application/json; charset=utf-8")
		var dst noteRequest
		if err := decodeJSONBody(httptest.NewRecorder(), req, &dst); err == nil {
			t.Fatal("expected JSON error")
		}
	})
	t.Run("multiple values", func(t *testing.T) {
		req := httptest.NewRequest(http.MethodPost, "/", strings.NewReader(`{} {}`))
		req.Header.Set("Content-Type", "application/json")
		var dst noteRequest
		if err := decodeJSONBody(httptest.NewRecorder(), req, &dst); err == nil {
			t.Fatal("expected trailing JSON error")
		}
	})
	t.Run("too large", func(t *testing.T) {
		body := `{"title":"` + strings.Repeat("x", maxBodyBytes+100) + `"}`
		req := httptest.NewRequest(http.MethodPost, "/", strings.NewReader(body))
		req.Header.Set("Content-Type", "application/json")
		var dst taskRequest
		if err := decodeJSONBody(httptest.NewRecorder(), req, &dst); err == nil {
			t.Fatal("expected body size error")
		}
	})
}

func TestPublicListGetAndLastUsed(t *testing.T) {
	store := newFakeTokenStore()
	records := newFakeRecords()
	enablement := &fakeEnablement{enabled: map[string]bool{"ws-1": true}}
	raw, token := seedToken(t, store, "ws-1", "user-1", []string{"read"})
	records.put("ws-1", extension.Record{
		ID: "c1", Kind: extension.RecordCompany, Title: "Acme",
		Subtitle: "Software", Fields: map[string]any{"name": "Acme"},
		CreatedAt: testNow, UpdatedAt: testNow,
	})
	records.put("ws-2", extension.Record{ID: "c2", Kind: extension.RecordCompany, Title: "Other"})
	p := newTestPlugin(store, records, enablement)

	req := httptest.NewRequest(http.MethodGet, "/ext/api/v1/companies?search=acme&limit=5", nil)
	req.Header.Set("Authorization", "Bearer "+raw)
	rec := httptest.NewRecorder()
	p.handleList(extension.RecordCompany, http.MethodGet)(rec, req)
	if rec.Code != http.StatusOK {
		t.Fatalf("list status = %d, body=%s", rec.Code, rec.Body.String())
	}
	if rec.Header().Get("Cache-Control") != "no-store" || !strings.HasPrefix(rec.Header().Get("Content-Type"), "application/json") {
		t.Fatalf("unexpected headers: %+v", rec.Header())
	}
	var list struct {
		Data []extension.Record `json:"data"`
	}
	if err := json.Unmarshal(rec.Body.Bytes(), &list); err != nil {
		t.Fatalf("decode list: %v", err)
	}
	if len(list.Data) != 1 || list.Data[0].ID != "c1" {
		t.Fatalf("list data = %+v", list.Data)
	}
	if len(records.listCalls) != 1 || records.listCalls[0].workspaceID != "ws-1" ||
		records.listCalls[0].filter.Search != "acme" || records.listCalls[0].filter.Limit != 5 {
		t.Fatalf("unexpected list call: %+v", records.listCalls)
	}
	updated := store.tokens[token.ID]
	if updated.LastUsedAt == nil || !updated.LastUsedAt.Equal(testNow) {
		t.Fatalf("last_used_at not updated: %+v", updated.LastUsedAt)
	}

	req = httptest.NewRequest(http.MethodGet, "/ext/api/v1/company/c1", nil)
	req.Header.Set("Authorization", "Bearer "+raw)
	req.SetPathValue("kind", "company")
	req.SetPathValue("id", "c1")
	rec = httptest.NewRecorder()
	p.handleGetRecord(http.MethodGet)(rec, req)
	if rec.Code != http.StatusOK {
		t.Fatalf("get status = %d, body=%s", rec.Code, rec.Body.String())
	}
	var got extension.Record
	if err := json.Unmarshal(rec.Body.Bytes(), &got); err != nil || got.ID != "c1" || got.Title != "Acme" {
		t.Fatalf("get record = %+v, err=%v", got, err)
	}

	req = httptest.NewRequest(http.MethodGet, "/ext/api/v1/company/c2", nil)
	req.Header.Set("Authorization", "Bearer "+raw)
	req.SetPathValue("kind", "company")
	req.SetPathValue("id", "c2")
	rec = httptest.NewRecorder()
	p.handleGetRecord(http.MethodGet)(rec, req)
	if rec.Code != http.StatusNotFound {
		t.Fatalf("cross-workspace get status = %d, want 404", rec.Code)
	}
}

func TestPublicAuthenticationRejections(t *testing.T) {
	t.Run("revoked token", func(t *testing.T) {
		store := newFakeTokenStore()
		records := newFakeRecords()
		enablement := &fakeEnablement{enabled: map[string]bool{"ws-1": true}}
		raw, token := seedToken(t, store, "ws-1", "user-1", []string{"read"})
		if _, err := store.RevokeToken(context.Background(), "ws-1", token.ID, testNow); err != nil {
			t.Fatal(err)
		}
		p := newTestPlugin(store, records, enablement)
		req := httptest.NewRequest(http.MethodGet, "/ext/api/v1/companies", nil)
		req.Header.Set("Authorization", "Bearer "+raw)
		rec := httptest.NewRecorder()
		p.handleList(extension.RecordCompany, http.MethodGet)(rec, req)
		if rec.Code != http.StatusUnauthorized {
			t.Fatalf("revoked token status = %d, want 401", rec.Code)
		}
		if len(records.listCalls) != 0 {
			t.Fatal("records should not be called for revoked token")
		}
	})
	t.Run("disabled workspace hides token", func(t *testing.T) {
		store := newFakeTokenStore()
		records := newFakeRecords()
		enablement := &fakeEnablement{enabled: map[string]bool{"ws-1": false}}
		raw, _ := seedToken(t, store, "ws-1", "user-1", []string{"read"})
		p := newTestPlugin(store, records, enablement)
		req := httptest.NewRequest(http.MethodGet, "/ext/api/v1/companies", nil)
		req.Header.Set("Authorization", "Bearer "+raw)
		rec := httptest.NewRecorder()
		p.handleList(extension.RecordCompany, http.MethodGet)(rec, req)
		if rec.Code != http.StatusNotFound {
			t.Fatalf("disabled workspace status = %d, want 404", rec.Code)
		}
		if strings.Contains(strings.ToLower(rec.Body.String()), "token") {
			t.Fatalf("disabled response leaked token details: %s", rec.Body.String())
		}
		if len(records.listCalls) != 0 {
			t.Fatal("records should not be called when extension disabled")
		}
	})
	t.Run("wrong scope", func(t *testing.T) {
		store := newFakeTokenStore()
		records := newFakeRecords()
		enablement := &fakeEnablement{enabled: map[string]bool{"ws-1": true}}
		readRaw, _ := seedToken(t, store, "ws-1", "user-1", []string{"read"})
		writeRaw, _ := seedToken(t, store, "ws-1", "user-1", []string{"write"})
		p := newTestPlugin(store, records, enablement)

		req := httptest.NewRequest(http.MethodPost, "/ext/api/v1/notes", strings.NewReader(`{"kind":"company","id":"c1","body":"x"}`))
		req.Header.Set("Authorization", "Bearer "+readRaw)
		req.Header.Set("Content-Type", "application/json")
		rec := httptest.NewRecorder()
		p.handleCreateNote(http.MethodPost)(rec, req)
		if rec.Code != http.StatusForbidden {
			t.Fatalf("read token creating note status = %d, want 403", rec.Code)
		}

		req = httptest.NewRequest(http.MethodGet, "/ext/api/v1/companies", nil)
		req.Header.Set("Authorization", "Bearer "+writeRaw)
		rec = httptest.NewRecorder()
		p.handleList(extension.RecordCompany, http.MethodGet)(rec, req)
		if rec.Code != http.StatusForbidden {
			t.Fatalf("write token listing status = %d, want 403", rec.Code)
		}
		if len(records.noteCalls) != 0 || len(records.listCalls) != 0 {
			t.Fatal("record service called despite wrong scope")
		}
	})
	t.Run("missing or malformed authorization", func(t *testing.T) {
		p := newTestPlugin(newFakeTokenStore(), newFakeRecords(), &fakeEnablement{})
		for _, header := range []string{"", "Basic abc", "Bearer"} {
			req := httptest.NewRequest(http.MethodGet, "/ext/api/v1/companies", nil)
			if header != "" {
				req.Header.Set("Authorization", header)
			}
			rec := httptest.NewRecorder()
			p.handleList(extension.RecordCompany, http.MethodGet)(rec, req)
			if rec.Code != http.StatusUnauthorized {
				t.Fatalf("auth %q status = %d, want 401", header, rec.Code)
			}
		}
	})
}

func TestPublicNotesAndTasks(t *testing.T) {
	store := newFakeTokenStore()
	records := newFakeRecords()
	enablement := &fakeEnablement{enabled: map[string]bool{"ws-1": true}}
	raw, token := seedToken(t, store, "ws-1", "user-1", []string{"write"})
	records.put("ws-1", extension.Record{ID: "c1", Kind: extension.RecordCompany, Title: "Acme"})
	p := newTestPlugin(store, records, enablement)

	post := func(path, body string, headers map[string]string) *httptest.ResponseRecorder {
		req := httptest.NewRequest(http.MethodPost, path, strings.NewReader(body))
		req.Header.Set("Authorization", "Bearer "+raw)
		req.Header.Set("Content-Type", "application/json")
		for key, value := range headers {
			req.Header.Set(key, value)
		}
		rec := httptest.NewRecorder()
		if strings.Contains(path, "/notes") {
			p.handleCreateNote(http.MethodPost)(rec, req)
		} else {
			p.handleCreateTask(http.MethodPost)(rec, req)
		}
		return rec
	}

	rec := post("/ext/api/v1/notes", `{"kind":"company","id":"c1","body":"Called today"}`, nil)
	if rec.Code != http.StatusCreated {
		t.Fatalf("note create status = %d, body=%s", rec.Code, rec.Body.String())
	}
	if len(records.noteCalls) != 1 {
		t.Fatalf("note calls = %d, want 1", len(records.noteCalls))
	}
	call := records.noteCalls[0]
	if call.workspaceID != "ws-1" || call.actorID != "user-1" || call.kind != extension.RecordCompany ||
		call.id != "c1" || call.body != "Called today" || !strings.HasPrefix(call.key, "api:"+token.ID+":") {
		t.Fatalf("unexpected note call: %+v", call)
	}

	rec = post("/ext/api/v1/notes", `{"kind":"company","id":"c1","body":"Called again"}`, map[string]string{"Idempotency-Key": "retry-1"})
	if rec.Code != http.StatusOK {
		t.Fatalf("idempotent note status = %d, want 200", rec.Code)
	}
	if got := records.noteCalls[len(records.noteCalls)-1].key; got != "retry-1" {
		t.Fatalf("idempotency key = %q, want retry-1", got)
	}
	rec = post("/ext/api/v1/notes", `{"kind":"company","id":"c1","body":"Body key","idempotency_key":"body-key"}`, map[string]string{"Idempotency-Key": "header-key"})
	if rec.Code != http.StatusOK || records.noteCalls[len(records.noteCalls)-1].key != "body-key" {
		t.Fatalf("body idempotency key not preferred: status=%d calls=%+v", rec.Code, records.noteCalls)
	}

	rec = post("/ext/api/v1/notes", `{"kind":"company","id":"missing","body":"Nope"}`, nil)
	if rec.Code != http.StatusNotFound {
		t.Fatalf("missing record note status = %d, want 404", rec.Code)
	}
	for _, body := range []string{
		`{"kind":"deal","id":"c1","body":"Nope"}`,
		`{"kind":"company","id":"c1","body":" "}`,
		`not json`,
		`{"kind":"company","id":"c1","body":"` + strings.Repeat("x", maxNoteBodyLen+1) + `"}`,
	} {
		rec = post("/ext/api/v1/notes", body, nil)
		if rec.Code != http.StatusBadRequest {
			t.Fatalf("invalid note %q status = %d, want 400", body[:min(len(body), 40)], rec.Code)
		}
	}
	rec = post("/ext/api/v1/tasks", `{"title":"Follow up"}`, map[string]string{"Content-Type": "text/plain"})
	if rec.Code != http.StatusBadRequest {
		t.Fatalf("wrong content-type status = %d, want 400", rec.Code)
	}

	rec = post("/ext/api/v1/notes", `{"kind":"company","id":"c1","body":"x"}`, nil)
	if rec.Code != http.StatusCreated {
		t.Fatalf("reset note status = %d", rec.Code)
	}
	_ = rec

	rec = post("/ext/api/v1/tasks", `{"title":"Follow up","description":"Call back","due_date":"2026-02-03","related_type":"company","related_id":"c1"}`, nil)
	if rec.Code != http.StatusCreated {
		t.Fatalf("task create status = %d, body=%s", rec.Code, rec.Body.String())
	}
	var taskResp map[string]string
	if err := json.Unmarshal(rec.Body.Bytes(), &taskResp); err != nil || taskResp["id"] != "task-1" {
		t.Fatalf("task response = %s, err=%v", rec.Body.String(), err)
	}
	if len(records.taskCalls) != 1 {
		t.Fatalf("task calls = %d, want 1", len(records.taskCalls))
	}
	tc := records.taskCalls[0]
	if tc.workspaceID != "ws-1" || tc.actorID != "user-1" || tc.input.Title != "Follow up" ||
		tc.input.Description != "Call back" || tc.input.DueDate == nil ||
		tc.input.DueDate.Format("2006-01-02") != "2026-02-03" ||
		tc.input.RelatedType != "company" || tc.input.RelatedID != "c1" {
		t.Fatalf("unexpected task call: %+v", tc)
	}

	rec = post("/ext/api/v1/tasks", `{"title":"Standalone"}`, nil)
	if rec.Code != http.StatusCreated {
		t.Fatalf("standalone task status = %d", rec.Code)
	}
	if tc := records.taskCalls[len(records.taskCalls)-1]; tc.input.RelatedType != "" || tc.input.RelatedID != "" {
		t.Fatalf("standalone task unexpectedly linked: %+v", tc.input)
	}

	records.put("ws-2", extension.Record{ID: "other", Kind: extension.RecordCompany, Title: "Other"})
	rec = post("/ext/api/v1/notes", `{"kind":"company","id":"other","body":"Cross workspace"}`, nil)
	if rec.Code != http.StatusNotFound {
		t.Fatalf("cross-workspace note status = %d, want 404", rec.Code)
	}
	if got := records.noteCalls[len(records.noteCalls)-1].workspaceID; got != "ws-1" {
		t.Fatalf("note workspace = %q, want token workspace ws-1", got)
	}
	rec = post("/ext/api/v1/tasks", `{"title":"Cross","related_type":"company","related_id":"other"}`, nil)
	if rec.Code != http.StatusNotFound {
		t.Fatalf("cross-workspace task status = %d, want 404", rec.Code)
	}
	if got := records.taskCalls[len(records.taskCalls)-1].workspaceID; got != "ws-1" {
		t.Fatalf("task workspace = %q, want token workspace ws-1", got)
	}

	for _, body := range []string{
		`{"description":"no title"}`,
		`{"title":"Bad date","due_date":"03-02-2026"}`,
		`{"title":"Bad related","related_type":"company"}`,
		`{"title":"Bad related","related_type":"deal","related_id":"c1"}`,
	} {
		rec = post("/ext/api/v1/tasks", body, nil)
		if rec.Code != http.StatusBadRequest {
			t.Fatalf("invalid task %q status = %d, want 400", body, rec.Code)
		}
	}

	req := httptest.NewRequest(http.MethodGet, "/ext/api/v1/notes", nil)
	rec = httptest.NewRecorder()
	p.handleCreateNote(http.MethodPost)(rec, req)
	if rec.Code != http.StatusMethodNotAllowed || rec.Header().Get("Allow") != http.MethodPost {
		t.Fatalf("method not allowed status = %d allow=%q", rec.Code, rec.Header().Get("Allow"))
	}
}

func TestUITokenCreateListRevokeAndRawTokenOnce(t *testing.T) {
	store := newFakeTokenStore()
	records := newFakeRecords()
	enablement := &fakeEnablement{enabled: map[string]bool{"ws-ui": true}}
	p := newTestPlugin(store, records, enablement)
	renderer := &fakeRenderer{}

	withRenderer := func(r *http.Request) *http.Request {
		ctx := extension.WithRequestInfo(r.Context(), extension.RequestInfo{
			WorkspaceID: "ws-ui", UserID: "user-ui", CSRFToken: "csrf-123",
		})
		ctx = extension.WithPageRenderer(ctx, renderer)
		return r.WithContext(ctx)
	}

	req := httptest.NewRequest(http.MethodGet, "/ext/api", nil)
	rec := httptest.NewRecorder()
	p.handleIndex(rec, withRenderer(req))
	if rec.Code != http.StatusOK {
		t.Fatalf("UI index status = %d", rec.Code)
	}
	body := rec.Body.String()
	if !strings.Contains(body, `name="csrf_token" value="csrf-123"`) || !strings.Contains(body, "No active API tokens yet") {
		t.Fatalf("index page missing expected UI: %s", body)
	}

	form := url.Values{"name": {"Reporting sync"}, "scopes": {"read", "write"}}
	req = httptest.NewRequest(http.MethodPost, "/ext/api/tokens", strings.NewReader(form.Encode()))
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	rec = httptest.NewRecorder()
	p.handleCreate(rec, withRenderer(req))
	if rec.Code != http.StatusOK {
		t.Fatalf("create status = %d", rec.Code)
	}
	createdBody := rec.Body.String()
	if strings.Count(createdBody, "manja_pat_") != 1 {
		t.Fatalf("raw token should appear exactly once in POST response, got %d", strings.Count(createdBody, "manja_pat_"))
	}
	rawStart := strings.Index(createdBody, "manja_pat_")
	rawEnd := strings.Index(createdBody[rawStart:], `"`) + rawStart
	rawToken := createdBody[rawStart:rawEnd]
	if !strings.HasPrefix(rawToken, "manja_pat_") || len(rawToken) != len("manja_pat_")+43 {
		t.Fatalf("could not extract raw token from response: %q", rawToken)
	}
	if !strings.Contains(createdBody, "not be shown again") {
		t.Fatalf("created page missing copy instruction")
	}
	if len(store.tokens) != 1 {
		t.Fatalf("store token count = %d, want 1", len(store.tokens))
	}
	var stored Token
	for _, token := range store.tokens {
		stored = token
	}
	if stored.TokenHash != HashToken(rawToken) || stored.TokenHash == rawToken || stored.Prefix != rawToken[:16] {
		t.Fatalf("stored token invalid: %+v", stored)
	}
	if stored.WorkspaceID != "ws-ui" || stored.UserID != "user-ui" || stored.Name != "Reporting sync" ||
		strings.Join(stored.Scopes, ",") != "read,write" {
		t.Fatalf("stored token metadata invalid: %+v", stored)
	}

	if _, err := store.CreateToken(context.Background(), Token{
		WorkspaceID: "ws-other", UserID: "other-user", Name: "Other workspace token",
		Prefix: "manja_pat_OTHER", TokenHash: "other-hash", Scopes: []string{"read"}, CreatedAt: testNow,
	}); err != nil {
		t.Fatal(err)
	}

	req = httptest.NewRequest(http.MethodGet, "/ext/api", nil)
	rec = httptest.NewRecorder()
	p.handleIndex(rec, withRenderer(req))
	listBody := rec.Body.String()
	if strings.Contains(listBody, rawToken) {
		t.Fatal("raw token was shown again in GET list")
	}
	if !strings.Contains(listBody, rawToken[:16]) || !strings.Contains(listBody, "Reporting sync") {
		t.Fatalf("active token row missing: %s", listBody)
	}
	if strings.Contains(listBody, "Other workspace token") || strings.Contains(listBody, "manja_pat_OTHER") {
		t.Fatal("list leaked token from another workspace")
	}
	if !strings.Contains(listBody, `action="/ext/api/tokens/`+stored.ID+`/revoke"`) ||
		!strings.Contains(listBody, `name="csrf_token" value="csrf-123"`) {
		t.Fatalf("active token row missing revoke form or CSRF token: %s", listBody)
	}

	// Validation failures should not create tokens or echo a raw token.
	badForm := url.Values{"name": {"Bad"}, "scopes": {"admin"}}
	req = httptest.NewRequest(http.MethodPost, "/ext/api/tokens", strings.NewReader(badForm.Encode()))
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	rec = httptest.NewRecorder()
	p.handleCreate(rec, withRenderer(req))
	if rec.Code != http.StatusOK || !strings.Contains(rec.Body.String(), "Choose read and/or write") {
		t.Fatalf("invalid scopes response = %d %s", rec.Code, rec.Body.String())
	}
	if len(store.tokens) != 2 {
		t.Fatalf("invalid create should not add token, count=%d", len(store.tokens))
	}
	badForm = url.Values{"name": {"   "}, "scopes": {"read"}}
	req = httptest.NewRequest(http.MethodPost, "/ext/api/tokens", strings.NewReader(badForm.Encode()))
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	rec = httptest.NewRecorder()
	p.handleCreate(rec, withRenderer(req))
	if rec.Code != http.StatusOK || !strings.Contains(rec.Body.String(), "Token name is required") {
		t.Fatalf("invalid name response = %d %s", rec.Code, rec.Body.String())
	}
	if len(store.tokens) != 2 {
		t.Fatalf("invalid create should not add token, count=%d", len(store.tokens))
	}

	// Revoking a token owned by another workspace returns 404 and leaves it active.
	otherToken := store.tokens["token-2"]
	req = httptest.NewRequest(http.MethodPost, "/ext/api/tokens/"+otherToken.ID+"/revoke", nil)
	req.SetPathValue("id", otherToken.ID)
	rec = httptest.NewRecorder()
	p.handleRevoke(rec, withRenderer(req))
	if rec.Code != http.StatusNotFound {
		t.Fatalf("cross-workspace revoke status = %d, want 404", rec.Code)
	}
	if store.tokens[otherToken.ID].RevokedAt != nil {
		t.Fatal("cross-workspace revoke modified token")
	}

	// Revoking own token redirects with flash, and the token stops authenticating.
	req = httptest.NewRequest(http.MethodPost, "/ext/api/tokens/"+stored.ID+"/revoke", nil)
	req.SetPathValue("id", stored.ID)
	rec = httptest.NewRecorder()
	p.handleRevoke(rec, withRenderer(req))
	if rec.Code != http.StatusSeeOther {
		t.Fatalf("revoke status = %d, want 303", rec.Code)
	}
	location := rec.Header().Get("Location")
	if !strings.HasPrefix(location, "/ext/api?flash=") || !strings.Contains(location, "API+token+revoked") {
		t.Fatalf("revoke redirect location = %q", location)
	}
	if store.tokens[stored.ID].RevokedAt == nil {
		t.Fatal("token not marked revoked")
	}
	req = httptest.NewRequest(http.MethodGet, "/ext/api/v1/companies", nil)
	req.Header.Set("Authorization", "Bearer "+rawToken)
	rec = httptest.NewRecorder()
	p.handleList(extension.RecordCompany, http.MethodGet)(rec, req)
	if rec.Code != http.StatusUnauthorized {
		t.Fatalf("revoked token status = %d, want 401", rec.Code)
	}

	req = httptest.NewRequest(http.MethodGet, "/ext/api", nil)
	rec = httptest.NewRecorder()
	p.handleIndex(rec, withRenderer(req))
	afterBody := rec.Body.String()
	if !strings.Contains(afterBody, "Revoked tokens") || !strings.Contains(afterBody, "Reporting sync") ||
		!strings.Contains(afterBody, "API token revoked") && !strings.Contains(afterBody, "No active API tokens yet") {
		t.Fatalf("post-revoke list missing revoked section: %s", afterBody)
	}
}

type stubStorage struct{}

func (stubStorage) Exec(context.Context, string, ...any) (pgconn.CommandTag, error) {
	return pgconn.CommandTag{}, nil
}
func (stubStorage) Query(context.Context, string, ...any) (pgx.Rows, error) { return nil, nil }
func (stubStorage) QueryRow(context.Context, string, ...any) pgx.Row        { return nil }

func TestRegistrationContributesRoutesMigrationAndNav(t *testing.T) {
	registry, err := extension.NewRegistry(
		[]extension.Extension{New()},
		extension.Deps{
			Storage:    stubStorage{},
			Records:    newFakeRecords(),
			Enablement: &fakeEnablement{},
		},
	)
	if err != nil {
		t.Fatalf("NewRegistry: %v", err)
	}
	descriptor, ok := registry.Descriptor("api")
	if !ok || descriptor.Name != "API tokens" || descriptor.Version != "1.0.0" || descriptor.DefaultEnabled {
		t.Fatalf("unexpected descriptor: %+v (ok=%v)", descriptor, ok)
	}
	if len(registry.NavItems()) != 1 {
		t.Fatalf("nav items = %d", len(registry.NavItems()))
	}
	nav := registry.NavItems()[0]
	if nav.Label != "API tokens" || nav.Icon != "lock" || nav.Href != "/ext/api" {
		t.Fatalf("unexpected nav item: %+v", nav)
	}
	migrations := registry.Migrations()
	if len(migrations) != 1 || !strings.Contains(migrations[0].SQL, "CREATE TABLE api_tokens") ||
		strings.Contains(migrations[0].SQL, "ext_api.") {
		t.Fatalf("unexpected migration: %+v", migrations)
	}
	routes := registry.Routes()
	if len(routes) != 3 {
		t.Fatalf("UI routes = %d, want 3", len(routes))
	}
	public := registry.PublicRoutes()
	gotPublic := map[string]bool{}
	for _, route := range public {
		gotPublic[route.Method+" "+route.Path] = true
	}
	for _, want := range []string{
		"GET /v1/companies", "GET /v1/people", "GET /v1/opportunities",
		"GET /v1/{kind}/{id}", "POST /v1/notes", "POST /v1/tasks",
	} {
		if !gotPublic[want] {
			t.Errorf("missing public route %s", want)
		}
	}
	for _, route := range public {
		if route.Handler == nil {
			t.Errorf("public route %s has nil handler", route.Path)
		}
	}
	if _, err := extension.NewRegistry([]extension.Extension{New()}, extension.Deps{Storage: stubStorage{}}); err == nil {
		t.Fatal("registration should require record and enablement services")
	}
}
