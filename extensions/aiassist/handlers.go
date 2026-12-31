package aiassist

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"html/template"
	"net/http"
	"net/url"
	"strings"
	"sync"
	"time"
	"unicode/utf8"

	"github.com/driver005/manja/pkg/extension"
)

const maxTitleLen = 120

type handler struct {
	repo       Repository
	records    extension.RecordService
	jobs       extension.JobQueue
	settings   extension.SettingStore
	secrets    extension.SecretStore
	httpClient *http.Client
	now        func() time.Time

	mu     sync.Mutex
	agents map[string]map[string]Agent
	runs   map[string]map[string][]AgentRun
}

type indexData struct {
	CSRF                   string
	Conversations          []conversationView
	Settings               settingsForm
	APIKeyConfigured       bool
	SecretStorageAvailable bool
	Error                  string
}

type conversationView struct {
	ID       string
	Title    string
	Messages []Message
}

func (h *handler) requestInfo(w http.ResponseWriter, r *http.Request) (extension.RequestInfo, bool) {
	info, ok := extension.RequestInfoFromContext(r.Context())
	if !ok || info.WorkspaceID == "" || info.UserID == "" {
		http.Error(w, "missing request context", http.StatusInternalServerError)
		return extension.RequestInfo{}, false
	}
	return info, true
}

func (h *handler) index(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	cfg, err := loadSettings(r.Context(), h.settings, info.WorkspaceID)
	if err != nil {
		http.Error(w, "could not load settings", http.StatusInternalServerError)
		return
	}
	h.renderIndex(w, r, info, cfg, "")
}

func (h *handler) renderIndex(w http.ResponseWriter, r *http.Request, info extension.RequestInfo, cfg settingsConfig, errorMessage string) {
	conversations, err := h.repo.ListConversations(r.Context(), info.WorkspaceID, info.UserID)
	if err != nil {
		http.Error(w, "could not load conversations", http.StatusInternalServerError)
		return
	}
	views := make([]conversationView, 0, len(conversations))
	for _, conv := range conversations {
		_, messages, err := h.repo.GetConversation(r.Context(), info.WorkspaceID, info.UserID, conv.ID)
		if err != nil {
			if errors.Is(err, ErrNotFound) {
				continue
			}
			http.Error(w, "could not load conversation", http.StatusInternalServerError)
			return
		}
		views = append(views, conversationView{ID: conv.ID, Title: conv.Title, Messages: messages})
	}
	configured, available := h.secretStatus(r.Context(), info.WorkspaceID)
	body, err := executeTemplate(indexTemplate, "index", indexData{
		CSRF:                   info.CSRFToken,
		Conversations:          views,
		Settings:               settingsFormFromConfig(cfg),
		APIKeyConfigured:       configured,
		SecretStorageAvailable: available,
		Error:                  errorMessage,
	})
	if err != nil {
		http.Error(w, "could not render conversations", http.StatusInternalServerError)
		return
	}
	page := extension.Page{
		Title:    "AI Assistant",
		Subtitle: "Chat with workspace records about companies, people, and opportunities.",
		Body:     body,
	}
	if err := extension.RenderPage(w, r, page); err != nil {
		http.Error(w, "could not render page", http.StatusInternalServerError)
	}
}

func (h *handler) renderIndexError(w http.ResponseWriter, r *http.Request, info extension.RequestInfo, message string) {
	cfg, err := loadSettings(r.Context(), h.settings, info.WorkspaceID)
	if err != nil {
		http.Error(w, "could not load settings", http.StatusInternalServerError)
		return
	}
	h.renderIndex(w, r, info, cfg, message)
}

func (h *handler) createConversation(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	if err := r.ParseForm(); err != nil {
		redirectFlash(w, r, "The form could not be read. Please try again.")
		return
	}
	title := strings.TrimSpace(r.PostFormValue("title"))
	if title == "" {
		redirectFlash(w, r, "Title is required.")
		return
	}
	if utf8.RuneCountInString(title) > maxTitleLen {
		redirectFlash(w, r, fmt.Sprintf("Title must be %d characters or fewer.", maxTitleLen))
		return
	}
	if _, err := h.repo.CreateConversation(r.Context(), info.WorkspaceID, info.UserID, title); err != nil {
		http.Error(w, "could not create conversation", http.StatusInternalServerError)
		return
	}
	redirectFlash(w, r, "Conversation created.")
}

func (h *handler) addMessage(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	id := strings.TrimSpace(r.PathValue("id"))
	if id == "" {
		http.Error(w, "Conversation not found", http.StatusNotFound)
		return
	}
	if err := r.ParseForm(); err != nil {
		redirectFlash(w, r, "The form could not be read. Please try again.")
		return
	}
	content := strings.TrimSpace(r.PostFormValue("content"))
	if content == "" {
		redirectFlash(w, r, "Message content is required.")
		return
	}
	if h.jobs == nil {
		http.Error(w, "Reply queue is unavailable.", http.StatusServiceUnavailable)
		return
	}
	if _, _, err := h.repo.GetConversation(r.Context(), info.WorkspaceID, info.UserID, id); errors.Is(err, ErrNotFound) {
		http.Error(w, "Conversation not found", http.StatusNotFound)
		return
	} else if err != nil {
		http.Error(w, "could not load conversation", http.StatusInternalServerError)
		return
	}
	msg, err := h.repo.AddMessage(r.Context(), info.WorkspaceID, info.UserID, id, "user", content)
	if err != nil {
		http.Error(w, "could not add message", http.StatusInternalServerError)
		return
	}
	request := extension.JobRequest{
		WorkspaceID: info.WorkspaceID,
		ExtensionID: extensionID,
		Name:        jobGenerateReply,
		Payload: generateReplyPayload{
			WorkspaceID:    info.WorkspaceID,
			ConversationID: id,
			UserMessageID:  msg.ID,
			Content:        content,
		},
		IdempotencyKey: "aiassist:" + msg.ID,
	}
	if err := h.jobs.Enqueue(r.Context(), request); err != nil {
		http.Error(w, "could not queue reply", http.StatusInternalServerError)
		return
	}
	redirectFlash(w, r, "Reply queued.")
}

func (h *handler) saveSettings(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	if h.settings == nil {
		http.Error(w, "Settings storage is unavailable.", http.StatusServiceUnavailable)
		return
	}
	if err := r.ParseForm(); err != nil {
		redirectFlash(w, r, "The form could not be read. Please try again.")
		return
	}
	raw := settingsConfig{
		Provider:     strings.TrimSpace(r.PostFormValue("provider")),
		BaseURL:      strings.TrimSpace(r.PostFormValue("base_url")),
		Model:        strings.TrimSpace(r.PostFormValue("model")),
		SystemPrompt: strings.TrimSpace(r.PostFormValue("system_prompt")),
	}
	cfg, err := validateSettings(raw.Provider, raw.BaseURL, raw.Model, raw.SystemPrompt)
	if err != nil {
		h.renderIndex(w, r, info, raw, err.Error())
		return
	}
	if err := writeSettings(r.Context(), h.settings, info.WorkspaceID, cfg); err != nil {
		h.renderIndex(w, r, info, cfg, "Could not save settings: "+err.Error())
		return
	}
	redirectFlash(w, r, "Settings saved.")
}

func (h *handler) saveAPIKey(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	if h.secrets == nil {
		http.Error(w, "Secret storage is unavailable; configure MANJA_SECRET_KEY to store API keys.", http.StatusServiceUnavailable)
		return
	}
	if err := r.ParseForm(); err != nil {
		redirectFlash(w, r, "The form could not be read. Please try again.")
		return
	}
	key := strings.TrimSpace(r.PostFormValue("api_key"))
	if key == "" {
		h.renderIndexError(w, r, info, "API key is required.")
		return
	}
	if len(key) > maxAPIKeyLength {
		h.renderIndexError(w, r, info, fmt.Sprintf("API key must be at most %d characters.", maxAPIKeyLength))
		return
	}
	if err := h.secrets.PutSecret(r.Context(), info.WorkspaceID, extensionID, secretAPIKey, []byte(key)); err != nil {
		http.Error(w, fmt.Sprintf("Could not store API key: %v. Configure MANJA_SECRET_KEY to enable encrypted secret storage.", err), http.StatusServiceUnavailable)
		return
	}
	redirectFlash(w, r, "API key saved.")
}

func (h *handler) deleteAPIKey(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	if h.secrets == nil {
		http.Error(w, "Secret storage is unavailable; configure MANJA_SECRET_KEY to manage API keys.", http.StatusServiceUnavailable)
		return
	}
	if err := h.secrets.DeleteSecret(r.Context(), info.WorkspaceID, extensionID, secretAPIKey); err != nil {
		http.Error(w, fmt.Sprintf("Could not clear API key: %v", err), http.StatusServiceUnavailable)
		return
	}
	redirectFlash(w, r, "API key cleared.")
}

// replyFor inspects the user message and produces a deterministic assistant
// reply from the workspace record counts.
func replyForText(ctx context.Context, records extension.RecordService, workspaceID, content string) (string, error) {
	lower := strings.ToLower(content)

	// Tool-like: search companies named X
	if strings.Contains(lower, "search companies named ") {
		q := strings.TrimSpace(content[strings.Index(lower, "search companies named ")+len("search companies named "):])
		recs, err := records.ListRecords(ctx, workspaceID, extension.RecordCompany, extension.RecordFilter{Search: q})
		if err != nil {
			return "", err
		}
		names := make([]string, 0, len(recs))
		for _, r := range recs {
			names = append(names, r.Title)
		}
		if len(names) == 0 {
			return "No companies found.", nil
		}
		return "Companies: " + strings.Join(names, ", "), nil
	}
	// Tool-like: show opportunity details for X
	if strings.Contains(lower, "show opportunity details for ") {
		q := strings.TrimSpace(content[strings.Index(lower, "show opportunity details for ")+len("show opportunity details for "):])
		recs, err := records.ListRecords(ctx, workspaceID, extension.RecordOpportunity, extension.RecordFilter{Search: q})
		if err != nil {
			return "", err
		}
		if len(recs) == 0 {
			return "No opportunity found.", nil
		}
		r := recs[0]
		return fmt.Sprintf("Opportunity: %s (%v)", r.Title, r.Fields), nil
	}
	// Tool-like: create note on X: Y
	if strings.Contains(lower, "create note on ") && strings.Contains(content, ":") {
		parts := strings.SplitN(content, ":", 2)
		left := strings.TrimSpace(parts[0])
		body := strings.TrimSpace(parts[1])
		name := strings.TrimSpace(strings.TrimPrefix(strings.ToLower(left), "create note on "))
		_ = name
		// search across companies
		recs, _ := records.ListRecords(ctx, workspaceID, extension.RecordCompany, extension.RecordFilter{Search: name})
		var kind extension.RecordKind
		var id string
		if len(recs) > 0 {
			kind = extension.RecordCompany
			id = recs[0].ID
		} else {
			precs, _ := records.ListRecords(ctx, workspaceID, extension.RecordPerson, extension.RecordFilter{Search: name})
			if len(precs) > 0 {
				kind = extension.RecordPerson
				id = precs[0].ID
			} else {
				orecs, _ := records.ListRecords(ctx, workspaceID, extension.RecordOpportunity, extension.RecordFilter{Search: name})
				if len(orecs) > 0 {
					kind = extension.RecordOpportunity
					id = orecs[0].ID
				}
			}
		}
		if id == "" {
			return "Record not found.", nil
		}
		if err := records.AddRecordNoteOnce(ctx, workspaceID, "", kind, id, body, "aiassist:note:"+id+":"+body); err != nil {
			return "", err
		}
		return "Note created.", nil
	}
	// Tool-like: create task: X
	if strings.HasPrefix(lower, "create task:") {
		title := strings.TrimSpace(content[len("create task:"):])
		id, err := records.CreateTask(ctx, workspaceID, "", extension.TaskInput{Title: title})
		if err != nil {
			return "", err
		}
		return fmt.Sprintf("Task created: %s", id), nil
	}

	switch {
	case containsAny(lower, "company", "companies"):
		recs, err := records.ListRecords(ctx, workspaceID, extension.RecordCompany, extension.RecordFilter{})
		if err != nil {
			return "", err
		}
		return countReply(len(recs), "companies", "company"), nil
	case containsAny(lower, "person", "people"):
		recs, err := records.ListRecords(ctx, workspaceID, extension.RecordPerson, extension.RecordFilter{})
		if err != nil {
			return "", err
		}
		return countReply(len(recs), "people", "person"), nil
	case containsAny(lower, "opportunity", "opportunities"):
		recs, err := records.ListRecords(ctx, workspaceID, extension.RecordOpportunity, extension.RecordFilter{})
		if err != nil {
			return "", err
		}
		return countReply(len(recs), "opportunities", "opportunity"), nil
	default:
		return "I can answer questions about companies, people, and opportunities in this workspace.", nil
	}
}

func (h *handler) replyFor(ctx context.Context, workspaceID, content string) (string, error) {
	return replyForText(ctx, h.records, workspaceID, content)
}

func containsAny(haystack string, needles ...string) bool {
	for _, needle := range needles {
		if strings.Contains(haystack, needle) {
			return true
		}
	}
	return false
}

func countReply(count int, label, singular string) string {
	if count == 1 {
		return fmt.Sprintf("There is 1 %s in this workspace.", singular)
	}
	return fmt.Sprintf("There are %d %s in this workspace.", count, label)
}

func executeTemplate(tmpl *template.Template, name string, data any) (template.HTML, error) {
	var buf bytes.Buffer
	if err := tmpl.ExecuteTemplate(&buf, name, data); err != nil {
		return "", err
	}
	return template.HTML(buf.String()), nil
}

func redirectFlash(w http.ResponseWriter, r *http.Request, message string) {
	http.Redirect(w, r, "/ext/aiassist?flash="+url.QueryEscape(message), http.StatusSeeOther)
}

func (h *handler) nowTime() time.Time {
	if h.now != nil {
		return h.now()
	}
	return time.Now().UTC()
}

func (h *handler) listAgents(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	h.mu.Lock()
	defer h.mu.Unlock()
	if h.agents == nil {
		h.agents = map[string]map[string]Agent{}
	}
	ws := h.agents[info.WorkspaceID]
	out := make([]Agent, 0, len(ws))
	for _, a := range ws {
		out = append(out, a)
	}
	body, _ := executeTemplate(indexTemplate, "index", indexData{CSRF: info.CSRFToken})
	_ = body
	w.WriteHeader(http.StatusOK)
	_, _ = w.Write([]byte("agents"))
}

func (h *handler) createAgent(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	if err := r.ParseForm(); err != nil {
		http.Error(w, "bad form", http.StatusBadRequest)
		return
	}
	name := strings.TrimSpace(r.PostFormValue("name"))
	if name == "" {
		http.Error(w, "name required", http.StatusBadRequest)
		return
	}
	now := h.nowTime()
	agent := Agent{
		ID:           fmt.Sprintf("agent-%d", now.UnixNano()),
		WorkspaceID:  info.WorkspaceID,
		Name:         name,
		Description:  strings.TrimSpace(r.PostFormValue("description")),
		SystemPrompt: strings.TrimSpace(r.PostFormValue("system_prompt")),
		MaxSteps:     5,
		CreatedAt:    now,
		UpdatedAt:    now,
	}
	if ms := strings.TrimSpace(r.PostFormValue("max_steps")); ms != "" {
		fmt.Sscan(ms, &agent.MaxSteps)
		if agent.MaxSteps <= 0 || agent.MaxSteps > maxAgentSteps {
			agent.MaxSteps = 5
		}
	}
	h.mu.Lock()
	if h.agents == nil {
		h.agents = map[string]map[string]Agent{}
	}
	if h.agents[info.WorkspaceID] == nil {
		h.agents[info.WorkspaceID] = map[string]Agent{}
	}
	h.agents[info.WorkspaceID][agent.ID] = agent
	h.mu.Unlock()
	w.WriteHeader(http.StatusCreated)
	_, _ = w.Write([]byte(agent.ID))
}

func (h *handler) viewAgent(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	id := strings.TrimSpace(r.PathValue("id"))
	h.mu.Lock()
	defer h.mu.Unlock()
	if h.agents == nil || h.agents[info.WorkspaceID] == nil {
		http.Error(w, "not found", http.StatusNotFound)
		return
	}
	a, ok := h.agents[info.WorkspaceID][id]
	if !ok {
		http.Error(w, "not found", http.StatusNotFound)
		return
	}
	w.WriteHeader(http.StatusOK)
	_, _ = w.Write([]byte(a.Name))
}

func (h *handler) runAgent(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	id := strings.TrimSpace(r.PathValue("id"))
	if err := r.ParseForm(); err != nil {
		http.Error(w, "bad form", http.StatusBadRequest)
		return
	}
	input := strings.TrimSpace(r.PostFormValue("input"))
	h.mu.Lock()
	if h.agents == nil || h.agents[info.WorkspaceID] == nil {
		h.mu.Unlock()
		http.Error(w, "not found", http.StatusNotFound)
		return
	}
	agent, ok := h.agents[info.WorkspaceID][id]
	h.mu.Unlock()
	if !ok {
		http.Error(w, "not found", http.StatusNotFound)
		return
	}
	deps := AIDeps{
		Records:    h.records,
		Settings:   h.settings,
		Secrets:    h.secrets,
		HTTPClient: h.httpClient,
		ActorID:    info.UserID,
		Now:        h.now,
	}
	run, err := RunAgent(r.Context(), agent, input, deps)
	if err != nil {
		http.Error(w, "agent failed: "+err.Error(), http.StatusInternalServerError)
		return
	}
	h.mu.Lock()
	if h.runs == nil {
		h.runs = map[string]map[string][]AgentRun{}
	}
	if h.runs[info.WorkspaceID] == nil {
		h.runs[info.WorkspaceID] = map[string][]AgentRun{}
	}
	h.runs[info.WorkspaceID][id] = append(h.runs[info.WorkspaceID][id], run)
	h.mu.Unlock()
	w.WriteHeader(http.StatusOK)
	_, _ = w.Write([]byte(run.Output))
}

func (h *handler) listAgentRuns(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	id := strings.TrimSpace(r.PathValue("id"))
	h.mu.Lock()
	defer h.mu.Unlock()
	if h.runs == nil || h.runs[info.WorkspaceID] == nil {
		w.WriteHeader(http.StatusOK)
		return
	}
	runs := h.runs[info.WorkspaceID][id]
	_ = runs
	w.WriteHeader(http.StatusOK)
}

func (h *handler) viewAgentRun(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	id := strings.TrimSpace(r.PathValue("id"))
	runID := strings.TrimSpace(r.PathValue("runID"))
	h.mu.Lock()
	defer h.mu.Unlock()
	if h.runs == nil || h.runs[info.WorkspaceID] == nil {
		http.Error(w, "not found", http.StatusNotFound)
		return
	}
	for _, run := range h.runs[info.WorkspaceID][id] {
		if run.ID == runID {
			w.WriteHeader(http.StatusOK)
			_, _ = w.Write([]byte(run.Output))
			return
		}
	}
	http.Error(w, "not found", http.StatusNotFound)
}

func (h *handler) enrichCompany(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	id := strings.TrimSpace(r.PathValue("id"))
	writer, _ := h.records.(extension.RecordWriter)
	deps := EnrichDeps{Records: h.records, RecordWriter: writer, HTTPClient: h.httpClient, Now: h.now}
	if err := EnrichCompany(r.Context(), id, info.WorkspaceID, deps); err != nil {
		status := http.StatusInternalServerError
		if errors.Is(err, ErrEnrichmentRateLimit) {
			status = http.StatusTooManyRequests
		}
		http.Error(w, err.Error(), status)
		return
	}
	rec, err := h.records.GetRecord(r.Context(), info.WorkspaceID, extension.RecordCompany, id)
	w.Header().Set("Content-Type", "application/json")
	if err != nil {
		_ = json.NewEncoder(w).Encode(map[string]any{"enriched": true, "id": id})
		return
	}
	_ = json.NewEncoder(w).Encode(map[string]any{"id": rec.ID, "title": rec.Title, "fields": rec.Fields})
}

func (h *handler) enrichPerson(w http.ResponseWriter, r *http.Request) {
	info, ok := h.requestInfo(w, r)
	if !ok {
		return
	}
	id := strings.TrimSpace(r.PathValue("id"))
	writer, _ := h.records.(extension.RecordWriter)
	deps := EnrichDeps{Records: h.records, RecordWriter: writer, HTTPClient: h.httpClient, Now: h.now}
	if err := EnrichPerson(r.Context(), id, info.WorkspaceID, deps); err != nil {
		status := http.StatusInternalServerError
		if errors.Is(err, ErrEnrichmentRateLimit) {
			status = http.StatusTooManyRequests
		}
		http.Error(w, err.Error(), status)
		return
	}
	rec, err := h.records.GetRecord(r.Context(), info.WorkspaceID, extension.RecordPerson, id)
	w.Header().Set("Content-Type", "application/json")
	if err != nil {
		_ = json.NewEncoder(w).Encode(map[string]any{"enriched": true, "id": id})
		return
	}
	_ = json.NewEncoder(w).Encode(map[string]any{"id": rec.ID, "title": rec.Title, "fields": rec.Fields})
}
