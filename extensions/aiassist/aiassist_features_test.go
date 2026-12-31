package aiassist

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"net/http/httptest"
	"net/url"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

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

type fakeSettings struct {
	mu     sync.Mutex
	values map[string]json.RawMessage
	err    error
}

func newFakeSettings() *fakeSettings {
	return &fakeSettings{values: make(map[string]json.RawMessage)}
}

func fakeSettingKey(workspaceID, extensionID, key string) string {
	return workspaceID + "\x00" + extensionID + "\x00" + key
}

func (f *fakeSettings) GetSetting(_ context.Context, workspaceID, extensionID, key string) (json.RawMessage, bool, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.err != nil {
		return nil, false, f.err
	}
	raw, ok := f.values[fakeSettingKey(workspaceID, extensionID, key)]
	if !ok {
		return nil, false, nil
	}
	return append(json.RawMessage(nil), raw...), true, nil
}

func (f *fakeSettings) SetSetting(_ context.Context, workspaceID, extensionID, key string, value any) error {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.err != nil {
		return f.err
	}
	raw, err := json.Marshal(value)
	if err != nil {
		return err
	}
	f.values[fakeSettingKey(workspaceID, extensionID, key)] = raw
	return nil
}

func (f *fakeSettings) DeleteSetting(_ context.Context, workspaceID, extensionID, key string) error {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.err != nil {
		return f.err
	}
	delete(f.values, fakeSettingKey(workspaceID, extensionID, key))
	return nil
}

func (f *fakeSettings) stringValue(t *testing.T, workspaceID, key string) string {
	t.Helper()
	f.mu.Lock()
	defer f.mu.Unlock()
	raw, ok := f.values[fakeSettingKey(workspaceID, extensionID, key)]
	if !ok {
		return ""
	}
	var value string
	if err := json.Unmarshal(raw, &value); err != nil {
		t.Fatalf("unmarshal setting %s: %v", key, err)
	}
	return value
}

type fakeSecrets struct {
	mu        sync.Mutex
	values    map[string][]byte
	putErr    error
	getErr    error
	deleteErr error
}

func newFakeSecrets() *fakeSecrets {
	return &fakeSecrets{values: make(map[string][]byte)}
}

func fakeSecretKey(workspaceID, extensionID, key string) string {
	return workspaceID + "\x00" + extensionID + "\x00" + key
}

func (f *fakeSecrets) PutSecret(_ context.Context, workspaceID, extensionID, key string, value []byte) error {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.putErr != nil {
		return f.putErr
	}
	f.values[fakeSecretKey(workspaceID, extensionID, key)] = append([]byte(nil), value...)
	return nil
}

func (f *fakeSecrets) GetSecret(_ context.Context, workspaceID, extensionID, key string) ([]byte, bool, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.getErr != nil {
		return nil, false, f.getErr
	}
	raw, ok := f.values[fakeSecretKey(workspaceID, extensionID, key)]
	if !ok {
		return nil, false, nil
	}
	return append([]byte(nil), raw...), true, nil
}

func (f *fakeSecrets) DeleteSecret(_ context.Context, workspaceID, extensionID, key string) error {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.deleteErr != nil {
		return f.deleteErr
	}
	delete(f.values, fakeSecretKey(workspaceID, extensionID, key))
	return nil
}

func postFormRequestWithRenderer(info extension.RequestInfo, target string, form url.Values, renderer *testRenderer) *http.Request {
	req := postFormRequest(info, target, form)
	if renderer != nil {
		ctx := extension.WithPageRenderer(req.Context(), renderer)
		req = req.WithContext(ctx)
	}
	return req
}

func TestSaveSettingsValidationAndStorage(t *testing.T) {
	settings := newFakeSettings()
	secrets := newFakeSecrets()
	h := &handler{repo: newFakeRepo(), records: &fakeRecords{}, settings: settings, secrets: secrets}
	info := extension.RequestInfo{WorkspaceID: testWorkspace, UserID: "user1", CSRFToken: "token"}

	form := url.Values{
		"provider":      {"openai"},
		"base_url":      {"https://api.openai.com/v1"},
		"model":         {"  gpt-4o-mini  "},
		"system_prompt": {"  Be concise.  "},
	}
	rec := httptest.NewRecorder()
	h.saveSettings(rec, postFormRequest(info, "/ext/aiassist/settings", form))
	if rec.Code != http.StatusSeeOther {
		t.Fatalf("save settings status = %d", rec.Code)
	}
	if !strings.Contains(rec.Header().Get("Location"), "Settings+saved.") {
		t.Fatalf("save settings location = %q", rec.Header().Get("Location"))
	}
	for key, want := range map[string]string{
		settingProvider:     "openai",
		settingBaseURL:      "https://api.openai.com/v1",
		settingModel:        "gpt-4o-mini",
		settingSystemPrompt: "Be concise.",
	} {
		if got := settings.stringValue(t, testWorkspace, key); got != want {
			t.Errorf("setting %s = %q, want %q", key, got, want)
		}
	}

	invalidCases := []struct {
		name string
		form url.Values
		want string
	}{
		{name: "bad provider", form: url.Values{"provider": {"bogus"}, "base_url": {"https://example.com/v1"}, "model": {"m"}}, want: "Provider must be deterministic or openai."},
		{name: "ftp base url", form: url.Values{"provider": {"openai"}, "base_url": {"ftp://example.com/v1"}, "model": {"m"}}, want: "must use http or https"},
		{name: "relative base url", form: url.Values{"provider": {"openai"}, "base_url": {"/v1"}, "model": {"m"}}, want: "must use http or https"},
		{name: "userinfo base url", form: url.Values{"provider": {"openai"}, "base_url": {"https://user:pass@example.com/v1"}, "model": {"m"}}, want: "must not include user information"},
		{name: "query base url", form: url.Values{"provider": {"openai"}, "base_url": {"https://example.com/v1?x=1"}, "model": {"m"}}, want: "must not include a query or fragment"},
		{name: "empty model", form: url.Values{"provider": {"openai"}, "base_url": {"https://example.com/v1"}, "model": {"   "}}, want: "Model is required."},
		{name: "long model", form: url.Values{"provider": {"openai"}, "base_url": {"https://example.com/v1"}, "model": {strings.Repeat("a", 121)}}, want: "Model must be at most 120 characters."},
	}
	for _, tc := range invalidCases {
		t.Run(tc.name, func(t *testing.T) {
			// Reset settings before each invalid attempt to verify nothing is saved.
			before := newFakeSettings()
			before.values = make(map[string]json.RawMessage)
			hInvalid := &handler{repo: newFakeRepo(), records: &fakeRecords{}, settings: before, secrets: secrets}
			renderer := &testRenderer{}
			rec := httptest.NewRecorder()
			hInvalid.saveSettings(rec, postFormRequestWithRenderer(info, "/ext/aiassist/settings", tc.form, renderer))
			if rec.Code != http.StatusOK || !renderer.called {
				t.Fatalf("status=%d renderer=%v", rec.Code, renderer.called)
			}
			if !strings.Contains(string(renderer.page.Body), tc.want) {
				t.Fatalf("body missing %q: %s", tc.want, renderer.page.Body)
			}
			if len(before.values) != 0 {
				t.Fatalf("invalid settings were persisted: %+v", before.values)
			}
		})
	}
}

func TestAPIKeySecretStorageAndRendering(t *testing.T) {
	repo := newFakeRepo()
	settings := newFakeSettings()
	secrets := newFakeSecrets()
	h := &handler{repo: repo, records: &fakeRecords{}, settings: settings, secrets: secrets}
	info := extension.RequestInfo{WorkspaceID: testWorkspace, UserID: "user1", CSRFToken: "csrf-123"}

	rec := httptest.NewRecorder()
	h.saveAPIKey(rec, postFormRequest(info, "/ext/aiassist/settings/key", url.Values{"api_key": {"sk-test-secret"}}))
	if rec.Code != http.StatusSeeOther || !strings.Contains(rec.Header().Get("Location"), "API+key+saved.") {
		t.Fatalf("save key status=%d location=%q", rec.Code, rec.Header().Get("Location"))
	}
	raw, found, err := secrets.GetSecret(context.Background(), testWorkspace, extensionID, secretAPIKey)
	if err != nil || !found || string(raw) != "sk-test-secret" {
		t.Fatalf("stored secret = %q found=%v err=%v", raw, found, err)
	}

	renderer := &testRenderer{}
	req := newRequest(http.MethodGet, "/ext/aiassist/", info, renderer)
	rec = httptest.NewRecorder()
	h.index(rec, req)
	if rec.Code != http.StatusOK {
		t.Fatalf("index status = %d", rec.Code)
	}
	body := string(renderer.page.Body)
	for _, want := range []string{"API key configured", `type="password"`, `action="/ext/aiassist/settings"`, `action="/ext/aiassist/settings/key"`, `action="/ext/aiassist/settings/key/delete"`, "Clear API key"} {
		if !strings.Contains(body, want) {
			t.Errorf("index body missing %q", want)
		}
	}
	if strings.Contains(body, "sk-test-secret") {
		t.Fatalf("index rendered the API key")
	}

	rec = httptest.NewRecorder()
	h.deleteAPIKey(rec, postFormRequest(info, "/ext/aiassist/settings/key/delete", url.Values{}))
	if rec.Code != http.StatusSeeOther || !strings.Contains(rec.Header().Get("Location"), "API+key+cleared.") {
		t.Fatalf("delete key status=%d location=%q", rec.Code, rec.Header().Get("Location"))
	}
	if _, found, err := secrets.GetSecret(context.Background(), testWorkspace, extensionID, secretAPIKey); err != nil || found {
		t.Fatalf("secret still present: found=%v err=%v", found, err)
	}
	renderer = &testRenderer{}
	req = newRequest(http.MethodGet, "/ext/aiassist/", info, renderer)
	rec = httptest.NewRecorder()
	h.index(rec, req)
	body = string(renderer.page.Body)
	if !strings.Contains(body, "API key not configured") || strings.Contains(body, "Clear API key") {
		t.Fatalf("index after clear unexpected: %s", body)
	}
}

func TestSettingsAndSecretsUnavailable(t *testing.T) {
	info := extension.RequestInfo{WorkspaceID: testWorkspace, UserID: "user1", CSRFToken: "token"}

	// Nil settings store: save returns a clear 503.
	h := &handler{repo: newFakeRepo(), records: &fakeRecords{}}
	rec := httptest.NewRecorder()
	h.saveSettings(rec, postFormRequest(info, "/ext/aiassist/settings", url.Values{"provider": {"deterministic"}, "model": {"m"}}))
	if rec.Code != http.StatusServiceUnavailable || !strings.Contains(rec.Body.String(), "Settings storage is unavailable") {
		t.Fatalf("nil settings status=%d body=%q", rec.Code, rec.Body.String())
	}
	// Index still works with deterministic defaults.
	renderer := &testRenderer{}
	idxReq := newRequest(http.MethodGet, "/ext/aiassist/", info, renderer)
	rec = httptest.NewRecorder()
	h.index(rec, idxReq)
	if rec.Code != http.StatusOK {
		t.Fatalf("index with nil settings status=%d", rec.Code)
	}

	// Nil secret store: key save and clear return clear 503.
	rec = httptest.NewRecorder()
	h.saveAPIKey(rec, postFormRequest(info, "/ext/aiassist/settings/key", url.Values{"api_key": {"sk-test"}}))
	if rec.Code != http.StatusServiceUnavailable || !strings.Contains(rec.Body.String(), "MANJA_SECRET_KEY") {
		t.Fatalf("nil secrets status=%d body=%q", rec.Code, rec.Body.String())
	}
	rec = httptest.NewRecorder()
	h.deleteAPIKey(rec, postFormRequest(info, "/ext/aiassist/settings/key/delete", url.Values{}))
	if rec.Code != http.StatusServiceUnavailable || !strings.Contains(rec.Body.String(), "MANJA_SECRET_KEY") {
		t.Fatalf("nil secrets delete status=%d body=%q", rec.Code, rec.Body.String())
	}

	// Secret store present but missing MANJA_SECRET_KEY (PutSecret error).
	secrets := newFakeSecrets()
	secrets.putErr = errors.New("extension secret storage is not configured; set MANJA_SECRET_KEY")
	hSecrets := &handler{repo: newFakeRepo(), records: &fakeRecords{}, secrets: secrets}
	rec = httptest.NewRecorder()
	hSecrets.saveAPIKey(rec, postFormRequest(info, "/ext/aiassist/settings/key", url.Values{"api_key": {"sk-test"}}))
	if rec.Code != http.StatusServiceUnavailable || !strings.Contains(rec.Body.String(), "MANJA_SECRET_KEY") {
		t.Fatalf("unavailable secret key status=%d body=%q", rec.Code, rec.Body.String())
	}
	// Deterministic mode keeps working.
	renderer = &testRenderer{}
	idxReq = newRequest(http.MethodGet, "/ext/aiassist/", info, renderer)
	rec = httptest.NewRecorder()
	hSecrets.index(rec, idxReq)
	if rec.Code != http.StatusOK {
		t.Fatalf("index with unavailable secret store status=%d", rec.Code)
	}
}

func TestSettingsKeyHandlersRequireRequestInfo(t *testing.T) {
	h := &handler{repo: newFakeRepo(), records: &fakeRecords{}, settings: newFakeSettings(), secrets: newFakeSecrets()}
	handlers := []http.HandlerFunc{h.saveSettings, h.saveAPIKey, h.deleteAPIKey}
	for _, handle := range handlers {
		req := httptest.NewRequest(http.MethodPost, "/ext/aiassist/settings", strings.NewReader(""))
		req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
		rec := httptest.NewRecorder()
		handle(rec, req)
		if rec.Code != http.StatusInternalServerError || !strings.Contains(rec.Body.String(), "missing request context") {
			t.Fatalf("handler without context status=%d body=%q", rec.Code, rec.Body.String())
		}
	}
}

func TestValidateBaseURL(t *testing.T) {
	valid := []string{
		"https://api.openai.com/v1",
		"http://localhost:11434/v1",
		"http://127.0.0.1:8080/v1",
		"https://example.com",
	}
	for _, raw := range valid {
		if err := validateBaseURL(raw); err != nil {
			t.Errorf("validateBaseURL(%q) = %v, want nil", raw, err)
		}
	}
	invalid := []string{
		"",
		"not a url",
		"/v1",
		"ftp://example.com/v1",
		"https://",
		"https://user:pass@example.com/v1",
		"https://example.com/v1?x=1",
		"https://example.com/v1#frag",
		"https://example.com/v1\r\nX-Test: 1",
	}
	for _, raw := range invalid {
		if err := validateBaseURL(raw); err == nil {
			t.Errorf("validateBaseURL(%q) = nil, want error", raw)
		}
	}
}

func setupJobFixture(t *testing.T, cfg settingsConfig, apiKey string) (*handler, *fakeRepo, *fakeRecords, *fakeSecrets, Conversation, Message) {
	t.Helper()
	repo := newFakeRepo()
	ctx := context.Background()
	conv, err := repo.CreateConversation(ctx, testWorkspace, "user1", "Job chat")
	if err != nil {
		t.Fatalf("CreateConversation: %v", err)
	}
	userMsg, err := repo.AddMessage(ctx, testWorkspace, "user1", conv.ID, "user", "how many companies")
	if err != nil {
		t.Fatalf("AddMessage: %v", err)
	}
	settings := newFakeSettings()
	if cfg.Provider != "" || cfg.BaseURL != "" || cfg.Model != "" || cfg.SystemPrompt != "" {
		if err := writeSettings(ctx, settings, testWorkspace, cfg); err != nil {
			t.Fatalf("writeSettings: %v", err)
		}
	}
	secrets := newFakeSecrets()
	if apiKey != "" {
		if err := secrets.PutSecret(ctx, testWorkspace, extensionID, secretAPIKey, []byte(apiKey)); err != nil {
			t.Fatalf("PutSecret: %v", err)
		}
	}
	records := &fakeRecords{byKind: map[extension.RecordKind][]extension.Record{
		extension.RecordCompany: {
			{ID: "c1", Kind: extension.RecordCompany, Title: "Acme"},
			{ID: "c2", Kind: extension.RecordCompany, Title: "Globex"},
		},
	}}
	h := &handler{repo: repo, records: records, jobs: &fakeJobs{}, settings: settings, secrets: secrets}
	return h, repo, records, secrets, conv, userMsg
}

func replyJob(t *testing.T, workspaceID string, conv Conversation, userMsg Message, content string) extension.Job {
	t.Helper()
	payload, err := json.Marshal(generateReplyPayload{
		WorkspaceID:    workspaceID,
		ConversationID: conv.ID,
		UserMessageID:  userMsg.ID,
		Content:        content,
	})
	if err != nil {
		t.Fatalf("marshal payload: %v", err)
	}
	return extension.Job{
		ID:          1,
		ExtensionID: extensionID,
		WorkspaceID: workspaceID,
		Name:        jobGenerateReply,
		Payload:     payload,
	}
}

func TestGenerateReplyProviderSuccess(t *testing.T) {
	var mu sync.Mutex
	var gotMethod, gotPath, gotAuth string
	var gotBody chatCompletionRequest
	calls := 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		mu.Lock()
		calls++
		gotMethod = r.Method
		gotPath = r.URL.Path
		gotAuth = r.Header.Get("Authorization")
		_ = json.NewDecoder(r.Body).Decode(&gotBody)
		mu.Unlock()
		w.Header().Set("Content-Type", "application/json")
		_, _ = w.Write([]byte(`{"choices":[{"message":{"role":"assistant","content":"  Provider says hi  "}}]}`))
	}))
	defer server.Close()

	cfg := settingsConfig{
		Provider:     providerOpenAI,
		BaseURL:      server.URL + "/v1",
		Model:        "test-model",
		SystemPrompt: "Custom system prompt.",
	}
	h, repo, records, _, conv, userMsg := setupJobFixture(t, cfg, "sk-secret-key")
	job := replyJob(t, testWorkspace, conv, userMsg, "how many companies")

	if err := h.generateReply(context.Background(), job); err != nil {
		t.Fatalf("generateReply: %v", err)
	}
	mu.Lock()
	defer mu.Unlock()
	if calls != 1 {
		t.Fatalf("provider calls = %d, want 1", calls)
	}
	if gotMethod != http.MethodPost || gotPath != "/v1/chat/completions" {
		t.Fatalf("provider request method=%q path=%q", gotMethod, gotPath)
	}
	if gotAuth != "Bearer sk-secret-key" {
		t.Fatalf("authorization = %q", gotAuth)
	}
	if gotBody.Model != "test-model" || gotBody.Temperature != 0.2 {
		t.Fatalf("provider request body = %+v", gotBody)
	}
	if len(gotBody.Messages) != 2 ||
		gotBody.Messages[0].Role != "system" || gotBody.Messages[0].Content != "Custom system prompt." ||
		gotBody.Messages[1].Role != "user" || gotBody.Messages[1].Content != "how many companies" {
		t.Fatalf("provider messages = %+v", gotBody.Messages)
	}
	if records.gotKind != "" {
		t.Fatalf("deterministic records path called during provider reply: kind=%q", records.gotKind)
	}
	_, messages, err := repo.GetConversation(context.Background(), testWorkspace, "user1", conv.ID)
	if err != nil {
		t.Fatalf("GetConversation: %v", err)
	}
	if len(messages) != 2 {
		t.Fatalf("messages = %+v", messages)
	}
	reply := messages[1]
	if reply.Role != "assistant" || reply.Content != "Provider says hi" || reply.ReplyTo != userMsg.ID {
		t.Fatalf("unexpected assistant message: %+v", reply)
	}
}

func TestGenerateReplyProviderErrorReturnsErrorAndRetries(t *testing.T) {
	calls := 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		calls++
		w.WriteHeader(http.StatusUnauthorized)
		_, _ = w.Write([]byte("invalid key sk-secret-key " + strings.Repeat("x", 2000)))
	}))
	defer server.Close()

	cfg := settingsConfig{Provider: providerOpenAI, BaseURL: server.URL, Model: "test-model"}
	h, repo, _, _, conv, userMsg := setupJobFixture(t, cfg, "sk-secret-key")
	job := replyJob(t, testWorkspace, conv, userMsg, "hello")

	err := h.generateReply(context.Background(), job)
	if err == nil {
		t.Fatalf("generateReply succeeded on provider 401")
	}
	message := err.Error()
	if !strings.Contains(message, "HTTP 401") {
		t.Fatalf("error = %q, want HTTP 401", message)
	}
	if strings.Contains(message, "sk-secret-key") {
		t.Fatalf("error leaked API key: %q", message)
	}
	if len(message) > 700 {
		t.Fatalf("provider error snippet not bounded: len=%d", len(message))
	}
	_, messages, err := repo.GetConversation(context.Background(), testWorkspace, "user1", conv.ID)
	if err != nil {
		t.Fatalf("GetConversation: %v", err)
	}
	if len(messages) != 1 {
		t.Fatalf("messages after provider error = %+v, want only user message", messages)
	}

	// Retry runs the provider again; no reply was persisted on the failed attempt.
	if err := h.generateReply(context.Background(), job); err == nil {
		t.Fatalf("retry generateReply succeeded unexpectedly")
	}
	if calls != 2 {
		t.Fatalf("provider calls = %d, want 2", calls)
	}
}

func TestGenerateReplyProviderNoRedirects(t *testing.T) {
	targetCalls := 0
	target := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		targetCalls++
		_, _ = w.Write([]byte(`{"choices":[{"message":{"content":"redirected"}}]}`))
	}))
	defer target.Close()
	redirector := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		http.Redirect(w, r, target.URL, http.StatusFound)
	}))
	defer redirector.Close()

	cfg := settingsConfig{Provider: providerOpenAI, BaseURL: redirector.URL, Model: "test-model"}
	h, _, _, _, conv, userMsg := setupJobFixture(t, cfg, "sk-secret-key")
	job := replyJob(t, testWorkspace, conv, userMsg, "hello")
	if err := h.generateReply(context.Background(), job); err == nil {
		t.Fatalf("generateReply followed redirect unexpectedly")
	}
	if targetCalls != 0 {
		t.Fatalf("redirect target called %d times, want 0", targetCalls)
	}
}

func TestGenerateReplyProviderMalformedResponse(t *testing.T) {
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		_, _ = w.Write([]byte(`not json`))
	}))
	defer server.Close()
	cfg := settingsConfig{Provider: providerOpenAI, BaseURL: server.URL, Model: "test-model"}
	h, _, _, _, conv, userMsg := setupJobFixture(t, cfg, "sk-secret-key")
	if err := h.generateReply(context.Background(), replyJob(t, testWorkspace, conv, userMsg, "hello")); err == nil {
		t.Fatalf("generateReply succeeded on malformed provider response")
	}
}

func TestGenerateReplyDeterministicFallbacks(t *testing.T) {
	cases := []struct {
		name      string
		provider  string
		apiKey    string
		wantCalls int
	}{
		{name: "deterministic provider ignores key", provider: providerDeterministic, apiKey: "sk-ignored"},
		{name: "openai without api key", provider: providerOpenAI, apiKey: ""},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			calls := 0
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				calls++
				w.WriteHeader(http.StatusInternalServerError)
			}))
			defer server.Close()
			cfg := settingsConfig{Provider: tc.provider, BaseURL: server.URL, Model: "test-model"}
			h, repo, records, _, conv, userMsg := setupJobFixture(t, cfg, tc.apiKey)
			if err := h.generateReply(context.Background(), replyJob(t, testWorkspace, conv, userMsg, "how many companies")); err != nil {
				t.Fatalf("generateReply: %v", err)
			}
			if calls != tc.wantCalls {
				t.Fatalf("provider calls = %d, want %d", calls, tc.wantCalls)
			}
			if records.gotKind != extension.RecordCompany || records.gotWorkspace != testWorkspace {
				t.Fatalf("ListRecords got kind=%q workspace=%q", records.gotKind, records.gotWorkspace)
			}
			_, messages, err := repo.GetConversation(context.Background(), testWorkspace, "user1", conv.ID)
			if err != nil {
				t.Fatalf("GetConversation: %v", err)
			}
			if len(messages) != 2 || messages[1].Role != "assistant" ||
				messages[1].Content != "There are 2 companies in this workspace." ||
				messages[1].ReplyTo != userMsg.ID {
				t.Fatalf("unexpected messages: %+v", messages)
			}
		})
	}
}

func TestGenerateReplyIdempotent(t *testing.T) {
	cfg := settingsConfig{Provider: providerDeterministic, BaseURL: defaultBaseURL, Model: defaultModel}
	h, repo, records, _, conv, userMsg := setupJobFixture(t, cfg, "")
	job := replyJob(t, testWorkspace, conv, userMsg, "how many companies")

	if err := h.generateReply(context.Background(), job); err != nil {
		t.Fatalf("first generateReply: %v", err)
	}
	firstKind := records.gotKind
	records.gotKind = ""
	if err := h.generateReply(context.Background(), job); err != nil {
		t.Fatalf("second generateReply: %v", err)
	}
	if firstKind != extension.RecordCompany {
		t.Fatalf("first run did not use deterministic records path")
	}
	if records.gotKind != "" {
		t.Fatalf("second run regenerated a reply: kind=%q", records.gotKind)
	}
	_, messages, err := repo.GetConversation(context.Background(), testWorkspace, "user1", conv.ID)
	if err != nil {
		t.Fatalf("GetConversation: %v", err)
	}
	if len(messages) != 2 {
		t.Fatalf("messages = %+v, want exactly one assistant reply", messages)
	}
	assistantCount := 0
	for _, msg := range messages {
		if msg.Role == "assistant" {
			assistantCount++
			if msg.ReplyTo != userMsg.ID {
				t.Errorf("assistant reply_to = %q, want %q", msg.ReplyTo, userMsg.ID)
			}
		}
	}
	if assistantCount != 1 {
		t.Fatalf("assistant replies = %d, want 1", assistantCount)
	}
}

func TestGenerateReplyWorkspaceScoped(t *testing.T) {
	cfg := settingsConfig{Provider: providerDeterministic, BaseURL: defaultBaseURL, Model: defaultModel}
	h, repo, _, _, conv, userMsg := setupJobFixture(t, cfg, "")

	// Job from another workspace must not see or reply to the conversation.
	otherJob := replyJob(t, otherWorkspace, conv, userMsg, "how many companies")
	if err := h.generateReply(context.Background(), otherJob); err != nil {
		t.Fatalf("cross-workspace job error = %v", err)
	}
	_, messages, err := repo.GetConversation(context.Background(), testWorkspace, "user1", conv.ID)
	if err != nil {
		t.Fatalf("GetConversation: %v", err)
	}
	if len(messages) != 1 {
		t.Fatalf("cross-workspace job added a reply: %+v", messages)
	}

	// Payload workspace mismatch is rejected.
	payload, _ := json.Marshal(generateReplyPayload{
		WorkspaceID:    otherWorkspace,
		ConversationID: conv.ID,
		UserMessageID:  userMsg.ID,
		Content:        "how many companies",
	})
	job := extension.Job{WorkspaceID: testWorkspace, ExtensionID: extensionID, Name: jobGenerateReply, Payload: payload}
	if err := h.generateReply(context.Background(), job); err == nil {
		t.Fatalf("generateReply accepted mismatched payload workspace")
	}
}

func TestAddMessageEnqueueFailure(t *testing.T) {
	repo := newFakeRepo()
	ctx := context.Background()
	conv, err := repo.CreateConversation(ctx, testWorkspace, "user1", "Chat")
	if err != nil {
		t.Fatalf("CreateConversation: %v", err)
	}
	jobs := &fakeJobs{err: fmt.Errorf("queue down")}
	h := &handler{repo: repo, records: &fakeRecords{}, jobs: jobs}
	info := extension.RequestInfo{WorkspaceID: testWorkspace, UserID: "user1", CSRFToken: "token"}
	req := postFormRequest(info, "/ext/aiassist/conversations/"+conv.ID+"/messages", url.Values{"content": {"hello"}})
	req.SetPathValue("id", conv.ID)
	rec := httptest.NewRecorder()
	h.addMessage(rec, req)
	if rec.Code != http.StatusInternalServerError || !strings.Contains(rec.Body.String(), "could not queue reply") {
		t.Fatalf("enqueue failure status=%d body=%q", rec.Code, rec.Body.String())
	}
	if _, messages, _ := repo.GetConversation(ctx, testWorkspace, "user1", conv.ID); len(messages) != 1 || messages[0].Role != "user" {
		t.Fatalf("user message not persisted before enqueue failure: %+v", messages)
	}
}

func TestAddMessageEnqueuesWithoutCallingProvider(t *testing.T) {
	calls := 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		calls++
		_, _ = w.Write([]byte(`{"choices":[{"message":{"content":"sync should not happen"}}]}`))
	}))
	defer server.Close()

	repo := newFakeRepo()
	ctx := context.Background()
	conv, err := repo.CreateConversation(ctx, testWorkspace, "user1", "Chat")
	if err != nil {
		t.Fatalf("CreateConversation: %v", err)
	}
	settings := newFakeSettings()
	if err := writeSettings(ctx, settings, testWorkspace, settingsConfig{
		Provider: providerOpenAI, BaseURL: server.URL, Model: "test-model",
	}); err != nil {
		t.Fatalf("writeSettings: %v", err)
	}
	secrets := newFakeSecrets()
	if err := secrets.PutSecret(ctx, testWorkspace, extensionID, secretAPIKey, []byte("sk-secret")); err != nil {
		t.Fatalf("PutSecret: %v", err)
	}
	jobs := &fakeJobs{}
	h := &handler{repo: repo, records: &fakeRecords{}, jobs: jobs, settings: settings, secrets: secrets}
	info := extension.RequestInfo{WorkspaceID: testWorkspace, UserID: "user1", CSRFToken: "token"}
	req := postFormRequest(info, "/ext/aiassist/conversations/"+conv.ID+"/messages", url.Values{"content": {"hello"}})
	req.SetPathValue("id", conv.ID)
	rec := httptest.NewRecorder()
	h.addMessage(rec, req)

	if rec.Code != http.StatusSeeOther || !strings.Contains(rec.Header().Get("Location"), "Reply+queued.") {
		t.Fatalf("status=%d location=%q", rec.Code, rec.Header().Get("Location"))
	}
	if calls != 0 {
		t.Fatalf("provider called synchronously %d times", calls)
	}
	if len(jobs.requests) != 1 {
		t.Fatalf("enqueued jobs = %d, want 1", len(jobs.requests))
	}
	// Running the same job twice still persists exactly one reply.
	_, messages, _ := repo.GetConversation(ctx, testWorkspace, "user1", conv.ID)
	if len(messages) != 1 {
		t.Fatalf("messages = %+v, want one user message", messages)
	}
	job := replyJob(t, testWorkspace, conv, messages[0], "hello")
	if err := h.generateReply(ctx, job); err != nil {
		t.Fatalf("generateReply: %v", err)
	}
	if err := h.generateReply(ctx, job); err != nil {
		t.Fatalf("second generateReply: %v", err)
	}
	_, messages, _ = repo.GetConversation(ctx, testWorkspace, "user1", conv.ID)
	if len(messages) != 2 {
		t.Fatalf("messages after job = %+v, want user and one assistant", messages)
	}
	if time.Since(messages[1].CreatedAt) > time.Minute {
		t.Fatalf("unexpected reply timestamp: %v", messages[1].CreatedAt)
	}
}
