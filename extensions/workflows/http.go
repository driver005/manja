package workflows

import (
	"crypto/subtle"
	"errors"
	"fmt"
	"log"
	"net/http"
	"net/url"
	"strconv"
	"strings"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

type httpHandlers struct {
	repo    Repository
	records extension.RecordService
	now     func() time.Time
}

func newHTTPHandlers(repo Repository, records extension.RecordService, now func() time.Time) *httpHandlers {
	if now == nil {
		now = time.Now
	}
	return &httpHandlers{repo: repo, records: records, now: now}
}

func (h *httpHandlers) register(reg *extension.Registrar) error {
	routes := []extension.Route{
		{Method: http.MethodGet, Path: "/", Handler: h.index},
		{Method: http.MethodGet, Path: "/edit/{id}", Handler: h.edit},
		{Method: http.MethodPost, Path: "/create", Handler: h.create},
		{Method: http.MethodPost, Path: "/update", Handler: h.update},
		{Method: http.MethodPost, Path: "/toggle", Handler: h.toggle},
		{Method: http.MethodPost, Path: "/delete", Handler: h.delete},
		{Method: http.MethodPost, Path: "/executions/{id}/replay", Handler: h.replayExecution},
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
	selectedRule := strings.TrimSpace(r.URL.Query().Get("rule"))
	executions, err := h.recentExecutions(r, info.WorkspaceID, selectedRule)
	if err != nil {
		executions = nil
	}
	log.Printf("DEBUG: executions=%d, selectedRule=%s", len(executions), selectedRule)
	body, err := renderPage(info.CSRFToken, rules, executions, selectedRule)
	log.Printf("DEBUG: body=%s", string(body))
	if err != nil {
		log.Printf("renderPage error: %v", err)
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

func (h *httpHandlers) recentExecutions(r *http.Request, workspaceID, ruleID string) ([]Execution, error) {
	const limit = 25
	if ruleID != "" {
		return h.repo.ListRecentExecutionsForRule(r.Context(), workspaceID, ruleID, limit)
	}
	return h.repo.ListRecentExecutions(r.Context(), workspaceID, limit)
}

func (h *httpHandlers) edit(w http.ResponseWriter, r *http.Request) {
	info, ok := requestInfo(r)
	if !ok {
		http.Error(w, "extension request context unavailable", http.StatusInternalServerError)
		return
	}
	id := strings.TrimSpace(r.PathValue("id"))
	if id == "" {
		http.Error(w, "Workflow not found", http.StatusNotFound)
		return
	}
	rule, err := h.repo.GetRule(r.Context(), info.WorkspaceID, id)
	if errors.Is(err, ErrRuleNotFound) {
		http.Error(w, "Workflow not found", http.StatusNotFound)
		return
	}
	if err != nil {
		http.Error(w, "could not load workflow", http.StatusInternalServerError)
		return
	}
	body, err := renderEditPage(info.CSRFToken, rule)
	if err != nil {
		log.Printf("renderEditPage error: %v", err)
		http.Error(w, "could not render workflow", http.StatusInternalServerError)
		return
	}
	if err := extension.RenderPage(w, r, extension.Page{
		Title:    "Edit workflow",
		Subtitle: "Update the trigger, condition, or action for this rule.",
		Active:   "workflows",
		Body:     body,
	}); err != nil {
		http.Error(w, "could not render workflow", http.StatusInternalServerError)
		return
	}
}

func (h *httpHandlers) update(w http.ResponseWriter, r *http.Request) {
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
	id := strings.TrimSpace(r.PostFormValue("id"))
	if id == "" {
		redirectWithFlash(w, r, "Workflow not found.")
		return
	}
	input, err := parseUpdateRuleInput(r.PostForm)
	if err != nil {
		redirectWithFlash(w, r, "Could not update workflow: "+err.Error())
		return
	}
	found, err := h.repo.UpdateRule(r.Context(), info.WorkspaceID, id, input)
	if err != nil {
		http.Error(w, "could not update workflow", http.StatusInternalServerError)
		return
	}
	if !found {
		redirectWithFlash(w, r, "Workflow not found.")
		return
	}
	redirectWithFlash(w, r, "Workflow updated.")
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
	input, err := parseRuleInputBase(values)
	if err != nil {
		return RuleInput{}, err
	}
	input.Enabled = true
	if err := ValidateRuleInput(input); err != nil {
		return RuleInput{}, err
	}
	return input, nil
}

func parseUpdateRuleInput(values url.Values) (RuleInput, error) {
	input, err := parseRuleInputBase(values)
	if err != nil {
		return RuleInput{}, err
	}
	if values.Has("enabled_present") || values.Has("enabled") {
		input.Enabled = truthy(values.Get("enabled"))
	} else {
		input.Enabled = true
	}
	if err := ValidateRuleInput(input); err != nil {
		return RuleInput{}, err
	}
	return input, nil
}

func parseRuleInputBase(values url.Values) (RuleInput, error) {
	if values == nil {
		values = url.Values{}
	}
	condition := Condition{
		OnlyWonStage: truthy(values.Get("only_won_stage")) || strings.TrimSpace(values.Get("condition")) == "only_won_stage",
	}
	if raw := strings.TrimSpace(firstNonEmpty(values.Get("amount_gte"), values.Get("condition_amount_gte"))); raw != "" {
		parsed, err := strconv.ParseFloat(raw, 64)
		if err != nil {
			return RuleInput{}, errors.New("amount_gte must be a number")
		}
		condition.AmountGTE = &parsed
	}
	if raw := strings.TrimSpace(firstNonEmpty(values.Get("amount_lte"), values.Get("condition_amount_lte"))); raw != "" {
		parsed, err := strconv.ParseFloat(raw, 64)
		if err != nil {
			return RuleInput{}, errors.New("amount_lte must be a number")
		}
		condition.AmountLTE = &parsed
	}
	if raw, ok := values["stage_name_in"]; ok {
		condition.StageNameIn = parseStageNames(strings.Join(raw, ","))
	} else if raw := values.Get("condition_stage_name_in"); strings.TrimSpace(raw) != "" {
		condition.StageNameIn = parseStageNames(raw)
	}
	condition.PayloadEquals = parsePayloadEquals(values)

	actionType := strings.TrimSpace(values.Get("action_type"))
	config := ActionConfig{}
	switch actionType {
	case ActionAddNote:
		config.Body = strings.TrimSpace(firstNonEmpty(values.Get("body"), values.Get("note_body")))
	case ActionCreateTask:
		config.Title = strings.TrimSpace(firstNonEmpty(values.Get("title"), values.Get("task_title")))
		config.Description = strings.TrimSpace(firstNonEmpty(values.Get("description"), values.Get("task_description")))
		dueDays, err := parseDueDays(values)
		if err != nil {
			return RuleInput{}, err
		}
		config.DueDays = dueDays
	case ActionAddNoteAndTask:
		config.Body = strings.TrimSpace(firstNonEmpty(values.Get("body"), values.Get("note_body")))
		config.Title = strings.TrimSpace(firstNonEmpty(values.Get("title"), values.Get("task_title")))
		config.Description = strings.TrimSpace(firstNonEmpty(values.Get("description"), values.Get("task_description")))
		dueDays, err := parseDueDays(values)
		if err != nil {
			return RuleInput{}, err
		}
		config.DueDays = dueDays
	case ActionScheduledReminder:
		config.Title = strings.TrimSpace(firstNonEmpty(values.Get("title"), values.Get("task_title")))
		config.Description = strings.TrimSpace(firstNonEmpty(values.Get("description"), values.Get("task_description")))
		dueDays, err := parseDueDays(values)
		if err != nil {
			return RuleInput{}, err
		}
		config.DueDays = dueDays
	case ActionScheduledReport:
		config.Body = strings.TrimSpace(firstNonEmpty(values.Get("body"), values.Get("note_body")))
	case ActionScheduledCleanup:
		if raw := strings.TrimSpace(firstNonEmpty(values.Get("idle_days"), values.Get("cleanup_idle_days"))); raw != "" {
			idleDays, err := strconv.Atoi(raw)
			if err != nil {
				return RuleInput{}, errors.New("cleanup idle days must be a whole number")
			}
			config.IdleDays = idleDays
		}
	}
	schedule := strings.TrimSpace(values.Get("schedule"))
	return RuleInput{
		Name:         strings.TrimSpace(values.Get("name")),
		EventName:    strings.TrimSpace(values.Get("event_name")),
		Schedule:     schedule,
		Condition:    condition,
		ActionType:   actionType,
		ActionConfig: config,
	}, nil
}

func parseDueDays(values url.Values) (int, error) {
	dueRaw := strings.TrimSpace(firstNonEmpty(values.Get("due_days"), values.Get("task_due_days")))
	if dueRaw == "" {
		return 0, nil
	}
	dueDays, err := strconv.Atoi(dueRaw)
	if err != nil {
		return 0, errors.New("due days must be a whole number")
	}
	return dueDays, nil
}

func parseStageNames(raw string) []string {
	parts := strings.Split(raw, ",")
	result := make([]string, 0, len(parts))
	for _, part := range parts {
		name := strings.TrimSpace(part)
		if name != "" {
			result = append(result, name)
		}
	}
	if len(result) == 0 {
		return nil
	}
	return result
}

func parsePayloadEquals(values url.Values) map[string]string {
	keys := values["payload_field"]
	vals := values["payload_value"]
	if len(keys) == 0 {
		if key := strings.TrimSpace(values.Get("payload_key")); key != "" {
			keys = []string{key}
			vals = []string{values.Get("payload_value")}
		}
	}
	if len(keys) == 0 {
		return nil
	}
	result := make(map[string]string)
	for index, rawKey := range keys {
		key := strings.TrimSpace(rawKey)
		if key == "" {
			continue
		}
		value := ""
		if index < len(vals) {
			value = strings.TrimSpace(vals[index])
		}
		result[key] = value
	}
	if len(result) == 0 {
		return nil
	}
	return result
}

func formatNumberPtr(value *float64) string {
	if value == nil {
		return ""
	}
	return fmt.Sprintf("%g", *value)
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

func (h *httpHandlers) replayExecution(w http.ResponseWriter, r *http.Request) {
	info, ok := requestInfo(r)
	if !ok {
		http.Error(w, "extension request context unavailable", http.StatusInternalServerError)
		return
	}
	if err := r.ParseForm(); err != nil {
		http.Error(w, "invalid form", http.StatusBadRequest)
		return
	}
	if !validCSRF(r, info) {
		http.Error(w, "invalid csrf token", http.StatusForbidden)
		return
	}
	idStr := strings.TrimSpace(r.PathValue("id"))
	if idStr == "" {
		idStr = strings.TrimSpace(r.FormValue("id"))
	}
	execID, err := strconv.ParseInt(idStr, 10, 64)
	if err != nil || execID <= 0 {
		http.Error(w, "invalid execution id", http.StatusBadRequest)
		return
	}
	execRec, err := h.repo.GetExecution(r.Context(), info.WorkspaceID, execID)
	if err != nil {
		http.Error(w, "execution not found", http.StatusNotFound)
		return
	}
	rule, err := h.repo.GetRule(r.Context(), info.WorkspaceID, execRec.RuleID)
	if err != nil {
		http.Error(w, "rule not found for execution", http.StatusNotFound)
		return
	}
	payload := map[string]any{}
	if m, ok := execRec.InputPayload["event"].(map[string]any); ok {
		payload = m
	}
	event := extension.Event{ID: execRec.EventID, WorkspaceID: info.WorkspaceID, ActorID: info.UserID, Name: execRec.EventName, Payload: payload, OccurredAt: h.now()}
	if err := executeRuleSafely(r.Context(), h.repo, h.records, h.now, rule, event); err != nil {
		_ = h.repo.RecordExecution(r.Context(), Execution{WorkspaceID: info.WorkspaceID, RuleID: rule.ID, EventID: execRec.EventID, EventName: execRec.EventName, Status: StatusError, ErrorMessage: "replay: " + err.Error(), InputPayload: execRec.InputPayload, OutputPayload: execRec.OutputPayload, Attempt: execRec.Attempt + 1})
		redirectWithFlash(w, r, "Replay failed: "+err.Error())
		return
	}
	_ = h.repo.RecordExecution(r.Context(), Execution{WorkspaceID: info.WorkspaceID, RuleID: rule.ID, EventID: execRec.EventID, EventName: execRec.EventName, Status: StatusSuccess, ErrorMessage: "replayed", InputPayload: execRec.InputPayload, OutputPayload: execRec.OutputPayload, Attempt: execRec.Attempt + 1})
	redirectWithFlash(w, r, "Execution replayed.")
}
