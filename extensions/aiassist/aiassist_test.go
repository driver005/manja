package aiassist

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

const (
	testWorkspace  = "11111111-1111-1111-1111-111111111111"
	otherWorkspace = "22222222-2222-2222-2222-222222222222"
)

// fakeRepo is an in-memory Repository used to exercise the handler logic.
type fakeRepo struct {
	mu        sync.Mutex
	convs     map[string]Conversation
	msgs      map[string][]Message
	nextID    int
	msgSeq    int
	lastErr   error
	createErr error
}

func newFakeRepo() *fakeRepo {
	return &fakeRepo{convs: make(map[string]Conversation), msgs: make(map[string][]Message)}
}

func (f *fakeRepo) addConversation(c Conversation) Conversation {
	if c.ID == "" {
		f.nextID++
		c.ID = fmt.Sprintf("conv-%d", f.nextID)
	}
	c.CreatedAt = time.Now().UTC()
	c.UpdatedAt = c.CreatedAt
	f.convs[c.ID] = c
	return c
}

func (f *fakeRepo) ListConversations(_ context.Context, workspaceID, userID string) ([]Conversation, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.lastErr != nil {
		return nil, f.lastErr
	}
	out := make([]Conversation, 0)
	for _, c := range f.convs {
		if c.WorkspaceID == workspaceID && (c.OwnerID == userID || c.OwnerID == "") {
			out = append(out, c)
		}
	}
	sort.Slice(out, func(i, j int) bool { return out[i].ID < out[j].ID })
	return out, nil
}

func (f *fakeRepo) GetConversation(_ context.Context, workspaceID, userID, id string) (Conversation, []Message, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.lastErr != nil {
		return Conversation{}, nil, f.lastErr
	}
	c, ok := f.convs[id]
	if !ok || c.WorkspaceID != workspaceID || (c.OwnerID != userID && c.OwnerID != "") {
		return Conversation{}, nil, ErrNotFound
	}
	msgs := make([]Message, len(f.msgs[id]))
	copy(msgs, f.msgs[id])
	return c, msgs, nil
}

func (f *fakeRepo) GetConversationByID(_ context.Context, workspaceID, id string) (Conversation, []Message, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.lastErr != nil {
		return Conversation{}, nil, f.lastErr
	}
	c, ok := f.convs[id]
	if !ok || c.WorkspaceID != workspaceID {
		return Conversation{}, nil, ErrNotFound
	}
	msgs := make([]Message, len(f.msgs[id]))
	copy(msgs, f.msgs[id])
	return c, msgs, nil
}

func (f *fakeRepo) GetRecentMessages(_ context.Context, workspaceID, conversationID string, limit int) ([]Message, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	msgs := make([]Message, len(f.msgs[conversationID]))
	copy(msgs, f.msgs[conversationID])
	if limit > 0 && len(msgs) > limit {
		msgs = msgs[len(msgs)-limit:]
	}
	return msgs, nil
}

func (f *fakeRepo) LoadConversationContext(_ context.Context, workspaceID, conversationID string, limit int) ([]Message, error) {
	return f.GetRecentMessages(context.Background(), workspaceID, conversationID, limit)
}

func (f *fakeRepo) ReplyExists(_ context.Context, workspaceID, userMessageID string) (bool, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.lastErr != nil {
		return false, f.lastErr
	}
	for _, msgs := range f.msgs {
		for _, msg := range msgs {
			if msg.WorkspaceID == workspaceID && msg.ReplyTo == userMessageID {
				return true, nil
			}
		}
	}
	return false, nil
}

func (f *fakeRepo) AddReplyMessage(_ context.Context, workspaceID, conversationID, replyTo, content string) (Message, bool, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.lastErr != nil {
		return Message{}, false, f.lastErr
	}
	c, ok := f.convs[conversationID]
	if !ok || c.WorkspaceID != workspaceID {
		return Message{}, false, nil
	}
	for _, msg := range f.msgs[conversationID] {
		if msg.WorkspaceID == workspaceID && msg.ReplyTo == replyTo {
			return Message{}, false, nil
		}
	}
	f.msgSeq++
	msg := Message{
		ID:             fmt.Sprintf("msg-%d", f.msgSeq),
		ConversationID: conversationID,
		WorkspaceID:    workspaceID,
		OwnerID:        c.OwnerID,
		Role:           "assistant",
		Content:        content,
		ReplyTo:        replyTo,
		CreatedAt:      time.Now().UTC(),
	}
	f.msgs[conversationID] = append(f.msgs[conversationID], msg)
	return msg, true, nil
}

func (f *fakeRepo) CreateConversation(_ context.Context, workspaceID, userID, title string) (Conversation, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.createErr != nil {
		return Conversation{}, f.createErr
	}
	if f.lastErr != nil {
		return Conversation{}, f.lastErr
	}
	title = strings.TrimSpace(title)
	if title == "" {
		return Conversation{}, errors.New("title is required")
	}
	c := f.addConversation(Conversation{WorkspaceID: workspaceID, OwnerID: userID, Title: title})
	return c, nil
}

func (f *fakeRepo) AddMessage(_ context.Context, workspaceID, userID, conversationID, role, content string) (Message, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.lastErr != nil {
		return Message{}, f.lastErr
	}
	if role != "user" && role != "assistant" {
		return Message{}, ErrInvalidRole
	}
	c, ok := f.convs[conversationID]
	if !ok || c.WorkspaceID != workspaceID || (c.OwnerID != userID && c.OwnerID != "") {
		return Message{}, ErrNotFound
	}
	f.msgSeq++
	msg := Message{
		ID:             fmt.Sprintf("msg-%d", f.msgSeq),
		ConversationID: conversationID,
		WorkspaceID:    workspaceID,
		OwnerID:        userID,
		Role:           role,
		Content:        content,
		CreatedAt:      time.Now().UTC(),
	}
	f.msgs[conversationID] = append(f.msgs[conversationID], msg)
	return msg, nil
}

func (f *fakeRepo) DeleteConversation(_ context.Context, workspaceID, userID, id string) (bool, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	c, ok := f.convs[id]
	if !ok || c.WorkspaceID != workspaceID || (c.OwnerID != userID && c.OwnerID != "") {
		return false, nil
	}
	delete(f.convs, id)
	delete(f.msgs, id)
	return true, nil
}

// fakeRecords is a fake extension.RecordService.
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

func (f *fakeRecords) GetRecord(_ context.Context, _ string, kind extension.RecordKind, id string) (extension.Record, error) {
	for _, r := range f.byKind[kind] {
		if r.ID == id {
			return r, nil
		}
	}
	return extension.Record{}, errors.New("not found")
}

func (f *fakeRecords) AddRecordNoteOnce(_ context.Context, _ string, _ string, _ extension.RecordKind, _ string, _ string, _ string) error {
	return nil
}

func (f *fakeRecords) CreateTask(_ context.Context, _ string, _ string, _ extension.TaskInput) (string, error) {
	return "task-1", nil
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

func postFormRequest(info extension.RequestInfo, target string, form url.Values) *http.Request {
	req := httptest.NewRequest(http.MethodPost, target, strings.NewReader(form.Encode()))
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	ctx := extension.WithRequestInfo(req.Context(), info)
	return req.WithContext(ctx)
}

func TestDescriptorAndRegistration(t *testing.T) {
	ext := New()
	desc := ext.Descriptor()
	if desc.ID != "aiassist" || desc.Name != "AI Assistant" || desc.Version != "1.0.0" || desc.DefaultEnabled {
		t.Fatalf("unexpected descriptor: %+v", desc)
	}
	if desc.Description == "" {
		t.Fatalf("descriptor missing description")
	}

	// Register receives the real *extension.Registrar created by
	// NewRegistry; contributions are captured through the registry accessors.
	registry, err := extension.NewRegistry([]extension.Extension{ext}, extension.Deps{
		Storage: stubStorage{},
		Records: &fakeRecords{},
		Jobs:    &fakeJobs{},
		Now:     time.Now,
	})
	if err != nil {
		t.Fatalf("NewRegistry: %v", err)
	}
	if registry.DefaultEnabled("aiassist") {
		t.Fatalf("aiassist must default to disabled")
	}
	migrations := registry.Migrations()
	if len(migrations) != 2 {
		t.Fatalf("migrations = %d, want 2", len(migrations))
	}
	m := migrations[0]
	if m.ExtensionID != "aiassist" || m.Name != "001_create_aiassist_tables" {
		t.Fatalf("unexpected migration: %+v", m)
	}
	for _, want := range []string{"CREATE TABLE aiassist_conversations", "CREATE TABLE aiassist_messages"} {
		if !strings.Contains(m.SQL, want) {
			t.Errorf("migration missing %q", want)
		}
	}
	m2 := migrations[1]
	if m2.ExtensionID != "aiassist" || m2.Name != "002_add_message_reply_to" {
		t.Fatalf("unexpected second migration: %+v", m2)
	}
	for _, want := range []string{"ADD COLUMN IF NOT EXISTS reply_to", "CREATE UNIQUE INDEX IF NOT EXISTS", "WHERE reply_to IS NOT NULL"} {
		if !strings.Contains(m2.SQL, want) {
			t.Errorf("second migration missing %q", want)
		}
	}
	if _, ok := registry.JobHandler("aiassist", jobGenerateReply); !ok {
		t.Fatalf("generate_reply job handler not registered")
	}
	nav := registry.NavItems()
	if len(nav) != 1 {
		t.Fatalf("nav items = %d, want 1", len(nav))
	}
	if nav[0].ID != "aiassist" || nav[0].Label != "AI Assistant" || nav[0].Href != "/ext/aiassist" || nav[0].Icon != "sparkles" {
		t.Fatalf("unexpected nav item: %+v", nav[0])
	}
	wantRoutes := map[string]bool{
		"GET /":                             false,
		"POST /conversations":               false,
		"POST /conversations/{id}/messages": false,
		"POST /settings":                    false,
		"POST /settings/key":                false,
		"POST /settings/key/delete":         false,
		"GET /agents":                       false,
		"POST /agents":                      false,
		"GET /agents/{id}":                  false,
		"POST /agents/{id}/run":             false,
		"GET /agents/{id}/runs":             false,
		"GET /agents/{id}/runs/{runID}":     false,
		"POST /enrich/company/{id}":         false,
		"POST /enrich/person/{id}":          false,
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

	if _, err := extension.NewRegistry([]extension.Extension{ext}, extension.Deps{}); err == nil {
		t.Fatalf("Register succeeded without storage")
	}
	if _, err := extension.NewRegistry([]extension.Extension{ext}, extension.Deps{Storage: stubStorage{}}); err == nil {
		t.Fatalf("Register succeeded without records")
	}
	if _, err := extension.NewRegistry([]extension.Extension{ext}, extension.Deps{Storage: stubStorage{}, Records: &fakeRecords{}}); err == nil {
		t.Fatalf("Register succeeded without jobs")
	}
}

func TestConversationCreateListIsolation(t *testing.T) {
	repo := newFakeRepo()
	ctx := context.Background()

	conv, err := repo.CreateConversation(ctx, testWorkspace, "user1", "Acme chat")
	if err != nil {
		t.Fatalf("CreateConversation: %v", err)
	}
	if conv.WorkspaceID != testWorkspace || conv.OwnerID != "user1" || conv.Title != "Acme chat" {
		t.Fatalf("unexpected created conversation: %+v", conv)
	}

	convs, err := repo.ListConversations(ctx, testWorkspace, "user1")
	if err != nil {
		t.Fatalf("ListConversations: %v", err)
	}
	if len(convs) != 1 || convs[0].ID != conv.ID {
		t.Fatalf("list = %+v", convs)
	}

	// Another workspace must not see the conversation.
	convs, err = repo.ListConversations(ctx, otherWorkspace, "user1")
	if err != nil {
		t.Fatalf("ListConversations: %v", err)
	}
	if len(convs) != 0 {
		t.Fatalf("conversation leaked across workspaces: %+v", convs)
	}

	// Another user must not see an owner-only conversation.
	convs, err = repo.ListConversations(ctx, testWorkspace, "user2")
	if err != nil {
		t.Fatalf("ListConversations: %v", err)
	}
	if len(convs) != 0 {
		t.Fatalf("conversation leaked to another user: %+v", convs)
	}

	// Shared (unowned) conversations are visible to every workspace user.
	shared := repo.addConversation(Conversation{WorkspaceID: testWorkspace, Title: "Shared chat"})
	convs, err = repo.ListConversations(ctx, testWorkspace, "user2")
	if err != nil {
		t.Fatalf("ListConversations: %v", err)
	}
	if len(convs) != 1 || convs[0].ID != shared.ID {
		t.Fatalf("shared conversation missing: %+v", convs)
	}
}

func TestRepositoryGetMessagesAndDelete(t *testing.T) {
	repo := newFakeRepo()
	ctx := context.Background()

	conv, err := repo.CreateConversation(ctx, testWorkspace, "user1", "Acme chat")
	if err != nil {
		t.Fatalf("CreateConversation: %v", err)
	}

	if _, _, err := repo.GetConversation(ctx, testWorkspace, "user1", "missing"); !errors.Is(err, ErrNotFound) {
		t.Fatalf("GetConversation(missing) err = %v, want ErrNotFound", err)
	}
	if _, _, err := repo.GetConversation(ctx, otherWorkspace, "user1", conv.ID); !errors.Is(err, ErrNotFound) {
		t.Fatalf("GetConversation(other workspace) err = %v, want ErrNotFound", err)
	}

	msg, err := repo.AddMessage(ctx, testWorkspace, "user1", conv.ID, "user", "hello")
	if err != nil {
		t.Fatalf("AddMessage(user): %v", err)
	}
	if msg.Role != "user" || msg.Content != "hello" || msg.ConversationID != conv.ID {
		t.Fatalf("unexpected message: %+v", msg)
	}
	if _, err := repo.AddMessage(ctx, testWorkspace, "user1", conv.ID, "system", "nope"); !errors.Is(err, ErrInvalidRole) {
		t.Fatalf("AddMessage(system) err = %v, want ErrInvalidRole", err)
	}

	c, messages, err := repo.GetConversation(ctx, testWorkspace, "user1", conv.ID)
	if err != nil {
		t.Fatalf("GetConversation: %v", err)
	}
	if c.ID != conv.ID || c.Title != conv.Title {
		t.Fatalf("unexpected conversation: %+v", c)
	}
	if len(messages) != 1 || messages[0].Role != "user" || messages[0].Content != "hello" {
		t.Fatalf("unexpected messages: %+v", messages)
	}

	if _, err := repo.AddMessage(ctx, testWorkspace, "user1", "missing", "user", "hello"); !errors.Is(err, ErrNotFound) {
		t.Fatalf("AddMessage(missing conversation) err = %v, want ErrNotFound", err)
	}

	deleted, err := repo.DeleteConversation(ctx, testWorkspace, "user1", conv.ID)
	if err != nil || !deleted {
		t.Fatalf("DeleteConversation = %v, %v", deleted, err)
	}
	if _, _, err := repo.GetConversation(ctx, testWorkspace, "user1", conv.ID); !errors.Is(err, ErrNotFound) {
		t.Fatalf("deleted conversation still visible: %v", err)
	}
	if deleted, _ := repo.DeleteConversation(ctx, testWorkspace, "user1", conv.ID); deleted {
		t.Fatalf("delete of missing conversation returned true")
	}
}

func TestAssistantReplyContent(t *testing.T) {
	records := &fakeRecords{byKind: map[extension.RecordKind][]extension.Record{
		extension.RecordCompany: {
			{ID: "c1", Kind: extension.RecordCompany, Title: "Acme"},
			{ID: "c2", Kind: extension.RecordCompany, Title: "Globex"},
		},
		extension.RecordPerson: {
			{ID: "p1", Kind: extension.RecordPerson, Title: "Jane"},
		},
		extension.RecordOpportunity: {},
	}}
	h := &handler{repo: newFakeRepo(), records: records}
	ctx := context.Background()

	cases := []struct {
		content string
		kind    extension.RecordKind
		want    string
	}{
		{content: "how many companies", kind: extension.RecordCompany, want: "There are 2 companies in this workspace."},
		{content: "show me people", kind: extension.RecordPerson, want: "There is 1 person in this workspace."},
		{content: "any opportunities", kind: extension.RecordOpportunity, want: "There are 0 opportunities in this workspace."},
		{content: "hello there", kind: "", want: "I can answer questions about companies, people, and opportunities in this workspace."},
	}
	for _, tc := range cases {
		records.gotWorkspace = ""
		records.gotKind = ""
		records.gotFilter = extension.RecordFilter{}
		reply, err := h.replyFor(ctx, testWorkspace, tc.content)
		if err != nil {
			t.Fatalf("replyFor(%q): %v", tc.content, err)
		}
		if reply != tc.want {
			t.Errorf("replyFor(%q) = %q, want %q", tc.content, reply, tc.want)
		}
		if tc.kind == "" {
			if records.gotKind != "" || records.gotWorkspace != "" || records.gotFilter != (extension.RecordFilter{}) {
				t.Errorf("replyFor(%q) unexpectedly called ListRecords: kind=%q workspace=%q filter=%+v", tc.content, records.gotKind, records.gotWorkspace, records.gotFilter)
			}
			continue
		}
		if records.gotWorkspace != testWorkspace || records.gotKind != tc.kind || records.gotFilter != (extension.RecordFilter{}) {
			t.Errorf("ListRecords for %q: workspace=%q kind=%q filter=%+v", tc.content, records.gotWorkspace, records.gotKind, records.gotFilter)
		}
	}
}

func TestIndexHandlerRendersPage(t *testing.T) {
	repo := newFakeRepo()
	ctx := context.Background()
	conv, err := repo.CreateConversation(ctx, testWorkspace, "user1", "Acme chat")
	if err != nil {
		t.Fatalf("CreateConversation: %v", err)
	}
	if _, err := repo.AddMessage(ctx, testWorkspace, "user1", conv.ID, "user", "hello"); err != nil {
		t.Fatalf("AddMessage: %v", err)
	}
	if _, err := repo.AddMessage(ctx, testWorkspace, "user1", conv.ID, "assistant", "There are 2 companies in this workspace."); err != nil {
		t.Fatalf("AddMessage: %v", err)
	}
	_, err = repo.CreateConversation(ctx, testWorkspace, "user1", "Acme <script>")
	if err != nil {
		t.Fatalf("CreateConversation: %v", err)
	}

	renderer := &testRenderer{}
	h := &handler{repo: repo, records: &fakeRecords{}}
	info := extension.RequestInfo{WorkspaceID: testWorkspace, UserID: "user1", CSRFToken: "csrf-123"}
	req := newRequest(http.MethodGet, "/ext/aiassist/", info, renderer)
	rec := httptest.NewRecorder()

	h.index(rec, req)

	if rec.Code != http.StatusOK || !renderer.called {
		t.Fatalf("index status=%d renderer=%v", rec.Code, renderer.called)
	}
	if renderer.page.Title != "AI Assistant" {
		t.Fatalf("page title = %q", renderer.page.Title)
	}
	body := string(renderer.page.Body)
	for _, want := range []string{
		`action="/ext/aiassist/conversations"`,
		`name="title"`,
		`name="content"`,
		"Acme chat",
		"hello",
		"There are 2 companies in this workspace.",
		`value="csrf-123"`,
		`action="/ext/aiassist/conversations/conv-2/messages"`,
		"Acme &lt;script&gt;",
	} {
		if !strings.Contains(body, want) {
			t.Errorf("index body missing %q", want)
		}
	}
	if strings.Contains(body, "<script>") {
		t.Errorf("index body rendered unescaped script tag")
	}
	if strings.Contains(body, "Acme <script>") {
		t.Errorf("index body rendered unescaped conversation title")
	}
}

func TestCreateConversationHandler(t *testing.T) {
	repo := newFakeRepo()
	h := &handler{repo: repo, records: &fakeRecords{}}
	info := extension.RequestInfo{WorkspaceID: testWorkspace, UserID: "user1", CSRFToken: "token"}

	// Missing title.
	rec := httptest.NewRecorder()
	h.createConversation(rec, postFormRequest(info, "/ext/aiassist/conversations", url.Values{"title": {""}}))
	if rec.Code != http.StatusSeeOther {
		t.Fatalf("missing title status = %d", rec.Code)
	}
	if !strings.Contains(rec.Header().Get("Location"), "Title+is+required.") {
		t.Fatalf("missing title location = %q", rec.Header().Get("Location"))
	}

	// Valid title creates a conversation and redirects with a flash.
	rec = httptest.NewRecorder()
	h.createConversation(rec, postFormRequest(info, "/ext/aiassist/conversations", url.Values{"title": {"  Acme chat  "}}))
	if rec.Code != http.StatusSeeOther {
		t.Fatalf("valid create status = %d", rec.Code)
	}
	if !strings.HasPrefix(rec.Header().Get("Location"), "/ext/aiassist?flash=") ||
		!strings.Contains(rec.Header().Get("Location"), "Conversation+created.") {
		t.Fatalf("valid create location = %q", rec.Header().Get("Location"))
	}
	convs, err := repo.ListConversations(context.Background(), testWorkspace, "user1")
	if err != nil {
		t.Fatalf("ListConversations: %v", err)
	}
	if len(convs) != 1 || convs[0].Title != "Acme chat" {
		t.Fatalf("created conversations = %+v", convs)
	}

	// Repository failure yields a 500.
	repo.createErr = errors.New("boom")
	rec = httptest.NewRecorder()
	h.createConversation(rec, postFormRequest(info, "/ext/aiassist/conversations", url.Values{"title": {"Acme chat"}}))
	if rec.Code != http.StatusInternalServerError {
		t.Fatalf("repo failure status = %d, want 500", rec.Code)
	}
}

func TestAddMessageHandler(t *testing.T) {
	repo := newFakeRepo()
	ctx := context.Background()
	records := &fakeRecords{byKind: map[extension.RecordKind][]extension.Record{
		extension.RecordCompany: {
			{ID: "c1", Kind: extension.RecordCompany, Title: "Acme"},
			{ID: "c2", Kind: extension.RecordCompany, Title: "Globex"},
		},
	}}
	jobs := &fakeJobs{}
	h := &handler{repo: repo, records: records, jobs: jobs}
	conv, err := repo.CreateConversation(ctx, testWorkspace, "user1", "Acme chat")
	if err != nil {
		t.Fatalf("CreateConversation: %v", err)
	}
	info := extension.RequestInfo{WorkspaceID: testWorkspace, UserID: "user1", CSRFToken: "token"}

	req := postFormRequest(info, "/ext/aiassist/conversations/"+conv.ID+"/messages", url.Values{"content": {"how many companies"}})
	req.SetPathValue("id", conv.ID)
	rec := httptest.NewRecorder()
	h.addMessage(rec, req)

	if rec.Code != http.StatusSeeOther {
		t.Fatalf("add message status = %d", rec.Code)
	}
	if !strings.Contains(rec.Header().Get("Location"), "Reply+queued.") {
		t.Fatalf("add message location = %q", rec.Header().Get("Location"))
	}
	if strings.Contains(rec.Header().Get("Location"), "reply+sent") || strings.Contains(rec.Header().Get("Location"), "Reply+sent") {
		t.Fatalf("add message location indicates synchronous reply: %q", rec.Header().Get("Location"))
	}
	if records.gotKind != "" || records.gotWorkspace != "" {
		t.Fatalf("addMessage called records synchronously: kind=%q workspace=%q", records.gotKind, records.gotWorkspace)
	}
	if len(jobs.requests) != 1 {
		t.Fatalf("enqueued jobs = %d, want 1", len(jobs.requests))
	}
	jobReq := jobs.requests[0]
	if jobReq.ExtensionID != "aiassist" || jobReq.Name != jobGenerateReply || jobReq.WorkspaceID != testWorkspace {
		t.Fatalf("unexpected job request: %+v", jobReq)
	}
	c, messages, err := repo.GetConversation(ctx, testWorkspace, "user1", conv.ID)
	if err != nil {
		t.Fatalf("GetConversation: %v", err)
	}
	if c.ID != conv.ID {
		t.Fatalf("conversation id = %q", c.ID)
	}
	if len(messages) != 1 {
		t.Fatalf("messages = %+v, want only the user message", messages)
	}
	if messages[0].Role != "user" || messages[0].Content != "how many companies" {
		t.Fatalf("unexpected user message: %+v", messages[0])
	}
	if jobReq.IdempotencyKey != "aiassist:"+messages[0].ID {
		t.Fatalf("idempotency key = %q, want aiassist:%s", jobReq.IdempotencyKey, messages[0].ID)
	}
	payload, ok := jobReq.Payload.(generateReplyPayload)
	if !ok {
		t.Fatalf("payload type = %T", jobReq.Payload)
	}
	if payload.WorkspaceID != testWorkspace || payload.ConversationID != conv.ID || payload.UserMessageID != messages[0].ID || payload.Content != "how many companies" {
		t.Fatalf("unexpected job payload: %+v", payload)
	}

	// Missing content is rejected with a flash.
	req2 := postFormRequest(info, "/ext/aiassist/conversations/"+conv.ID+"/messages", url.Values{"content": {""}})
	req2.SetPathValue("id", conv.ID)
	rec = httptest.NewRecorder()
	h.addMessage(rec, req2)
	if rec.Code != http.StatusSeeOther || !strings.Contains(rec.Header().Get("Location"), "Message+content+is+required.") {
		t.Fatalf("missing content status=%d location=%q", rec.Code, rec.Header().Get("Location"))
	}

	// Unknown conversation id yields 404.
	req3 := postFormRequest(info, "/ext/aiassist/conversations/missing/messages", url.Values{"content": {"hi"}})
	req3.SetPathValue("id", "missing")
	rec = httptest.NewRecorder()
	h.addMessage(rec, req3)
	if rec.Code != http.StatusNotFound {
		t.Fatalf("unknown conversation status = %d, want 404", rec.Code)
	}
}

func TestHandlersWithoutRequestInfo(t *testing.T) {
	repo := newFakeRepo()
	h := &handler{repo: repo, records: &fakeRecords{}}

	req := httptest.NewRequest(http.MethodGet, "/ext/aiassist/", nil)
	rec := httptest.NewRecorder()
	h.index(rec, req)
	if rec.Code != http.StatusInternalServerError || !strings.Contains(rec.Body.String(), "missing request context") {
		t.Fatalf("index without request info: status=%d body=%q", rec.Code, rec.Body.String())
	}

	req = httptest.NewRequest(http.MethodPost, "/ext/aiassist/conversations", strings.NewReader("title=x"))
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	rec = httptest.NewRecorder()
	h.createConversation(rec, req)
	if rec.Code != http.StatusInternalServerError || !strings.Contains(rec.Body.String(), "missing request context") {
		t.Fatalf("create without request info: status=%d body=%q", rec.Code, rec.Body.String())
	}

	req = httptest.NewRequest(http.MethodPost, "/ext/aiassist/conversations/abc/messages", nil)
	req.SetPathValue("id", "abc")
	rec = httptest.NewRecorder()
	h.addMessage(rec, req)
	if rec.Code != http.StatusInternalServerError || !strings.Contains(rec.Body.String(), "missing request context") {
		t.Fatalf("addMessage without request info: status=%d body=%q", rec.Code, rec.Body.String())
	}
}
