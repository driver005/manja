package workflows

import (
	"crypto/subtle"
	"errors"
	"net/http"
	"net/url"
	"strconv"
	"strings"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

type httpHandlers struct {
	repo Repository
	now  func() time.Time
}

func newHTTPHandlers(repo Repository, now func() time.Time) *httpHandlers {
	if now == nil {
		now = time.Now
	}
	return &httpHandlers{repo: repo, now: now}
}

func (h *httpHandlers) register(reg *extension.Registrar) error {
	routes := []extension.Route{
		{Method: http.MethodGet, Path: "/", Handler: h.index},
		{Method: http.MethodPost, Path: "/create", Handler: h.create},
		{Method: http.MethodPost, Path: "/toggle", Handler: h.toggle},
		{Method: http.MethodPost, Path: "/delete", Handler: h.delete},
	}
	for _, route := range routes {
		if err := reg.AddRoute(route); err != nil {
			return err
		}
	}
	return nil
}

func (h *httpHandlers) index(w http.ResponseWriter, r *http.Request) {
	info, ok := requestInfo(r)
	if !ok {
		http.Error(w, "extension request context unavailable", http.StatusInternalServerError)
		return
	}
	rules, err := h.repo.ListRules(r.Context(), info.WorkspaceID)
	if err != nil {
		http.Error(w, "could not load workflows", http.StatusInternalServerError)
		return
	}
	executions, err := h.repo.ListRecentExecutions(r.Context(), info.WorkspaceID, 10)
	if err != nil {
		executions = nil
	}
	body, err := renderPage(info.CSRFToken, rules, executions)
	if err != nil {
		http.Error(w, "could not render workflows", http.StatusInternalServerError)
		return
	}
	if err := extension.RenderPage(w, r, extension.Page{
		Title:    "Workflows",
		Subtitle: "Automate notes and tasks when CRM events happen.",
		Active:   "workflows",
		Body:     body,
	}); err != nil {
		http.Error(w, "could not render workflows", http.StatusInternalServerError)
		return
	}
}

func (h *httpHandlers) create(w http.ResponseWriter, r *http.Request) {
	info, ok := requestInfo(r)
	if !ok {
		http.Error(w, "extension request context unavailable", http.StatusInternalServerError)
		return
	}
	if !validCSRF(r, info) {
		http.Error(w, "invalid CSRF token", http.StatusBadRequest)
		return
	}
	if err := r.ParseForm(); err != nil {
		redirectWithFlash(w, r, "Could not read form.")
		return
	}
	input, err := parseRuleInput(r.PostForm)
	if err != nil {
		redirectWithFlash(w, r, "Could not create workflow: "+err.Error())
		return
	}
	if _, err := h.repo.CreateRule(r.Context(), info.WorkspaceID, input); err != nil {
		http.Error(w, "could not create workflow", http.StatusInternalServerError)
		return
	}
	redirectWithFlash(w, r, "Workflow created.")
}

func (h *httpHandlers) toggle(w http.ResponseWriter, r *http.Request) {
	info, ok := requestInfo(r)
	if !ok {
		http.Error(w, "extension request context unavailable", http.StatusInternalServerError)
		return
	}
	if !validCSRF(r, info) {
		http.Error(w, "invalid CSRF token", http.StatusBadRequest)
		return
	}
	id := strings.TrimSpace(r.PostFormValue("id"))
	if id == "" {
		redirectWithFlash(w, r, "Workflow not found.")
		return
	}
	enabled, found, err := h.repo.ToggleRule(r.Context(), info.WorkspaceID, id)
	if err != nil {
		http.Error(w, "could not update workflow", http.StatusInternalServerError)
		return
	}
	if !found {
		redirectWithFlash(w, r, "Workflow not found.")
		return
	}
	if enabled {
		redirectWithFlash(w, r, "Workflow enabled.")
		return
	}
	redirectWithFlash(w, r, "Workflow disabled.")
}

func (h *httpHandlers) delete(w http.ResponseWriter, r *http.Request) {
	info, ok := requestInfo(r)
	if !ok {
		http.Error(w, "extension request context unavailable", http.StatusInternalServerError)
		return
	}
	if !validCSRF(r, info) {
		http.Error(w, "invalid CSRF token", http.StatusBadRequest)
		return
	}
	id := strings.TrimSpace(r.PostFormValue("id"))
	if id == "" {
		redirectWithFlash(w, r, "Workflow not found.")
		return
	}
	found, err := h.repo.DeleteRule(r.Context(), info.WorkspaceID, id)
	if err != nil {
		http.Error(w, "could not delete workflow", http.StatusInternalServerError)
		return
	}
	if !found {
		redirectWithFlash(w, r, "Workflow not found.")
		return
	}
	redirectWithFlash(w, r, "Workflow deleted.")
}

func requestInfo(r *http.Request) (extension.RequestInfo, bool) {
	info, ok := extension.RequestInfoFromContext(r.Context())
	if !ok || strings.TrimSpace(info.WorkspaceID) == "" {
		return extension.RequestInfo{}, false
	}
	return info, true
}

func validCSRF(r *http.Request, info extension.RequestInfo) bool {
	provided := r.PostFormValue("csrf_token")
	expected := info.CSRFToken
	if provided == "" || expected == "" {
		return false
	}
	return subtle.ConstantTimeCompare([]byte(provided), []byte(expected)) == 1
}

func redirectWithFlash(w http.ResponseWriter, r *http.Request, message string) {
	target := "/ext/workflows"
	if message != "" {
		target += "?flash=" + url.QueryEscape(message)
	}
	http.Redirect(w, r, target, http.StatusSeeOther)
}

func parseRuleInput(values url.Values) (RuleInput, error) {
	if values == nil {
		values = url.Values{}
	}
	condition := Condition{
		OnlyWonStage: truthy(values.Get("only_won_stage")) || strings.TrimSpace(values.Get("condition")) == "only_won_stage",
	}
	actionType := strings.TrimSpace(values.Get("action_type"))
	config := ActionConfig{}
	switch actionType {
	case ActionAddNote:
		config.Body = strings.TrimSpace(firstNonEmpty(values.Get("body"), values.Get("note_body")))
	case ActionCreateTask:
		config.Title = strings.TrimSpace(firstNonEmpty(values.Get("title"), values.Get("task_title")))
		config.Description = strings.TrimSpace(firstNonEmpty(values.Get("description"), values.Get("task_description")))
		dueRaw := strings.TrimSpace(firstNonEmpty(values.Get("due_days"), values.Get("task_due_days")))
		if dueRaw != "" {
			dueDays, err := strconv.Atoi(dueRaw)
			if err != nil {
				return RuleInput{}, errors.New("due days must be a whole number")
			}
			config.DueDays = dueDays
		}
	}
	input := RuleInput{
		Name:         strings.TrimSpace(values.Get("name")),
		EventName:    strings.TrimSpace(values.Get("event_name")),
		Condition:    condition,
		ActionType:   actionType,
		ActionConfig: config,
		Enabled:      true,
	}
	if err := ValidateRuleInput(input); err != nil {
		return RuleInput{}, err
	}
	return input, nil
}

func truthy(value string) bool {
	switch strings.ToLower(strings.TrimSpace(value)) {
	case "1", "true", "on", "yes":
		return true
	default:
		return false
	}
}

func firstNonEmpty(values ...string) string {
	for _, value := range values {
		if strings.TrimSpace(value) != "" {
			return value
		}
	}
	return ""
}
