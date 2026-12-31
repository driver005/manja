package webhooks

import (
	"context"
	"crypto/hmac"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"net/url"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"

	"github.com/driver005/manja/pkg/extension"
)

const (
	testWorkspace  = "11111111-1111-1111-1111-111111111111"
	otherWorkspace = "22222222-2222-2222-2222-222222222222"
)

type fakeRepo struct {
	mu          sync.Mutex
	endpoints   map[string]Endpoint
	nextID      int
	createErr   error
	lastCreated Endpoint
}

func newFakeRepo() *fakeRepo {
	return &fakeRepo{endpoints: map[string]Endpoint{}}
}

func (f *fakeRepo) add(ep Endpoint) Endpoint {
	f.mu.Lock()
	defer f.mu.Unlock()
	if ep.ID == "" {
		f.nextID++
		ep.ID = fmt.Sprintf("00000000-0000-0000-0000-%012d", f.nextID)
	}
	if ep.CreatedAt.IsZero() {
		ep.CreatedAt = time.Now().UTC()
	}
	f.endpoints[ep.ID] = ep
	return ep
}

func (f *fakeRepo) ListEndpoints(_ context.Context, workspaceID string) ([]Endpoint, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	out := make([]Endpoint, 0)
	for _, ep := range f.endpoints {
		if ep.WorkspaceID == workspaceID {
			out = append(out, ep)
		}
	}
	return out, nil
}

func (f *fakeRepo) ListEnabledEndpoints(_ context.Context, workspaceID string) ([]Endpoint, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	out := make([]Endpoint, 0)
	for _, ep := range f.endpoints {
		if ep.WorkspaceID == workspaceID && ep.Enabled {
			out = append(out, ep)
		}
	}
	return out, nil
}

func (f *fakeRepo) CreateEndpoint(_ context.Context, workspaceID, name, targetURL, eventPattern string, allowLocal bool) (Endpoint, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.createErr != nil {
		return Endpoint{}, f.createErr
	}
	f.nextID++
	ep := Endpoint{
		ID:           fmt.Sprintf("00000000-0000-0000-0000-%012d", f.nextID),
		WorkspaceID:  workspaceID,
		Name:         name,
		URL:          targetURL,
		EventPattern: eventPattern,
		Enabled:      true,
		AllowLocal:   allowLocal,
		CreatedAt:    time.Now().UTC(),
		UpdatedAt:    time.Now().UTC(),
	}
	f.endpoints[ep.ID] = ep
	f.lastCreated = ep
	return ep, nil
}

func (f *fakeRepo) GetEndpoint(_ context.Context, workspaceID, id string) (Endpoint, bool, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	ep, ok := f.endpoints[id]
	if !ok || ep.WorkspaceID != workspaceID {
		return Endpoint{}, false, nil
	}
	return ep, true, nil
}

func (f *fakeRepo) ToggleEndpoint(_ context.Context, workspaceID, id string) (bool, bool, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	ep, ok := f.endpoints[id]
	if !ok || ep.WorkspaceID != workspaceID {
		return false, false, nil
	}
	ep.Enabled = !ep.Enabled
	ep.UpdatedAt = time.Now().UTC()
	f.endpoints[id] = ep
	return ep.Enabled, true, nil
}

func (f *fakeRepo) DeleteEndpoint(_ context.Context, workspaceID, id string) (bool, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	ep, ok := f.endpoints[id]
	if !ok || ep.WorkspaceID != workspaceID {
		return false, nil
	}
	delete(f.endpoints, id)
	return true, nil
}

func (f *fakeRepo) count() int {
	f.mu.Lock()
	defer f.mu.Unlock()
	return len(f.endpoints)
}

type fakeJobs struct {
	mu       sync.Mutex
	requests []extension.JobRequest
	err      error
}

func (f *fakeJobs) Enqueue(_ context.Context, request extension.JobRequest) error {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.err != nil {
		return f.err
	}
	f.requests = append(f.requests, request)
	return nil
}

type fakeSecrets struct {
	mu        sync.Mutex
	values    map[string][]byte
	putErr    error
	deleteErr error
}

func newFakeSecrets() *fakeSecrets {
	return &fakeSecrets{values: map[string][]byte{}}
}

func secretMapKey(workspaceID, extensionID, key string) string {
	return workspaceID + "|" + extensionID + "|" + key
}

func (f *fakeSecrets) PutSecret(_ context.Context, workspaceID, extensionID, key string, value []byte) error {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.putErr != nil {
		return f.putErr
	}
	f.values[secretMapKey(workspaceID, extensionID, key)] = append([]byte(nil), value...)
	return nil
}

func (f *fakeSecrets) GetSecret(_ context.Context, workspaceID, extensionID, key string) ([]byte, bool, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	value, ok := f.values[secretMapKey(workspaceID, extensionID, key)]
	if !ok {
		return nil, false, nil
	}
	return append([]byte(nil), value...), true, nil
}

func (f *fakeSecrets) DeleteSecret(_ context.Context, workspaceID, extensionID, key string) error {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.deleteErr != nil {
		return f.deleteErr
	}
	delete(f.values, secretMapKey(workspaceID, extensionID, key))
	return nil
}

func (f *fakeSecrets) get(workspaceID, extensionID, key string) ([]byte, bool) {
	f.mu.Lock()
	defer f.mu.Unlock()
	value, ok := f.values[secretMapKey(workspaceID, extensionID, key)]
	return append([]byte(nil), value...), ok
}

type captureRenderer struct {
	mu    sync.Mutex
	pages []extension.Page
}

func (c *captureRenderer) RenderExtensionPage(w http.ResponseWriter, _ *http.Request, page extension.Page) error {
	c.mu.Lock()
	c.pages = append(c.pages, page)
	c.mu.Unlock()
	_, err := io.WriteString(w, string(page.Body))
	return err
}

func testService(repo EndpointRepository, jobs extension.JobQueue, secrets extension.SecretStore) *service {
	return &service{
		repo:    repo,
		jobs:    jobs,
		secrets: secrets,
		now:     time.Now,
	}
}

func withInfo(r *http.Request, workspaceID string) *http.Request {
	ctx := extension.WithRequestInfo(r.Context(), extension.RequestInfo{
		WorkspaceID: workspaceID,
		UserID:      "user-1",
		UserName:    "Tester",
		CSRFToken:   "test-csrf-token",
		Path:        r.URL.Path,
	})
	ctx = extension.WithPageRenderer(ctx, &captureRenderer{})
	return r.WithContext(ctx)
}

func assertContains(t *testing.T, body, want string) {
	t.Helper()
	if !strings.Contains(body, want) {
		t.Fatalf("body does not contain %q:\n%s", want, body)
	}
}

func assertNotContains(t *testing.T, body, unwanted string) {
	t.Helper()
	if strings.Contains(body, unwanted) {
		t.Fatalf("body unexpectedly contains %q:\n%s", unwanted, body)
	}
}

func TestValidateURL(t *testing.T) {
	tests := []struct {
		name       string
		raw        string
		allowLocal bool
		wantErr    bool
	}{
		{name: "public https", raw: "https://example.com/hooks/manja", wantErr: false},
		{name: "public http with port", raw: "http://example.com:8080/hook", wantErr: false},
		{name: "empty", raw: "", wantErr: true},
		{name: "relative", raw: "/hooks/manja", wantErr: true},
		{name: "ftp scheme", raw: "ftp://example.com/hook", wantErr: true},
		{name: "no host", raw: "https:///hook", wantErr: true},
		{name: "userinfo", raw: "https://user:pass@example.com/hook", wantErr: true},
		{name: "too long", raw: "https://example.com/" + strings.Repeat("a", maxURLLength), wantErr: true},
		{name: "loopback rejected by default", raw: "http://127.0.0.1:8080/hook", wantErr: true},
		{name: "loopback allowed explicitly", raw: "http://127.0.0.1:8080/hook", allowLocal: true, wantErr: false},
		{name: "localhost rejected by default", raw: "http://localhost:8080/hook", wantErr: true},
		{name: "localhost allowed explicitly", raw: "http://localhost:8080/hook", allowLocal: true, wantErr: false},
		{name: "ipv6 loopback rejected", raw: "http://[::1]:8080/hook", wantErr: true},
		{name: "private ip rejected by default", raw: "http://10.0.0.5/hook", wantErr: true},
		{name: "private ip allowed explicitly", raw: "http://10.0.0.5/hook", allowLocal: true, wantErr: false},
		{name: "private ipv6 rejected", raw: "http://[fd00::1]/hook", wantErr: true},
		{name: "metadata ip always rejected", raw: "http://169.254.169.254/latest/meta-data", wantErr: true},
		{name: "metadata ip rejected even with local", raw: "http://169.254.169.254/latest/meta-data", allowLocal: true, wantErr: true},
		{name: "metadata hostname rejected", raw: "http://metadata.google.internal/computeMetadata/v1/", wantErr: true},
		{name: "metadata hostname rejected with local", raw: "http://metadata.google.internal/computeMetadata/v1/", allowLocal: true, wantErr: true},
		{name: "ipv6 link local rejected", raw: "http://[fe80::1]/hook", wantErr: true},
		{name: "ipv6 link local zone rejected", raw: "http://[fe80::1%25eth0]/hook", wantErr: true},
		{name: "unspecified rejected", raw: "http://0.0.0.0:8080/hook", wantErr: true},
		{name: "decimal encoded loopback rejected", raw: "http://2130706433/hook", wantErr: true},
		{name: "hex encoded loopback rejected", raw: "http://0x7f000001/hook", wantErr: true},
	}
	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			err := ValidateURL(tc.raw, tc.allowLocal)
			if tc.wantErr && err == nil {
				t.Fatalf("ValidateURL(%q, %v) = nil, want error", tc.raw, tc.allowLocal)
			}
			if !tc.wantErr && err != nil {
				t.Fatalf("ValidateURL(%q, %v) = %v, want nil", tc.raw, tc.allowLocal, err)
			}
		})
	}
}

func TestEventPatterns(t *testing.T) {
	if !matchesEventPattern("*", "opportunity.stage_changed") {
		t.Fatal("wildcard did not match")
	}
	if !matchesEventPattern("opportunity.stage_changed", "opportunity.stage_changed") {
		t.Fatal("exact pattern did not match")
	}
	if matchesEventPattern("opportunity.stage_changed", "opportunity.created") {
		t.Fatal("exact pattern matched wrong event")
	}
	if !matchesEventPattern("opportunity.stage_changed, person.created", "person.created") {
		t.Fatal("comma-separated pattern did not match second event")
	}
	if matchesEventPattern("opportunity.stage_changed,person.created", "note.added") {
		t.Fatal("comma-separated pattern matched unrelated event")
	}
	if matchesEventPattern("", "anything.created") {
		t.Fatal("empty pattern matched")
	}

	normalized, err := ValidateEventPattern(" opportunity.stage_changed , person.created , opportunity.stage_changed ")
	if err != nil {
		t.Fatalf("ValidateEventPattern returned error: %v", err)
	}
	if normalized != "opportunity.stage_changed,person.created" {
		t.Fatalf("normalized pattern = %q", normalized)
	}
	if _, err := ValidateEventPattern("* , opportunity.stage_changed"); err == nil {
		t.Fatal("wildcard combined with exact name should fail")
	}
	if _, err := ValidateEventPattern("StageChanged"); err == nil {
		t.Fatal("invalid event name should fail")
	}
	if got, err := ValidateEventPattern("*"); err != nil || got != "*" {
		t.Fatalf("wildcard normalize = %q, %v", got, err)
	}
}

func TestEventHandlerEnqueuesDeliverJobs(t *testing.T) {
	repo := newFakeRepo()
	jobs := &fakeJobs{}
	svc := testService(repo, jobs, newFakeSecrets())

	epAll := repo.add(Endpoint{WorkspaceID: testWorkspace, Name: "all", URL: "https://example.com/a", EventPattern: "*", Enabled: true})
	epStage := repo.add(Endpoint{WorkspaceID: testWorkspace, Name: "stage", URL: "https://example.com/b", EventPattern: "opportunity.stage_changed,person.created", Enabled: true})
	epOtherEvent := repo.add(Endpoint{WorkspaceID: testWorkspace, Name: "other", URL: "https://example.com/c", EventPattern: "person.created", Enabled: true})
	repo.add(Endpoint{WorkspaceID: testWorkspace, Name: "disabled", URL: "https://example.com/d", EventPattern: "*", Enabled: false})
	repo.add(Endpoint{WorkspaceID: otherWorkspace, Name: "other-ws", URL: "https://example.com/e", EventPattern: "*", Enabled: true})

	occurred := time.Date(2026, 12, 30, 12, 0, 0, 0, time.UTC)
	event := extension.Event{
		ID:          42,
		Name:        "opportunity.stage_changed",
		WorkspaceID: testWorkspace,
		ActorID:     "user-1",
		EntityType:  "opportunity",
		EntityID:    "opp-1",
		Payload:     map[string]any{"is_won": true},
		OccurredAt:  occurred,
	}
	if err := svc.handleEvent(context.Background(), event); err != nil {
		t.Fatalf("handleEvent returned error: %v", err)
	}
	if len(jobs.requests) != 2 {
		t.Fatalf("enqueued %d jobs, want 2", len(jobs.requests))
	}
	gotByEndpoint := map[string]extension.JobRequest{}
	for _, request := range jobs.requests {
		if request.WorkspaceID != testWorkspace || request.ExtensionID != extensionID || request.Name != jobDeliver {
			t.Fatalf("unexpected job request: %+v", request)
		}
		if request.IdempotencyKey != fmt.Sprintf("webhook:%s:%d", endpointIDFromRequest(t, request), int64(42)) {
			t.Fatalf("unexpected idempotency key %q", request.IdempotencyKey)
		}
		encoded, err := json.Marshal(request.Payload)
		if err != nil {
			t.Fatalf("marshal payload: %v", err)
		}
		var payload deliverPayload
		if err := json.Unmarshal(encoded, &payload); err != nil {
			t.Fatalf("unmarshal payload: %v", err)
		}
		gotByEndpoint[payload.EndpointID] = request
		if payload.EventID != 42 || payload.EventName != event.Name || payload.EntityType != "opportunity" || payload.EntityID != "opp-1" {
			t.Fatalf("unexpected payload %+v", payload)
		}
		if !payload.OccurredAt.Equal(occurred) {
			t.Fatalf("payload occurred_at = %v, want %v", payload.OccurredAt, occurred)
		}
		if won, _ := payload.Payload["is_won"].(bool); !won {
			t.Fatalf("payload data lost: %+v", payload.Payload)
		}
	}
	if _, ok := gotByEndpoint[epAll.ID]; !ok {
		t.Fatal("wildcard endpoint did not receive job")
	}
	if _, ok := gotByEndpoint[epStage.ID]; !ok {
		t.Fatal("comma-pattern endpoint did not receive job")
	}
	if _, ok := gotByEndpoint[epOtherEvent.ID]; ok {
		t.Fatal("non-matching endpoint received job")
	}

	// Enqueue failure must propagate so the outbox retries.
	jobs.err = errors.New("queue down")
	jobs.requests = nil
	if err := svc.handleEvent(context.Background(), event); err == nil {
		t.Fatal("handleEvent returned nil when enqueue failed")
	}
}

func endpointIDFromRequest(t *testing.T, request extension.JobRequest) string {
	t.Helper()
	encoded, err := json.Marshal(request.Payload)
	if err != nil {
		t.Fatalf("marshal payload: %v", err)
	}
	var payload deliverPayload
	if err := json.Unmarshal(encoded, &payload); err != nil {
		t.Fatalf("unmarshal payload: %v", err)
	}
	return payload.EndpointID
}

func TestDeliverSignsBodyAndSetsHeaders(t *testing.T) {
	var mu sync.Mutex
	var gotBody []byte
	var gotHeaders http.Header
	hits := 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		body, _ := io.ReadAll(r.Body)
		mu.Lock()
		hits++
		gotBody = body
		gotHeaders = r.Header.Clone()
		mu.Unlock()
		w.WriteHeader(http.StatusNoContent)
	}))
	defer server.Close()

	repo := newFakeRepo()
	secret := []byte("super-secret-signing-key")
	ep := repo.add(Endpoint{
		WorkspaceID: testWorkspace, Name: "local", URL: server.URL + "/hook",
		EventPattern: "*", Enabled: true, AllowLocal: true,
	})
	secrets := newFakeSecrets()
	if err := secrets.PutSecret(context.Background(), testWorkspace, extensionID, secretKey(ep.ID), secret); err != nil {
		t.Fatalf("put secret: %v", err)
	}
	svc := testService(repo, &fakeJobs{}, secrets)

	occurred := time.Date(2026, 12, 30, 13, 45, 0, 0, time.UTC)
	payload := deliverPayload{
		EndpointID: ep.ID,
		EventID:    77,
		EventName:  "opportunity.stage_changed",
		EntityType: "opportunity",
		EntityID:   "opp-9",
		Payload:    map[string]any{"is_won": true, "stage": "Won"},
		OccurredAt: occurred,
	}
	rawPayload, err := json.Marshal(payload)
	if err != nil {
		t.Fatalf("marshal payload: %v", err)
	}
	job := extension.Job{
		ID: 5, ExtensionID: extensionID, WorkspaceID: testWorkspace,
		Name: jobDeliver, Payload: rawPayload, Attempts: 0,
	}
	if err := svc.handleDeliver(context.Background(), job); err != nil {
		t.Fatalf("handleDeliver returned error: %v", err)
	}

	mu.Lock()
	defer mu.Unlock()
	if hits != 1 {
		t.Fatalf("server hits = %d, want 1", hits)
	}
	if got := gotHeaders.Get("X-Manja-Event"); got != "opportunity.stage_changed" {
		t.Fatalf("X-Manja-Event = %q", got)
	}
	wantDelivery := fmt.Sprintf("77:%s", ep.ID)
	if got := gotHeaders.Get("X-Manja-Delivery"); got != wantDelivery {
		t.Fatalf("X-Manja-Delivery = %q, want %q", got, wantDelivery)
	}
	mac := hmac.New(sha256.New, secret)
	_, _ = mac.Write(gotBody)
	wantSignature := "sha256=" + hex.EncodeToString(mac.Sum(nil))
	if got := gotHeaders.Get("X-Manja-Signature"); got != wantSignature {
		t.Fatalf("X-Manja-Signature = %q, want %q", got, wantSignature)
	}
	if got := gotHeaders.Get("Content-Type"); got != "application/json" {
		t.Fatalf("Content-Type = %q", got)
	}

	var body deliveryBody
	if err := json.Unmarshal(gotBody, &body); err != nil {
		t.Fatalf("decode body: %v\n%s", err, gotBody)
	}
	if body.EventID != 77 || body.EventName != "opportunity.stage_changed" || body.WorkspaceID != testWorkspace {
		t.Fatalf("unexpected body identity fields: %+v", body)
	}
	if body.EntityType != "opportunity" || body.EntityID != "opp-9" {
		t.Fatalf("unexpected body entity fields: %+v", body)
	}
	if won, _ := body.Payload["is_won"].(bool); !won || body.Payload["stage"] != "Won" {
		t.Fatalf("unexpected body payload: %+v", body.Payload)
	}
	if !body.OccurredAt.Equal(occurred) {
		t.Fatalf("body occurred_at = %v, want %v", body.OccurredAt, occurred)
	}
	if !strings.Contains(string(gotBody), `"workspace_id"`) || !strings.Contains(string(gotBody), `"entity_type"`) {
		t.Fatalf("body missing expected keys: %s", gotBody)
	}
}

func TestDeliverHandlesStatusRedirectsAndDisabledEndpoints(t *testing.T) {
	t.Run("non-2xx returns error", func(t *testing.T) {
		server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			w.WriteHeader(http.StatusInternalServerError)
		}))
		defer server.Close()
		err := runDeliverAgainst(t, server.URL+"/hook", true, true)
		if err == nil || !strings.Contains(err.Error(), "500") {
			t.Fatalf("handleDeliver error = %v, want HTTP 500 error", err)
		}
	})

	t.Run("redirects are not followed", func(t *testing.T) {
		var mu sync.Mutex
		redirectHits, targetHits := 0, 0
		server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			mu.Lock()
			defer mu.Unlock()
			if r.URL.Path == "/redirect" {
				redirectHits++
				http.Redirect(w, r, "/target", http.StatusFound)
				return
			}
			targetHits++
			w.WriteHeader(http.StatusOK)
		}))
		defer server.Close()
		err := runDeliverAgainst(t, server.URL+"/redirect", true, true)
		if err == nil || !strings.Contains(err.Error(), "302") {
			t.Fatalf("handleDeliver error = %v, want HTTP 302 error", err)
		}
		mu.Lock()
		defer mu.Unlock()
		if redirectHits != 1 || targetHits != 0 {
			t.Fatalf("hits redirect=%d target=%d, want redirect=1 target=0", redirectHits, targetHits)
		}
	})

	t.Run("disabled endpoint returns nil without request", func(t *testing.T) {
		hits := 0
		server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			hits++
			w.WriteHeader(http.StatusOK)
		}))
		defer server.Close()
		if err := runDeliverAgainst(t, server.URL+"/hook", false, true); err != nil {
			t.Fatalf("handleDeliver error = %v, want nil", err)
		}
		if hits != 0 {
			t.Fatalf("hits = %d, want 0", hits)
		}
	})

	t.Run("deleted endpoint returns nil", func(t *testing.T) {
		repo := newFakeRepo()
		secrets := newFakeSecrets()
		svc := testService(repo, &fakeJobs{}, secrets)
		payload, _ := json.Marshal(deliverPayload{
			EndpointID: "00000000-0000-0000-0000-000000000999",
			EventID:    1, EventName: "person.created",
		})
		job := extension.Job{ExtensionID: extensionID, WorkspaceID: testWorkspace, Name: jobDeliver, Payload: payload}
		if err := svc.handleDeliver(context.Background(), job); err != nil {
			t.Fatalf("handleDeliver error = %v, want nil", err)
		}
	})

	t.Run("loopback blocked without explicit permission", func(t *testing.T) {
		hits := 0
		server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			hits++
			w.WriteHeader(http.StatusOK)
		}))
		defer server.Close()
		repo := newFakeRepo()
		ep := repo.add(Endpoint{
			WorkspaceID: testWorkspace, Name: "blocked", URL: server.URL + "/hook",
			EventPattern: "*", Enabled: true,
		})
		secrets := newFakeSecrets()
		if err := secrets.PutSecret(context.Background(), testWorkspace, extensionID, secretKey(ep.ID), []byte("secret")); err != nil {
			t.Fatalf("put secret: %v", err)
		}
		svc := testService(repo, &fakeJobs{}, secrets)
		raw, _ := json.Marshal(deliverPayload{EndpointID: ep.ID, EventID: 3, EventName: "person.created"})
		err := svc.handleDeliver(context.Background(), extension.Job{
			ExtensionID: extensionID, WorkspaceID: testWorkspace, Name: jobDeliver, Payload: raw,
		})
		if err == nil || !strings.Contains(err.Error(), "unsafe target") {
			t.Fatalf("handleDeliver error = %v, want unsafe target", err)
		}
		if hits != 0 {
			t.Fatalf("hits = %d, want 0", hits)
		}
	})

	t.Run("missing secret returns error", func(t *testing.T) {
		repo := newFakeRepo()
		ep := repo.add(Endpoint{WorkspaceID: testWorkspace, Name: "x", URL: "https://example.com/hook", EventPattern: "*", Enabled: true})
		svc := testService(repo, &fakeJobs{}, newFakeSecrets())
		payload, _ := json.Marshal(deliverPayload{EndpointID: ep.ID, EventID: 2, EventName: "person.created"})
		job := extension.Job{ExtensionID: extensionID, WorkspaceID: testWorkspace, Name: jobDeliver, Payload: payload}
		if err := svc.handleDeliver(context.Background(), job); err == nil {
			t.Fatal("handleDeliver returned nil for missing secret")
		}
	})
}

func runDeliverAgainst(t *testing.T, target string, enabled bool, withSecret bool) error {
	t.Helper()
	repo := newFakeRepo()
	ep := repo.add(Endpoint{
		WorkspaceID: testWorkspace, Name: "test", URL: target,
		EventPattern: "*", Enabled: enabled, AllowLocal: true,
	})
	secrets := newFakeSecrets()
	if withSecret {
		if err := secrets.PutSecret(context.Background(), testWorkspace, extensionID, secretKey(ep.ID), []byte("secret")); err != nil {
			t.Fatalf("put secret: %v", err)
		}
	}
	svc := testService(repo, &fakeJobs{}, secrets)
	raw, err := json.Marshal(deliverPayload{
		EndpointID: ep.ID, EventID: 10, EventName: "opportunity.created",
		EntityType: "opportunity", EntityID: "opp-1", Payload: map[string]any{"name": "Deal"},
	})
	if err != nil {
		t.Fatalf("marshal payload: %v", err)
	}
	return svc.handleDeliver(context.Background(), extension.Job{
		ID: 1, ExtensionID: extensionID, WorkspaceID: testWorkspace, Name: jobDeliver, Payload: raw,
	})
}

func TestUIPagesCreateShowsSecretOnceAndEscapes(t *testing.T) {
	repo := newFakeRepo()
	secrets := newFakeSecrets()
	svc := testService(repo, &fakeJobs{}, secrets)

	form := url.Values{}
	form.Set("name", "My <script>alert(1)</script> hook")
	form.Set("url", "https://example.com/hook?a=1&b=2")
	form.Set("event_pattern", "opportunity.stage_changed")
	form.Set("csrf_token", "test-csrf-token")
	req := httptest.NewRequest(http.MethodPost, "/ext/webhooks", strings.NewReader(form.Encode()))
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	req = withInfo(req, testWorkspace)
	rec := httptest.NewRecorder()
	svc.handleCreate(rec, req)
	if rec.Code != http.StatusOK {
		t.Fatalf("POST create status = %d, want 200", rec.Code)
	}
	body := rec.Body.String()
	assertContains(t, body, "Endpoint created.")
	assertContains(t, body, "Signing secret created")
	assertContains(t, body, "test-csrf-token")
	assertLooksEscaped(t, body, "My &lt;script&gt;alert(1)&lt;/script&gt; hook")
	assertNotContains(t, body, "<script>alert(1)</script>")
	assertContains(t, body, "https://example.com/hook?a=1&amp;b=2")
	assertNotContains(t, body, "?allow_local")

	if repo.count() != 1 {
		t.Fatalf("endpoint count = %d, want 1", repo.count())
	}
	ep := repo.lastCreated
	rawSecret, ok := secrets.get(testWorkspace, extensionID, secretKey(ep.ID))
	if !ok {
		t.Fatal("secret was not stored")
	}
	if len(rawSecret) < 40 {
		t.Fatalf("secret length = %d, want >= 40", len(rawSecret))
	}
	assertContains(t, body, string(rawSecret))
	if strings.Contains(req.URL.RawQuery, string(rawSecret)) {
		t.Fatal("secret leaked into URL")
	}

	// GET listing includes endpoint and actions, but never the secret again.
	getReq := withInfo(httptest.NewRequest(http.MethodGet, "/ext/webhooks", nil), testWorkspace)
	getRec := httptest.NewRecorder()
	svc.handleList(getRec, getReq)
	if getRec.Code != http.StatusOK {
		t.Fatalf("GET status = %d, want 200", getRec.Code)
	}
	listBody := getRec.Body.String()
	assertContains(t, listBody, "https://example.com/hook?a=1&amp;b=2")
	assertContains(t, listBody, "opportunity.stage_changed")
	assertContains(t, listBody, "Enabled")
	assertContains(t, listBody, "Delete")
	assertContains(t, listBody, "/ext/webhooks/"+ep.ID+"/delete")
	assertContains(t, listBody, "test-csrf-token")
	assertNotContains(t, listBody, string(rawSecret))
}

func assertLooksEscaped(t *testing.T, body, want string) {
	t.Helper()
	if !strings.Contains(body, want) {
		t.Fatalf("body missing escaped %q:\n%s", want, body)
	}
}

func TestUICreateValidationAndSecretFailure(t *testing.T) {
	t.Run("rejects local target without checkbox", func(t *testing.T) {
		repo := newFakeRepo()
		secrets := newFakeSecrets()
		svc := testService(repo, &fakeJobs{}, secrets)
		form := url.Values{
			"name":          {"local"},
			"url":           {"http://127.0.0.1:9999/hook"},
			"event_pattern": {"*"},
		}
		req := httptest.NewRequest(http.MethodPost, "/ext/webhooks", strings.NewReader(form.Encode()))
		req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
		req = withInfo(req, testWorkspace)
		rec := httptest.NewRecorder()
		svc.handleCreate(rec, req)
		assertContains(t, rec.Body.String(), "Allow local development targets")
		if repo.count() != 0 {
			t.Fatalf("endpoint count = %d, want 0", repo.count())
		}
	})

	t.Run("allows local target with checkbox", func(t *testing.T) {
		repo := newFakeRepo()
		secrets := newFakeSecrets()
		svc := testService(repo, &fakeJobs{}, secrets)
		form := url.Values{
			"name":          {"local"},
			"url":           {"http://127.0.0.1:9999/hook"},
			"event_pattern": {"*"},
			"allow_local":   {"1"},
		}
		req := httptest.NewRequest(http.MethodPost, "/ext/webhooks", strings.NewReader(form.Encode()))
		req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
		req = withInfo(req, testWorkspace)
		rec := httptest.NewRecorder()
		svc.handleCreate(rec, req)
		if repo.count() != 1 {
			t.Fatalf("endpoint count = %d, want 1", repo.count())
		}
		assertContains(t, rec.Body.String(), "Signing secret created")
	})

	t.Run("rejects metadata target even with checkbox", func(t *testing.T) {
		repo := newFakeRepo()
		secrets := newFakeSecrets()
		svc := testService(repo, &fakeJobs{}, secrets)
		form := url.Values{
			"name":          {"metadata"},
			"url":           {"http://169.254.169.254/latest/meta-data"},
			"event_pattern": {"*"},
			"allow_local":   {"1"},
		}
		req := httptest.NewRequest(http.MethodPost, "/ext/webhooks", strings.NewReader(form.Encode()))
		req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
		req = withInfo(req, testWorkspace)
		rec := httptest.NewRecorder()
		svc.handleCreate(rec, req)
		assertContains(t, rec.Body.String(), "not allowed")
		if repo.count() != 0 {
			t.Fatalf("endpoint count = %d, want 0", repo.count())
		}
	})

	t.Run("secret storage unavailable surfaces clear error and rolls back", func(t *testing.T) {
		repo := newFakeRepo()
		secrets := newFakeSecrets()
		secrets.putErr = errors.New("extension secret storage is not configured; set MANJA_SECRET_KEY")
		svc := testService(repo, &fakeJobs{}, secrets)
		form := url.Values{
			"name":          {"public"},
			"url":           {"https://example.com/hook"},
			"event_pattern": {"*"},
		}
		req := httptest.NewRequest(http.MethodPost, "/ext/webhooks", strings.NewReader(form.Encode()))
		req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
		req = withInfo(req, testWorkspace)
		rec := httptest.NewRecorder()
		svc.handleCreate(rec, req)
		body := rec.Body.String()
		assertContains(t, body, "Could not store signing secret")
		assertContains(t, body, "MANJA_SECRET_KEY")
		if repo.count() != 0 {
			t.Fatalf("endpoint count = %d, want 0 after secret failure rollback", repo.count())
		}
	})

	t.Run("missing workspace context is forbidden", func(t *testing.T) {
		svc := testService(newFakeRepo(), &fakeJobs{}, newFakeSecrets())
		rec := httptest.NewRecorder()
		svc.handleList(rec, httptest.NewRequest(http.MethodGet, "/ext/webhooks", nil))
		if rec.Code != http.StatusForbidden {
			t.Fatalf("status = %d, want 403", rec.Code)
		}
	})
}

func TestUIToggleDeleteOwnershipAndRedirects(t *testing.T) {
	repo := newFakeRepo()
	secrets := newFakeSecrets()
	svc := testService(repo, &fakeJobs{}, secrets)
	ep := repo.add(Endpoint{
		WorkspaceID: testWorkspace, Name: "hook", URL: "https://example.com/hook",
		EventPattern: "*", Enabled: true,
	})
	// A second workspace's endpoint must not be dictionary-addressable.
	otherEP := repo.add(Endpoint{
		WorkspaceID: otherWorkspace, Name: "other", URL: "https://example.com/other",
		EventPattern: "*", Enabled: true,
	})
	if err := secrets.PutSecret(context.Background(), testWorkspace, extensionID, secretKey(ep.ID), []byte("secret")); err != nil {
		t.Fatalf("put secret: %v", err)
	}

	// Cross-workspace toggle and delete do nothing and redirect with flash.
	for _, action := range []string{"toggle", "delete"} {
		req := withInfo(httptest.NewRequest(http.MethodPost, "/ext/webhooks/"+ep.ID+"/"+action, nil), otherWorkspace)
		req.SetPathValue("id", ep.ID)
		rec := httptest.NewRecorder()
		if action == "toggle" {
			svc.handleToggle(rec, req)
		} else {
			svc.handleDelete(rec, req)
		}
		if rec.Code != http.StatusSeeOther {
			t.Fatalf("%s status = %d, want 303", action, rec.Code)
		}
		if loc := rec.Header().Get("Location"); !strings.Contains(loc, "not+found") && !strings.Contains(loc, "not%20found") {
			t.Fatalf("%s Location = %q, want not found flash", action, loc)
		}
	}
	still, found, _ := repo.GetEndpoint(context.Background(), testWorkspace, ep.ID)
	if !found || !still.Enabled {
		t.Fatalf("cross-workspace action modified endpoint: %+v found=%v", still, found)
	}

	// Toggle in the owning workspace flips state and redirects with flash.
	req := withInfo(httptest.NewRequest(http.MethodPost, "/ext/webhooks/"+ep.ID+"/toggle", nil), testWorkspace)
	req.SetPathValue("id", ep.ID)
	rec := httptest.NewRecorder()
	svc.handleToggle(rec, req)
	if rec.Code != http.StatusSeeOther {
		t.Fatalf("toggle status = %d, want 303", rec.Code)
	}
	loc := rec.Header().Get("Location")
	if !strings.HasPrefix(loc, "/ext/webhooks?flash=") || !strings.Contains(loc, "disabled") {
		t.Fatalf("toggle Location = %q", loc)
	}
	updated, _, _ := repo.GetEndpoint(context.Background(), testWorkspace, ep.ID)
	if updated.Enabled {
		t.Fatal("endpoint still enabled after toggle")
	}
	// Ensure flash is rendered when the user follows the redirect.
	getReq := withInfo(httptest.NewRequest(http.MethodGet, loc, nil), testWorkspace)
	getRec := httptest.NewRecorder()
	svc.handleList(getRec, getReq)
	assertContains(t, getRec.Body.String(), "Endpoint disabled.")

	// Delete in the owning workspace removes SQL row and secret.
	req = withInfo(httptest.NewRequest(http.MethodPost, "/ext/webhooks/"+ep.ID+"/delete", nil), testWorkspace)
	req.SetPathValue("id", ep.ID)
	rec = httptest.NewRecorder()
	svc.handleDelete(rec, req)
	if rec.Code != http.StatusSeeOther {
		t.Fatalf("delete status = %d, want 303", rec.Code)
	}
	if _, found, _ := repo.GetEndpoint(context.Background(), testWorkspace, ep.ID); found {
		t.Fatal("endpoint was not deleted")
	}
	if _, ok := secrets.get(testWorkspace, extensionID, secretKey(ep.ID)); ok {
		t.Fatal("signing secret was not deleted")
	}
	if _, ok := secrets.get(testWorkspace, extensionID, secretKey(otherEP.ID)); ok {
		t.Fatal("unexpected secret for other endpoint")
	}

	// Invalid endpoint ID is rejected without touching storage.
	req = withInfo(httptest.NewRequest(http.MethodPost, "/ext/webhooks/not-a-uuid/delete", nil), testWorkspace)
	req.SetPathValue("id", "not-a-uuid")
	rec = httptest.NewRecorder()
	svc.handleDelete(rec, req)
	if rec.Code != http.StatusSeeOther {
		t.Fatalf("invalid id delete status = %d, want 303", rec.Code)
	}
	if len(secrets.values) != 0 {
		t.Fatalf("secret map not empty: %+v", secrets.values)
	}
}

type stubStorage struct{}

func (stubStorage) Exec(context.Context, string, ...any) (pgconn.CommandTag, error) {
	return pgconn.CommandTag{}, errors.New("unused")
}

func (stubStorage) Query(context.Context, string, ...any) (pgx.Rows, error) {
	return nil, errors.New("unused")
}

func (stubStorage) QueryRow(context.Context, string, ...any) pgx.Row { return stubRow{} }

type stubRow struct{}

func (stubRow) Scan(...any) error { return pgx.ErrNoRows }

func TestRegisterContributesPlatformPieces(t *testing.T) {
	deps := extension.Deps{
		Storage: stubStorage{},
		Jobs:    &fakeJobs{},
		Secrets: newFakeSecrets(),
	}
	registry, err := extension.NewRegistry([]extension.Extension{New()}, deps)
	if err != nil {
		t.Fatalf("NewRegistry returned error: %v", err)
	}
	descriptor, ok := registry.Descriptor("webhooks")
	if !ok {
		t.Fatal("descriptor missing")
	}
	if descriptor.Name != "Webhooks" || descriptor.Version != "1.0.0" || descriptor.DefaultEnabled {
		t.Fatalf("unexpected descriptor: %+v", descriptor)
	}
	if got := registry.DefaultEnabled("webhooks"); got {
		t.Fatal("default enabled = true, want false")
	}
	nav := registry.NavItems()
	if len(nav) != 1 || nav[0].Label != "Webhooks" || nav[0].Href != "/ext/webhooks" || nav[0].Icon != "external-link" {
		t.Fatalf("unexpected nav items: %+v", nav)
	}
	migrations := registry.Migrations()
	if len(migrations) != 1 {
		t.Fatalf("migrations = %d, want 1", len(migrations))
	}
	sql := migrations[0].SQL
	for _, want := range []string{"CREATE TABLE webhook_endpoints", "id uuid", "DEFAULT gen_random_uuid()", "workspace_id uuid", "name text", "url text", "event_pattern text", "enabled boolean", "created_at", "updated_at"} {
		if !strings.Contains(sql, want) {
			t.Fatalf("migration missing %q:\n%s", want, sql)
		}
	}
	if strings.Contains(strings.ToLower(sql), "secret") {
		t.Fatalf("migration must not store secrets:\n%s", sql)
	}

	routes := registry.Routes()
	gotRoutes := map[string]bool{}
	for _, route := range routes {
		gotRoutes[route.Method+" "+route.Path] = true
	}
	for _, want := range []string{"GET /", "POST /", "POST /{id}/toggle", "POST /{id}/delete"} {
		if !gotRoutes[want] {
			t.Fatalf("missing route %q in %+v", want, routes)
		}
	}
	if _, ok := registry.JobHandler("webhooks", "deliver"); !ok {
		t.Fatal("deliver job handler missing")
	}
	handlers := registry.HandlersFor("opportunity.stage_changed")
	if len(handlers) != 1 || handlers[0].ExtensionID != "webhooks" {
		t.Fatalf("wildcard event handler missing: %+v", handlers)
	}
}

func TestRegisterRequiresStorageAndJobs(t *testing.T) {
	if _, err := extension.NewRegistry([]extension.Extension{New()}, extension.Deps{Jobs: &fakeJobs{}}); err == nil {
		t.Fatal("NewRegistry succeeded without storage")
	}
	if _, err := extension.NewRegistry([]extension.Extension{New()}, extension.Deps{Storage: stubStorage{}}); err == nil {
		t.Fatal("NewRegistry succeeded without jobs")
	}
}
