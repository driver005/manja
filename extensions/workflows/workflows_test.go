package workflows

import (
	"context"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"net/url"
	"strings"
	"testing"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

type fakeRepo struct {
	rules              []Rule
	executions         []Execution
	nextID             int
	listErr            error
	lastListWorkspace  string
	createdWorkspace   string
	createdInput       RuleInput
	toggleWorkspace    string
	toggleID           string
	deleteWorkspace    string
	deleteID           string
	createRuleCalls    int
	toggleRuleCalls    int
	deleteRuleCalls    int
	recordExecutionErr error
}

func (f *fakeRepo) GetRule(_ context.Context, workspaceID, id string) (Rule, error) {
	for _, rule := range f.rules {
		if rule.WorkspaceID == workspaceID && rule.ID == id {
			return rule, nil
		}
	}
	return Rule{}, ErrRuleNotFound
}

func (f *fakeRepo) UpdateRule(_ context.Context, workspaceID, id string, input RuleInput) (bool, error) {
	if err := ValidateRuleInput(input); err != nil {
		return false, err
	}
	for index := range f.rules {
		if f.rules[index].WorkspaceID == workspaceID && f.rules[index].ID == id {
			f.rules[index].Name = strings.TrimSpace(input.Name)
			f.rules[index].EventName = input.EventName
			f.rules[index].Condition = input.Condition
			f.rules[index].ActionType = input.ActionType
			f.rules[index].ActionConfig = input.ActionConfig
			f.rules[index].Enabled = input.Enabled
			return true, nil
		}
	}
	return false, nil
}

func (f *fakeRepo) ListRules(_ context.Context, workspaceID string) ([]Rule, error) {
	f.lastListWorkspace = workspaceID
	if f.listErr != nil {
		return nil, f.listErr
	}
	result := make([]Rule, 0)
	for _, rule := range f.rules {
		if rule.WorkspaceID == workspaceID {
			result = append(result, rule)
		}
	}
	return result, nil
}

func (f *fakeRepo) ListEnabledRulesForEvent(_ context.Context, workspaceID, eventName string) ([]Rule, error) {
	if f.listErr != nil {
		return nil, f.listErr
	}
	result := make([]Rule, 0)
	for _, rule := range f.rules {
		if rule.WorkspaceID == workspaceID && rule.Enabled && rule.EventName == eventName {
			result = append(result, rule)
		}
	}
	return result, nil
}

func (f *fakeRepo) CreateRule(_ context.Context, workspaceID string, input RuleInput) (Rule, error) {
	f.createRuleCalls++
	if err := ValidateRuleInput(input); err != nil {
		return Rule{}, err
	}
	f.nextID++
	now := time.Date(2026, 1, 1, 0, 0, 0, 0, time.UTC)
	rule := Rule{
		ID:           fmt.Sprintf("rule-%d", f.nextID),
		WorkspaceID:  workspaceID,
		Name:         strings.TrimSpace(input.Name),
		EventName:    input.EventName,
		Condition:    input.Condition,
		ActionType:   input.ActionType,
		ActionConfig: input.ActionConfig,
		Enabled:      input.Enabled,
		CreatedAt:    now,
		UpdatedAt:    now,
	}
	f.createdWorkspace = workspaceID
	f.createdInput = input
	f.rules = append(f.rules, rule)
	return rule, nil
}

func (f *fakeRepo) ToggleRule(_ context.Context, workspaceID, id string) (bool, bool, error) {
	f.toggleRuleCalls++
	f.toggleWorkspace = workspaceID
	f.toggleID = id
	for index := range f.rules {
		if f.rules[index].WorkspaceID == workspaceID && f.rules[index].ID == id {
			f.rules[index].Enabled = !f.rules[index].Enabled
			return f.rules[index].Enabled, true, nil
		}
	}
	return false, false, nil
}

func (f *fakeRepo) DeleteRule(_ context.Context, workspaceID, id string) (bool, error) {
	f.deleteRuleCalls++
	f.deleteWorkspace = workspaceID
	f.deleteID = id
	for index := range f.rules {
		if f.rules[index].WorkspaceID == workspaceID && f.rules[index].ID == id {
			f.rules = append(f.rules[:index], f.rules[index+1:]...)
			return true, nil
		}
	}
	return false, nil
}

func (f *fakeRepo) HasSuccessfulExecution(_ context.Context, workspaceID, ruleID string, eventID int64) (bool, error) {
	for _, execution := range f.executions {
		if execution.WorkspaceID == workspaceID && execution.RuleID == ruleID && execution.EventID == eventID && execution.Status == StatusSuccess {
			return true, nil
		}
	}
	return false, nil
}

func (f *fakeRepo) RecordExecution(_ context.Context, execution Execution) error {
	if f.recordExecutionErr != nil {
		return f.recordExecutionErr
	}
	for index := range f.executions {
		existing := &f.executions[index]
		if existing.WorkspaceID == execution.WorkspaceID && existing.RuleID == execution.RuleID && existing.EventID == execution.EventID {
			existing.Status = execution.Status
			existing.ErrorMessage = execution.ErrorMessage
			existing.EventName = execution.EventName
			return nil
		}
	}
	f.executions = append(f.executions, execution)
	return nil
}

func (f *fakeRepo) ListRecentExecutionsForRule(_ context.Context, workspaceID, ruleID string, limit int) ([]Execution, error) {
	result := make([]Execution, 0)
	for _, execution := range f.executions {
		if execution.WorkspaceID == workspaceID && execution.RuleID == ruleID {
			result = append(result, execution)
		}
	}
	if limit > 0 && len(result) > limit {
		result = result[:limit]
	}
	return result, nil
}

func (f *fakeRepo) GetExecution(_ context.Context, workspaceID string, id int64) (Execution, error) {
	for _, ex := range f.executions {
		if ex.WorkspaceID == workspaceID && ex.ID == id {
			return ex, nil
		}
	}
	return Execution{}, ErrRuleNotFound
}


func (f *fakeRepo) ListRecentExecutions(_ context.Context, workspaceID string, limit int) ([]Execution, error) {
	result := make([]Execution, 0)
	for _, execution := range f.executions {
		if execution.WorkspaceID == workspaceID {
			result = append(result, execution)
		}
	}
	if limit > 0 && len(result) > limit {
		result = result[:limit]
	}
	return result, nil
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

type fakeRecords struct {
	notes       []noteCall
	tasks       []taskCall
	listRecords []extension.Record
	failBody    string
	panicBody   string
	failTitle   string
	panicTitle  string
}

func (f *fakeRecords) ListRecords(_ context.Context, _ string, kind extension.RecordKind, _ extension.RecordFilter) ([]extension.Record, error) {
	if len(f.listRecords) == 0 {
		return nil, nil
	}
	out := make([]extension.Record, 0, len(f.listRecords))
	for _, record := range f.listRecords {
		if record.Kind == "" || record.Kind == kind {
			out = append(out, record)
		}
	}
	return out, nil
}

func (f *fakeRecords) ListRecordsPaginated(_ context.Context, workspaceID string, kind extension.RecordKind, filter extension.RecordFilter) ([]extension.Record, int, error) {
	return nil, 0, nil
}

func (f *fakeRecords) GetRecord(context.Context, string, extension.RecordKind, string) (extension.Record, error) {
	return extension.Record{}, errors.New("not implemented")
}

func (f *fakeRecords) AddRecordNoteOnce(_ context.Context, workspaceID, actorID string, kind extension.RecordKind, id, body, idempotencyKey string) error {
	f.notes = append(f.notes, noteCall{workspaceID, actorID, kind, id, body, idempotencyKey})
	if f.panicBody != "" && body == f.panicBody {
		panic("note explosion")
	}
	if f.failBody != "" && body == f.failBody {
		return errors.New("note failed")
	}
	return nil
}

func (f *fakeRecords) CreateTask(_ context.Context, workspaceID, actorID string, input extension.TaskInput) (string, error) {
	f.tasks = append(f.tasks, taskCall{workspaceID, actorID, input})
	if f.panicTitle != "" && input.Title == f.panicTitle {
		panic("task explosion")
	}
	if f.failTitle != "" && input.Title == f.failTitle {
		return "", errors.New("task failed")
	}
	return "task-1", nil
}

type fakePageRenderer struct {
	page   extension.Page
	called bool
}

func (f *fakePageRenderer) RenderExtensionPage(w http.ResponseWriter, _ *http.Request, page extension.Page) error {
	f.called = true
	f.page = page
	w.WriteHeader(http.StatusOK)
	_, err := w.Write([]byte("rendered"))
	return err
}

func testRequest(method, target, workspaceID, csrf string, form url.Values) *http.Request {
	var body io.Reader
	if form != nil {
		body = strings.NewReader(form.Encode())
	}
	req := httptest.NewRequest(method, target, body)
	if form != nil {
		req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	}
	ctx := extension.WithRequestInfo(req.Context(), extension.RequestInfo{
		WorkspaceID: workspaceID, WorkspaceName: "Test", UserID: "user-1", UserName: "Test User",
		CSRFToken: csrf, Path: target,
	})
	return req.WithContext(ctx)
}

func TestIndexRendersEscapedRulesAndForms(t *testing.T) {
	repo := &fakeRepo{rules: []Rule{
		{
			ID: "rule-1", WorkspaceID: "ws-1", Name: `<script>alert(1)</script>`,
			EventName: EventStageChanged, Condition: Condition{OnlyWonStage: true},
			ActionType: ActionAddNote, ActionConfig: ActionConfig{Body: `<b>note</b>`},
			Enabled: true, CreatedAt: time.Date(2026, 2, 3, 4, 5, 0, 0, time.UTC),
		},
		{
			ID: "rule-2", WorkspaceID: "ws-2", Name: "Other workspace",
			EventName: "company.created", ActionType: ActionAddNote,
			ActionConfig: ActionConfig{Body: "Other"}, Enabled: true,
		},
	}}
	h := newHTTPHandlers(repo, nil, nil)
	renderer := &fakePageRenderer{}
	req := testRequest(http.MethodGet, "/ext/workflows", "ws-1", "csrf-token", nil)
	req = req.WithContext(extension.WithPageRenderer(req.Context(), renderer))
	rec := httptest.NewRecorder()

	h.index(rec, req)

	if rec.Code != http.StatusOK {
		t.Fatalf("index status = %d, body=%q", rec.Code, rec.Body.String())
	}
	if !renderer.called {
		t.Fatal("RenderPage was not called")
	}
	if renderer.page.Title != "Workflows" || renderer.page.Active != "workflows" {
		t.Fatalf("page = %+v", renderer.page)
	}
	if repo.lastListWorkspace != "ws-1" {
		t.Fatalf("ListRules workspace = %q, want ws-1", repo.lastListWorkspace)
	}
	body := string(renderer.page.Body)
	for _, want := range []string{
		`&lt;script&gt;alert(1)&lt;/script&gt;`,
		`&lt;b&gt;note&lt;/b&gt;`,
		`action="/ext/workflows/create"`,
		`action="/ext/workflows/toggle"`,
		`action="/ext/workflows/delete"`,
		`name="csrf_token" value="csrf-token"`,
		`name="only_won_stage"`,
		`name="event_name"`,
		`name="action_type"`,
		`name="body"`,
		`name="title"`,
		`name="description"`,
		`name="due_days"`,
		`value="rule-1"`,
	} {
		if !strings.Contains(body, want) {
			t.Fatalf("page body missing %q", want)
		}
	}
	if strings.Contains(body, "<script>alert(1)</script>") {
		t.Fatal("user content was not escaped")
	}
	if strings.Contains(body, "Other workspace") {
		t.Fatal("other workspace rule leaked into page")
	}
	for _, option := range eventOptions {
		if !strings.Contains(body, `value="`+option.Value+`"`) {
			t.Fatalf("trigger option %s missing", option.Value)
		}
	}
}

func TestCreateRequiresCSRFAndValidates(t *testing.T) {
	repo := &fakeRepo{}
	h := newHTTPHandlers(repo, nil, nil)
	form := url.Values{
		"csrf_token":     {"csrf-ok"},
		"name":           {"Won note"},
		"event_name":     {EventStageChanged},
		"action_type":    {ActionAddNote},
		"body":           {"Follow up"},
		"only_won_stage": {"1"},
	}

	bad := testRequest(http.MethodPost, "/ext/workflows/create", "ws-1", "csrf-ok", url.Values{
		"csrf_token": {"wrong"}, "name": {"Nope"}, "event_name": {"opportunity.created"},
		"action_type": {ActionAddNote}, "body": {"x"},
	})
	rec := httptest.NewRecorder()
	h.create(rec, bad)
	if rec.Code != http.StatusBadRequest {
		t.Fatalf("bad CSRF status = %d, want 400", rec.Code)
	}
	if repo.createRuleCalls != 0 {
		t.Fatal("bad CSRF mutated repository")
	}

	missing := testRequest(http.MethodPost, "/ext/workflows/create", "ws-1", "csrf-ok", url.Values{
		"name": {"Nope"}, "event_name": {"opportunity.created"},
		"action_type": {ActionAddNote}, "body": {"x"},
	})
	rec = httptest.NewRecorder()
	h.create(rec, missing)
	if rec.Code != http.StatusBadRequest || repo.createRuleCalls != 0 {
		t.Fatalf("missing CSRF status = %d, calls=%d", rec.Code, repo.createRuleCalls)
	}

	invalid := testRequest(http.MethodPost, "/ext/workflows/create", "ws-1", "csrf-ok", url.Values{
		"csrf_token": {"csrf-ok"}, "name": {"Broken"}, "event_name": {"opportunity.created"},
		"action_type": {ActionAddNote},
	})
	rec = httptest.NewRecorder()
	h.create(rec, invalid)
	if rec.Code != http.StatusSeeOther {
		t.Fatalf("invalid form status = %d, want 303", rec.Code)
	}
	loc, err := url.Parse(rec.Header().Get("Location"))
	if err != nil || loc.Path != "/ext/workflows" || !strings.Contains(loc.Query().Get("flash"), "Could not create workflow") {
		t.Fatalf("invalid form redirect = %q (%v)", rec.Header().Get("Location"), err)
	}
	if repo.createRuleCalls != 0 {
		t.Fatal("invalid form mutated repository")
	}

	valid := testRequest(http.MethodPost, "/ext/workflows/create", "ws-1", "csrf-ok", form)
	rec = httptest.NewRecorder()
	h.create(rec, valid)
	if rec.Code != http.StatusSeeOther {
		t.Fatalf("create status = %d, want 303", rec.Code)
	}
	loc, err = url.Parse(rec.Header().Get("Location"))
	if err != nil || loc.Path != "/ext/workflows" || loc.Query().Get("flash") != "Workflow created." {
		t.Fatalf("create redirect = %q (%v)", rec.Header().Get("Location"), err)
	}
	if repo.createRuleCalls != 1 || repo.createdWorkspace != "ws-1" {
		t.Fatalf("create calls=%d workspace=%q", repo.createRuleCalls, repo.createdWorkspace)
	}
	if repo.createdInput.Name != "Won note" || !repo.createdInput.Condition.OnlyWonStage || repo.createdInput.ActionConfig.Body != "Follow up" {
		t.Fatalf("created input = %+v", repo.createdInput)
	}
}

func TestToggleAndDeleteAreWorkspaceScopedAndRequireCSRF(t *testing.T) {
	repo := &fakeRepo{rules: []Rule{
		{ID: "r1", WorkspaceID: "ws-1", Name: "One", EventName: "company.created", ActionType: ActionAddNote, ActionConfig: ActionConfig{Body: "x"}, Enabled: true},
		{ID: "r2", WorkspaceID: "ws-2", Name: "Two", EventName: "company.created", ActionType: ActionAddNote, ActionConfig: ActionConfig{Body: "x"}, Enabled: true},
	}}
	h := newHTTPHandlers(repo, nil, nil)

	bad := testRequest(http.MethodPost, "/ext/workflows/toggle", "ws-1", "csrf", url.Values{"id": {"r1"}})
	rec := httptest.NewRecorder()
	h.toggle(rec, bad)
	if rec.Code != http.StatusBadRequest || repo.toggleRuleCalls != 0 {
		t.Fatalf("toggle without CSRF status=%d calls=%d", rec.Code, repo.toggleRuleCalls)
	}

	cross := testRequest(http.MethodPost, "/ext/workflows/toggle", "ws-1", "csrf", url.Values{"csrf_token": {"csrf"}, "id": {"r2"}})
	rec = httptest.NewRecorder()
	h.toggle(rec, cross)
	loc, _ := url.Parse(rec.Header().Get("Location"))
	if rec.Code != http.StatusSeeOther || loc.Query().Get("flash") != "Workflow not found." {
		t.Fatalf("cross-workspace toggle status=%d location=%q", rec.Code, rec.Header().Get("Location"))
	}
	if !repo.rules[1].Enabled {
		t.Fatal("cross-workspace toggle changed rule")
	}
	if repo.toggleWorkspace != "ws-1" {
		t.Fatalf("toggle workspace = %q", repo.toggleWorkspace)
	}

	ok := testRequest(http.MethodPost, "/ext/workflows/toggle", "ws-1", "csrf", url.Values{"csrf_token": {"csrf"}, "id": {"r1"}})
	rec = httptest.NewRecorder()
	h.toggle(rec, ok)
	loc, _ = url.Parse(rec.Header().Get("Location"))
	if rec.Code != http.StatusSeeOther || loc.Query().Get("flash") != "Workflow disabled." {
		t.Fatalf("toggle status=%d location=%q", rec.Code, rec.Header().Get("Location"))
	}
	if repo.rules[0].Enabled {
		t.Fatal("toggle did not disable rule")
	}

	badDelete := testRequest(http.MethodPost, "/ext/workflows/delete", "ws-1", "csrf", url.Values{"csrf_token": {"wrong"}, "id": {"r1"}})
	rec = httptest.NewRecorder()
	h.delete(rec, badDelete)
	if rec.Code != http.StatusBadRequest || repo.deleteRuleCalls != 0 {
		t.Fatalf("delete bad csrf status=%d calls=%d", rec.Code, repo.deleteRuleCalls)
	}

	crossDelete := testRequest(http.MethodPost, "/ext/workflows/delete", "ws-1", "csrf", url.Values{"csrf_token": {"csrf"}, "id": {"r2"}})
	rec = httptest.NewRecorder()
	h.delete(rec, crossDelete)
	loc, _ = url.Parse(rec.Header().Get("Location"))
	if loc.Query().Get("flash") != "Workflow not found." || len(repo.rules) != 2 {
		t.Fatalf("cross delete flash=%q rules=%d", loc.Query().Get("flash"), len(repo.rules))
	}

	okDelete := testRequest(http.MethodPost, "/ext/workflows/delete", "ws-1", "csrf", url.Values{"csrf_token": {"csrf"}, "id": {"r1"}})
	rec = httptest.NewRecorder()
	h.delete(rec, okDelete)
	loc, _ = url.Parse(rec.Header().Get("Location"))
	if rec.Code != http.StatusSeeOther || loc.Query().Get("flash") != "Workflow deleted." {
		t.Fatalf("delete status=%d location=%q", rec.Code, rec.Header().Get("Location"))
	}
	if len(repo.rules) != 1 || repo.rules[0].ID != "r2" {
		t.Fatalf("remaining rules = %+v", repo.rules)
	}
	if repo.deleteWorkspace != "ws-1" {
		t.Fatalf("delete workspace = %q", repo.deleteWorkspace)
	}
}

func TestEventHandlerAddNoteWithWonConditionAndIdempotencyKey(t *testing.T) {
	repo := &fakeRepo{rules: []Rule{{
		ID: "rule-1", WorkspaceID: "ws-1", Name: "Won note",
		EventName: EventStageChanged, Condition: Condition{OnlyWonStage: true},
		ActionType: ActionAddNote, ActionConfig: ActionConfig{Body: "Kickoff note"}, Enabled: true,
	}}}
	records := &fakeRecords{}
	handler := newEventHandler(repo, records, nil, nil)

	lost := extension.Event{
		ID: 1, Name: EventStageChanged, WorkspaceID: "ws-1", ActorID: "user-1",
		EntityType: "opportunity", EntityID: "opp-1", Payload: map[string]any{"is_won": false},
	}
	if err := handler(context.Background(), lost); err != nil {
		t.Fatalf("lost event returned error: %v", err)
	}
	if len(records.notes) != 0 || len(repo.executions) != 0 {
		t.Fatalf("lost event ran rule: notes=%d executions=%d", len(records.notes), len(repo.executions))
	}

	won := lost
	won.ID = 42
	won.Payload = map[string]any{"is_won": true}
	if err := handler(context.Background(), won); err != nil {
		t.Fatalf("won event returned error: %v", err)
	}
	if len(records.notes) != 1 {
		t.Fatalf("notes = %d, want 1", len(records.notes))
	}
	note := records.notes[0]
	if note.workspaceID != "ws-1" || note.actorID != "user-1" || note.kind != extension.RecordOpportunity || note.id != "opp-1" {
		t.Fatalf("note call = %+v", note)
	}
	if note.body != "Kickoff note" || note.key != "workflow:rule-1:42" {
		t.Fatalf("note body/key = %q / %q", note.body, note.key)
	}
	if len(repo.executions) != 1 || repo.executions[0].Status != StatusSuccess {
		t.Fatalf("executions = %+v", repo.executions)
	}

	// At-least-once delivery: a recorded success prevents running the task again.
	won.ID = 43
	if err := handler(context.Background(), won); err != nil {
		t.Fatalf("second won event returned error: %v", err)
	}
	if len(records.notes) != 2 {
		t.Fatalf("notes after new event = %d, want 2", len(records.notes))
	}
	if err := handler(context.Background(), won); err != nil {
		t.Fatalf("duplicate event returned error: %v", err)
	}
	if len(records.notes) != 2 {
		t.Fatalf("duplicate event re-ran note: %d calls", len(records.notes))
	}
}

func TestEventHandlerCreatesTaskWithDueDate(t *testing.T) {
	repo := &fakeRepo{rules: []Rule{{
		ID: "rule-task", WorkspaceID: "ws-1", Name: "Task rule",
		EventName: "company.created", ActionType: ActionCreateTask,
		ActionConfig: ActionConfig{Title: "Call customer", Description: "Intro call", DueDays: 5}, Enabled: true,
	}}}
	records := &fakeRecords{}
	fixedNow := time.Date(2026, 3, 10, 9, 30, 0, 0, time.UTC)
	handler := newEventHandler(repo, records, func() time.Time { return fixedNow }, nil)

	event := extension.Event{
		ID: 7, Name: "company.created", WorkspaceID: "ws-1", ActorID: "user-1",
		EntityType: "company", EntityID: "company-1", Payload: map[string]any{"name": "Acme"},
	}
	if err := handler(context.Background(), event); err != nil {
		t.Fatalf("handler error: %v", err)
	}
	if len(records.tasks) != 1 {
		t.Fatalf("tasks = %d, want 1", len(records.tasks))
	}
	call := records.tasks[0]
	if call.workspaceID != "ws-1" || call.actorID != "user-1" {
		t.Fatalf("task scope = %+v", call)
	}
	if call.input.Title != "Call customer" || call.input.Description != "Intro call" || call.input.RelatedType != "company" || call.input.RelatedID != "company-1" {
		t.Fatalf("task input = %+v", call.input)
	}
	wantDue := fixedNow.AddDate(0, 0, 5)
	if call.input.DueDate == nil || !call.input.DueDate.Equal(wantDue) {
		t.Fatalf("due date = %v, want %v", call.input.DueDate, wantDue)
	}
	if len(repo.executions) != 1 || repo.executions[0].Status != StatusSuccess {
		t.Fatalf("executions = %+v", repo.executions)
	}
}

func TestEventHandlerSkipsEventWithoutCoreRecord(t *testing.T) {
	repo := &fakeRepo{rules: []Rule{{
		ID: "rule-1", WorkspaceID: "ws-1", Name: "Task note",
		EventName: "task.created", ActionType: ActionAddNote,
		ActionConfig: ActionConfig{Body: "note"}, Enabled: true,
	}}}
	records := &fakeRecords{}
	handler := newEventHandler(repo, records, nil, nil)
	event := extension.Event{
		ID: 3, Name: "task.created", WorkspaceID: "ws-1",
		EntityType: "task", EntityID: "task-1", Payload: map[string]any{"title": "x"},
	}
	if err := handler(context.Background(), event); err != nil {
		t.Fatalf("skip returned error: %v", err)
	}
	if len(records.notes) != 0 || len(records.tasks) != 0 {
		t.Fatalf("skip performed action: notes=%d tasks=%d", len(records.notes), len(records.tasks))
	}
	if len(repo.executions) != 1 || repo.executions[0].Status != StatusSkipped {
		t.Fatalf("executions = %+v", repo.executions)
	}

	// note.added carries relation ids in its payload and resolves to that record.
	noteEvent := extension.Event{
		ID: 4, Name: "note.added", WorkspaceID: "ws-1", EntityType: "note",
		Payload: map[string]any{"relation_type": "person", "relation_id": "person-1"},
	}
	repo.rules = []Rule{{
		ID: "rule-note", WorkspaceID: "ws-1", Name: "Note note",
		EventName: "note.added", ActionType: ActionAddNote,
		ActionConfig: ActionConfig{Body: "from relation"}, Enabled: true,
	}}
	if err := handler(context.Background(), noteEvent); err != nil {
		t.Fatalf("note event returned error: %v", err)
	}
	if len(records.notes) != 1 || records.notes[0].kind != extension.RecordPerson || records.notes[0].id != "person-1" {
		t.Fatalf("relation note call = %+v", records.notes)
	}
}

func TestEventHandlerContinuesAfterPerRuleFailureAndPanic(t *testing.T) {
	repo := &fakeRepo{rules: []Rule{
		{ID: "rule-bad", WorkspaceID: "ws-1", Name: "Bad", EventName: "opportunity.created", ActionType: ActionAddNote, ActionConfig: ActionConfig{Body: "bad"}, Enabled: true},
		{ID: "rule-good", WorkspaceID: "ws-1", Name: "Good", EventName: "opportunity.created", ActionType: ActionAddNote, ActionConfig: ActionConfig{Body: "good"}, Enabled: true},
	}}
	records := &fakeRecords{failBody: "bad"}
	handler := newEventHandler(repo, records, nil, nil)
	event := extension.Event{
		ID: 11, Name: "opportunity.created", WorkspaceID: "ws-1",
		EntityType: "opportunity", EntityID: "opp-1",
	}
	err := handler(context.Background(), event)
	if err == nil || !strings.Contains(err.Error(), "note failed") {
		t.Fatalf("handler error = %v, want note failed", err)
	}
	if len(records.notes) != 2 {
		t.Fatalf("notes attempted = %d, want 2", len(records.notes))
	}
	statuses := map[string]string{}
	for _, execution := range repo.executions {
		statuses[execution.RuleID] = execution.Status
	}
	if statuses["rule-bad"] != StatusError || statuses["rule-good"] != StatusSuccess {
		t.Fatalf("execution statuses = %+v", statuses)
	}

	// A panicking dependency is contained per rule and other rules still run.
	repo2 := &fakeRepo{rules: []Rule{
		{ID: "rule-panic", WorkspaceID: "ws-1", Name: "Panic", EventName: "opportunity.created", ActionType: ActionAddNote, ActionConfig: ActionConfig{Body: "panic"}, Enabled: true},
		{ID: "rule-good", WorkspaceID: "ws-1", Name: "Good", EventName: "opportunity.created", ActionType: ActionAddNote, ActionConfig: ActionConfig{Body: "good"}, Enabled: true},
	}}
	records2 := &fakeRecords{panicBody: "panic"}
	handler2 := newEventHandler(repo2, records2, nil, nil)
	err = handler2(context.Background(), event)
	if err == nil || !strings.Contains(err.Error(), "panic") {
		t.Fatalf("panic handler error = %v, want panic contained", err)
	}
	if len(records2.notes) != 2 {
		t.Fatalf("notes after panic = %d, want 2", len(records2.notes))
	}
	statuses = map[string]string{}
	for _, execution := range repo2.executions {
		statuses[execution.RuleID] = execution.Status
	}
	if statuses["rule-panic"] != StatusError || statuses["rule-good"] != StatusSuccess {
		t.Fatalf("panic execution statuses = %+v", statuses)
	}
}

func TestEventHandlerValidatesConfigAndHandlesRepoErrors(t *testing.T) {
	repo := &fakeRepo{rules: []Rule{{
		ID: "rule-invalid", WorkspaceID: "ws-1", Name: "Invalid",
		EventName: "opportunity.created", ActionType: ActionAddNote,
		ActionConfig: ActionConfig{}, Enabled: true,
	}}}
	records := &fakeRecords{}
	handler := newEventHandler(repo, records, nil, nil)
	event := extension.Event{
		ID: 5, Name: "opportunity.created", WorkspaceID: "ws-1",
		EntityType: "opportunity", EntityID: "opp-1",
	}
	if err := handler(context.Background(), event); err == nil {
		t.Fatal("invalid config returned nil error")
	}
	if len(records.notes) != 0 {
		t.Fatal("invalid config executed action")
	}
	if len(repo.executions) != 1 || repo.executions[0].Status != StatusError {
		t.Fatalf("invalid execution = %+v", repo.executions)
	}

	failingRepo := &fakeRepo{listErr: errors.New("database down")}
	failingHandler := newEventHandler(failingRepo, records, nil, nil)
	if err := failingHandler(context.Background(), event); err == nil || !strings.Contains(err.Error(), "database down") {
		t.Fatalf("repo error = %v", err)
	}

	missingWorkspace := extension.Event{ID: 6, Name: "opportunity.created"}
	if err := handler(context.Background(), missingWorkspace); err == nil {
		t.Fatal("event without workspace returned nil error")
	}
}

func TestEditAndUpdateValidationScopeAndCSRF(t *testing.T) {
	repo := &fakeRepo{rules: []Rule{
		{
			ID: "r1", WorkspaceID: "ws-1", Name: "Original", EventName: EventStageChanged,
			Condition:  Condition{OnlyWonStage: true, StageNameIn: []string{"Won"}},
			ActionType: ActionAddNote, ActionConfig: ActionConfig{Body: "Original <note>"},
			Enabled: true,
		},
		{
			ID: "r2", WorkspaceID: "ws-2", Name: "Other", EventName: EventStageChanged,
			ActionType: ActionAddNote, ActionConfig: ActionConfig{Body: "Other"}, Enabled: true,
		},
	}}
	h := newHTTPHandlers(repo, nil, nil)

	renderer := &fakePageRenderer{}
	req := testRequest(http.MethodGet, "/ext/workflows/edit/r1", "ws-1", "csrf", nil)
	req.SetPathValue("id", "r1")
	req = req.WithContext(extension.WithPageRenderer(req.Context(), renderer))
	rec := httptest.NewRecorder()
	h.edit(rec, req)
	if rec.Code != http.StatusOK || !renderer.called {
		t.Fatalf("edit status=%d called=%v", rec.Code, renderer.called)
	}
	body := string(renderer.page.Body)
	for _, want := range []string{
		`action="/ext/workflows/update"`, `name="id" value="r1"`,
		`value="Original"`, `Original &lt;note&gt;`, `value="Won"`, `name="enabled"`,
	} {
		if !strings.Contains(body, want) {
			t.Fatalf("edit page missing %q", want)
		}
	}
	if strings.Contains(body, "Original <note>") {
		t.Fatal("edit page rendered unescaped action content")
	}

	crossReq := testRequest(http.MethodGet, "/ext/workflows/edit/r2", "ws-1", "csrf", nil)
	crossReq.SetPathValue("id", "r2")
	crossRec := httptest.NewRecorder()
	h.edit(crossRec, crossReq)
	if crossRec.Code != http.StatusNotFound {
		t.Fatalf("cross-workspace edit status = %d, want 404", crossRec.Code)
	}

	updateForm := url.Values{
		"csrf_token": {"csrf"}, "id": {"r1"}, "name": {"Updated"},
		"event_name": {"opportunity.updated"}, "action_type": {ActionAddNoteAndTask},
		"body": {"New {{record_title}}"}, "title": {"Task for {{record_title}}"},
		"description": {"At {{stage_name}}"}, "due_days": {"2"},
		"amount_gte": {"1000"}, "stage_name_in": {"Won, Closed Won"},
		"payload_field": {"is_won"}, "payload_value": {"true"},
		"enabled_present": {"1"},
	}
	badCSRF := testRequest(http.MethodPost, "/ext/workflows/update", "ws-1", "csrf", url.Values{
		"csrf_token": {"wrong"}, "id": {"r1"}, "name": {"Hacked"},
	})
	rec = httptest.NewRecorder()
	h.update(rec, badCSRF)
	if rec.Code != http.StatusBadRequest || repo.rules[0].Name != "Original" {
		t.Fatalf("update bad CSRF status=%d name=%q", rec.Code, repo.rules[0].Name)
	}

	invalid := testRequest(http.MethodPost, "/ext/workflows/update", "ws-1", "csrf", url.Values{
		"csrf_token": {"csrf"}, "id": {"r1"}, "name": {"Broken"},
		"event_name": {"opportunity.updated"}, "action_type": {ActionAddNoteAndTask},
		"body": {"note"},
	})
	rec = httptest.NewRecorder()
	h.update(rec, invalid)
	loc, _ := url.Parse(rec.Header().Get("Location"))
	if rec.Code != http.StatusSeeOther || !strings.Contains(loc.Query().Get("flash"), "Could not update workflow") {
		t.Fatalf("invalid update status=%d location=%q", rec.Code, rec.Header().Get("Location"))
	}
	if repo.rules[0].Name != "Original" {
		t.Fatal("invalid update mutated rule")
	}

	cross := testRequest(http.MethodPost, "/ext/workflows/update", "ws-1", "csrf", url.Values{
		"csrf_token": {"csrf"}, "id": {"r2"}, "name": {"Stolen"},
		"event_name": {"opportunity.updated"}, "action_type": {ActionAddNote},
		"body": {"note"},
	})
	rec = httptest.NewRecorder()
	h.update(rec, cross)
	loc, _ = url.Parse(rec.Header().Get("Location"))
	if rec.Code != http.StatusSeeOther || loc.Query().Get("flash") != "Workflow not found." {
		t.Fatalf("cross update status=%d location=%q", rec.Code, rec.Header().Get("Location"))
	}
	if repo.rules[1].Name != "Other" {
		t.Fatal("cross-workspace update mutated rule")
	}

	ok := testRequest(http.MethodPost, "/ext/workflows/update", "ws-1", "csrf", updateForm)
	rec = httptest.NewRecorder()
	h.update(rec, ok)
	loc, _ = url.Parse(rec.Header().Get("Location"))
	if rec.Code != http.StatusSeeOther || loc.Query().Get("flash") != "Workflow updated." {
		t.Fatalf("update status=%d location=%q", rec.Code, rec.Header().Get("Location"))
	}
	updated := repo.rules[0]
	// enabled_present is set but enabled is omitted, so the rule is disabled.
	if updated.Name != "Updated" || updated.EventName != "opportunity.updated" || updated.ActionType != ActionAddNoteAndTask || updated.Enabled {
		t.Fatalf("updated rule = %+v", updated)
	}
	if updated.Condition.AmountGTE == nil || *updated.Condition.AmountGTE != 1000 || len(updated.Condition.StageNameIn) != 2 || updated.Condition.PayloadEquals["is_won"] != "true" {
		t.Fatalf("updated condition = %+v", updated.Condition)
	}
	if updated.ActionConfig.Title != "Task for {{record_title}}" || updated.ActionConfig.DueDays != 2 {
		t.Fatalf("updated config = %+v", updated.ActionConfig)
	}
}

func TestIndexFiltersExecutionsByRuleAndWorkspace(t *testing.T) {
	repo := &fakeRepo{
		rules: []Rule{
			{ID: "r1", WorkspaceID: "ws-1", Name: "One", EventName: "company.created", ActionType: ActionAddNote, ActionConfig: ActionConfig{Body: "x"}, Enabled: true},
			{ID: "r2", WorkspaceID: "ws-1", Name: "Two", EventName: "company.created", ActionType: ActionAddNote, ActionConfig: ActionConfig{Body: "x"}, Enabled: true},
		},
		executions: []Execution{
			{WorkspaceID: "ws-1", RuleID: "r1", RuleName: "One", EventID: 1, EventName: "company.created", Status: StatusSuccess, CreatedAt: time.Date(2026, 1, 1, 0, 0, 0, 0, time.UTC)},
			{WorkspaceID: "ws-1", RuleID: "r2", RuleName: "Two", EventID: 2, EventName: "company.created", Status: StatusError, ErrorMessage: "boom", CreatedAt: time.Date(2026, 1, 2, 0, 0, 0, 0, time.UTC)},
			{WorkspaceID: "ws-2", RuleID: "r1", RuleName: "Other", EventID: 3, EventName: "company.created", Status: StatusSuccess, CreatedAt: time.Date(2026, 1, 3, 0, 0, 0, 0, time.UTC)},
		},
	}
	h := newHTTPHandlers(repo, nil, nil)
	renderer := &fakePageRenderer{}
	req := testRequest(http.MethodGet, "/ext/workflows?rule=r2", "ws-1", "csrf", nil)
	req = req.WithContext(extension.WithPageRenderer(req.Context(), renderer))
	rec := httptest.NewRecorder()
	h.index(rec, req)
	if rec.Code != http.StatusOK || !renderer.called {
		t.Fatalf("index status=%d called=%v", rec.Code, renderer.called)
	}
	body := string(renderer.page.Body)
	if !strings.Contains(body, "Two") || !strings.Contains(body, "boom") || !strings.Contains(body, `name="rule"`) {
		t.Fatalf("filtered executions page missing expected content")
	}
	if strings.Contains(body, "Other") {
		t.Fatal("cross-workspace execution leaked into page")
	}
	if strings.Contains(body, "One") && strings.Contains(body, "2026-01-01 00:00") {
		t.Fatal("unfiltered rule execution appeared for rule filter")
	}
}

func TestEventHandlerCombinedActionInterpolatesAndIsolatesFailures(t *testing.T) {
	repo := &fakeRepo{rules: []Rule{{
		ID: "rule-combined", WorkspaceID: "ws-1", Name: "Combined",
		EventName:  EventStageChanged,
		Condition:  Condition{AmountGTE: floatPtr(1000), StageNameIn: []string{"Won"}},
		ActionType: ActionAddNoteAndTask,
		ActionConfig: ActionConfig{
			Body: "{{record_title}} moved to {{stage_name}}", Title: "Follow up on {{record_title}}",
			Description: "Event {{event_name}}", DueDays: 2,
		},
		Enabled: true,
	}}}
	records := &fakeRecords{}
	fixedNow := time.Date(2026, 4, 1, 12, 0, 0, 0, time.UTC)
	handler := newEventHandler(repo, records, func() time.Time { return fixedNow }, nil)
	event := extension.Event{
		ID: 88, Name: EventStageChanged, WorkspaceID: "ws-1", ActorID: "user-1",
		EntityType: "opportunity", EntityID: "opp-1",
		Payload: map[string]any{"name": "Acme renewal", "amount": 2500.0, "to_stage_name": "Won", "is_won": true},
	}
	if err := handler(context.Background(), event); err != nil {
		t.Fatalf("handler error: %v", err)
	}
	if len(records.notes) != 1 || len(records.tasks) != 1 {
		t.Fatalf("combined action calls notes=%d tasks=%d", len(records.notes), len(records.tasks))
	}
	if records.notes[0].body != "Acme renewal moved to Won" || records.notes[0].key != "workflow:rule-combined:88:note" {
		t.Fatalf("note call = %+v", records.notes[0])
	}
	if records.tasks[0].input.Title != "Follow up on Acme renewal" || records.tasks[0].input.Description != "Event opportunity.stage_changed" {
		t.Fatalf("task call = %+v", records.tasks[0].input)
	}
	if len(repo.executions) != 1 || repo.executions[0].Status != StatusSuccess {
		t.Fatalf("executions = %+v", repo.executions)
	}

	// Note failure does not prevent task creation, and execution is marked error.
	repo2 := &fakeRepo{rules: repo.rules}
	records2 := &fakeRecords{failBody: "Acme renewal moved to Won"}
	handler2 := newEventHandler(repo2, records2, func() time.Time { return fixedNow }, nil)
	if err := handler2(context.Background(), event); err == nil || !strings.Contains(err.Error(), "note failed") {
		t.Fatalf("combined partial failure error = %v", err)
	}
	if len(records2.notes) != 1 || len(records2.tasks) != 1 {
		t.Fatalf("partial failure calls notes=%d tasks=%d", len(records2.notes), len(records2.tasks))
	}
	if len(repo2.executions) != 1 || repo2.executions[0].Status != StatusError || !strings.Contains(repo2.executions[0].ErrorMessage, "note failed") {
		t.Fatalf("partial failure executions = %+v", repo2.executions)
	}
}

func floatPtr(value float64) *float64 { return &value }
