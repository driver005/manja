package aiassist

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"html/template"
	"net/http"
	"net/url"
	"strings"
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
func (h *handler) replyFor(ctx context.Context, workspaceID, content string) (string, error) {
	lower := strings.ToLower(content)
	switch {
	case containsAny(lower, "company", "companies"):
		records, err := h.records.ListRecords(ctx, workspaceID, extension.RecordCompany, extension.RecordFilter{})
		if err != nil {
			return "", err
		}
		return countReply(len(records), "companies", "company"), nil
	case containsAny(lower, "person", "people"):
		records, err := h.records.ListRecords(ctx, workspaceID, extension.RecordPerson, extension.RecordFilter{})
		if err != nil {
			return "", err
		}
		return countReply(len(records), "people", "person"), nil
	case containsAny(lower, "opportunity", "opportunities"):
		records, err := h.records.ListRecords(ctx, workspaceID, extension.RecordOpportunity, extension.RecordFilter{})
		if err != nil {
			return "", err
		}
		return countReply(len(records), "opportunities", "opportunity"), nil
	default:
		return "I can answer questions about companies, people, and opportunities in this workspace.", nil
	}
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
