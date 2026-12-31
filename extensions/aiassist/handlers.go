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
	repo    Repository
	records extension.RecordService
	now     func() time.Time
}

type indexData struct {
	CSRF          string
	Conversations []conversationView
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
	body, err := executeTemplate(indexTemplate, "index", indexData{
		CSRF:          info.CSRFToken,
		Conversations: views,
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
	conv, _, err := h.repo.GetConversation(r.Context(), info.WorkspaceID, info.UserID, id)
	if errors.Is(err, ErrNotFound) {
		http.Error(w, "Conversation not found", http.StatusNotFound)
		return
	}
	if err != nil {
		http.Error(w, "could not load conversation", http.StatusInternalServerError)
		return
	}
	if _, err := h.repo.AddMessage(r.Context(), info.WorkspaceID, info.UserID, id, "user", content); err != nil {
		http.Error(w, "could not add message", http.StatusInternalServerError)
		return
	}
	reply, err := h.replyFor(r.Context(), info.WorkspaceID, content)
	if err != nil {
		http.Error(w, "could not generate reply", http.StatusInternalServerError)
		return
	}
	if _, err := h.repo.AddMessage(r.Context(), info.WorkspaceID, info.UserID, id, "assistant", reply); err != nil {
		http.Error(w, "could not add reply", http.StatusInternalServerError)
		return
	}
	redirectFlash(w, r, "Reply sent to "+conv.Title+".")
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
