package workflows

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"math"
	"regexp"
	"sort"
	"strconv"
	"strings"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

const (
	ExtensionID = "workflows"

	ActionAddNote        = "add_note"
	ActionCreateTask     = "create_task"
	ActionAddNoteAndTask = "add_note_and_task"
	ActionWebhook        = "webhook"
	ActionTransform      = "transform"

	ActionScheduledReminder = "scheduled_reminder"
	ActionScheduledReport   = "scheduled_report"
	ActionScheduledCleanup  = "scheduled_cleanup"

	EventStageChanged = "opportunity.stage_changed"

	StatusSuccess = "success"
	StatusSkipped = "skipped"
	StatusError   = "error"
	StatusPending = "pending"
)

var eventOptions = []EventOption{
	{Value: "opportunity.created", Label: "Opportunity created"},
	{Value: "opportunity.updated", Label: "Opportunity updated"},
	{Value: "opportunity.stage_changed", Label: "Opportunity stage changed"},
	{Value: "opportunity.archived", Label: "Opportunity archived"},
	{Value: "company.created", Label: "Company created"},
	{Value: "company.updated", Label: "Company updated"},
	{Value: "company.archived", Label: "Company archived"},
	{Value: "person.created", Label: "Person created"},
	{Value: "person.updated", Label: "Person updated"},
	{Value: "person.archived", Label: "Person archived"},
	{Value: "task.created", Label: "Task created"},
	{Value: "task.completed", Label: "Task completed"},
	{Value: "task.reopened", Label: "Task reopened"},
	{Value: "task.deleted", Label: "Task deleted"},
	{Value: "note.added", Label: "Note added"},
}

var validEvents = func() map[string]bool {
	result := make(map[string]bool, len(eventOptions))
	for _, option := range eventOptions {
		result[option.Value] = true
	}
	return result
}()

var eventLabels = func() map[string]string {
	result := make(map[string]string, len(eventOptions))
	for _, option := range eventOptions {
		result[option.Value] = option.Label
	}
	return result
}()

// EventOption is one selectable trigger in the rule form.
type EventOption struct {
	Value string
	Label string
}

// ActionOption is one selectable action in the rule form.
type ActionOption struct {
	Value string
	Label string
}

func scheduledActionOptions() []ActionOption {
	return []ActionOption{
		{Value: ActionScheduledReminder, Label: "Create a reminder task"},
		{Value: ActionScheduledReport, Label: "Create a report note"},
		{Value: ActionScheduledCleanup, Label: "Archive idle records"},
	}
}

var actionOptions = []ActionOption{
	{Value: ActionAddNote, Label: "Add a note to the record"},
	{Value: ActionCreateTask, Label: "Create a follow-up task"},
	{Value: ActionAddNoteAndTask, Label: "Add a note and create a task"},
	{Value: ActionWebhook, Label: "Call a webhook"},
	{Value: ActionTransform, Label: "Run a payload transform (JSON template)"},
	{Value: ActionScheduledReminder, Label: "Create a reminder task (scheduled)"},
	{Value: ActionScheduledReport, Label: "Create a report note (scheduled)"},
	{Value: ActionScheduledCleanup, Label: "Archive idle records (scheduled)"},
}

func actionOptionsForEvent(eventName string) []ActionOption {
	if isScheduledEvent(eventName) {
		return scheduledActionOptions()
	}
	out := make([]ActionOption, 0, len(actionOptions))
	for _, opt := range actionOptions {
		switch opt.Value {
		case ActionScheduledReminder, ActionScheduledReport, ActionScheduledCleanup:
			continue
		default:
			out = append(out, opt)
		}
	}
	return out
}

// Condition narrows when a matching event runs a rule.
// Top-level scalar fields are ANDed. If AnyOf is non-empty, at least one
// sub-condition in AnyOf must also match.
type Condition struct {
	OnlyWonStage     bool              `json:"only_won_stage,omitempty"`
	PayloadEquals    map[string]string `json:"payload_equals,omitempty"`
	PayloadNotEquals map[string]string `json:"payload_not_equals,omitempty"`
	PayloadContains  map[string]string `json:"payload_contains,omitempty"`
	AmountGTE        *float64          `json:"amount_gte,omitempty"`
	AmountLTE        *float64          `json:"amount_lte,omitempty"`
	StageNameIn      []string          `json:"stage_name_in,omitempty"`
	AnyOf            []Condition       `json:"any_of,omitempty"`
}

// UnmarshalJSON decodes condition JSON strictly while accepting both string and
// boolean values in payload_equals (booleans are stored as "true"/"false").
func (c *Condition) UnmarshalJSON(data []byte) error {
	type rawCondition struct {
		OnlyWonStage     bool                       `json:"only_won_stage,omitempty"`
		PayloadEquals    map[string]json.RawMessage `json:"payload_equals,omitempty"`
		PayloadNotEquals map[string]json.RawMessage `json:"payload_not_equals,omitempty"`
		PayloadContains  map[string]json.RawMessage `json:"payload_contains,omitempty"`
		AmountGTE        *float64                   `json:"amount_gte,omitempty"`
		AmountLTE        *float64                   `json:"amount_lte,omitempty"`
		StageNameIn      []string                   `json:"stage_name_in,omitempty"`
		AnyOf            []Condition                `json:"any_of,omitempty"`
	}
	var raw rawCondition
	if err := decodeStrictJSON(data, &raw); err != nil {
		return err
	}
	decoded := Condition{
		OnlyWonStage: raw.OnlyWonStage,
		AmountGTE:    raw.AmountGTE,
		AmountLTE:    raw.AmountLTE,
		StageNameIn:  raw.StageNameIn,
		AnyOf:        raw.AnyOf,
	}
	parseMap := func(dst *map[string]string, src map[string]json.RawMessage, label string) error {
		if src == nil {
			return nil
		}
		m := make(map[string]string, len(src))
		for key, value := range src {
			var stringValue string
			if err := json.Unmarshal(value, &stringValue); err == nil {
				m[key] = stringValue
				continue
			}
			var boolValue bool
			if err := json.Unmarshal(value, &boolValue); err == nil {
				m[key] = strconv.FormatBool(boolValue)
				continue
			}
			return fmt.Errorf("%s value for %q must be a string or boolean", label, key)
		}
		*dst = m
		return nil
	}
	if err := parseMap(&decoded.PayloadEquals, raw.PayloadEquals, "condition payload"); err != nil {
		return err
	}
	if err := parseMap(&decoded.PayloadNotEquals, raw.PayloadNotEquals, "condition payload_not_equals"); err != nil {
		return err
	}
	if err := parseMap(&decoded.PayloadContains, raw.PayloadContains, "condition payload_contains"); err != nil {
		return err
	}
	*c = decoded
	return nil
}

// ActionConfig holds the validated configuration for a rule action.
type ActionConfig struct {
	Body        string            `json:"body,omitempty"`
	Title       string            `json:"title,omitempty"`
	Description string            `json:"description,omitempty"`
	DueDays     int               `json:"due_days,omitempty"`
	IdleDays    int               `json:"idle_days,omitempty"`
	URL         string            `json:"url,omitempty"`
	Method      string            `json:"method,omitempty"`
	Headers     map[string]string `json:"headers,omitempty"`
	Secret      string            `json:"secret,omitempty"`
	ClearSecret bool              `json:"clear_secret,omitempty"`
}

// Rule is one workspace-scoped workflow automation.
type Rule struct {
	ID           string
	WorkspaceID  string
	Name         string
	EventName    string
	Schedule     string
	Condition    Condition
	ActionType   string
	ActionConfig ActionConfig
	Enabled      bool
	CreatedAt    time.Time
	UpdatedAt    time.Time
}

// RuleInput is the validated user input used to create a rule.
type RuleInput struct {
	Name         string
	EventName    string
	Schedule     string
	Condition    Condition
	ActionType   string
	ActionConfig ActionConfig
	Enabled      bool
}

// Execution is one rule run for one event.
type Execution struct {
	ID            int64
	WorkspaceID   string
	RuleID        string
	RuleName      string
	EventID       int64
	EventName     string
	Status        string
	Attempt       int
	DurationMs    int
	ErrorMessage  string
	InputPayload  map[string]any
	OutputPayload map[string]any
	CreatedAt     time.Time
	UpdatedAt     time.Time
}

// ParseCondition decodes a stored condition JSON object.
func ParseCondition(raw []byte) (Condition, error) {
	trimmed := bytes.TrimSpace(raw)
	if len(trimmed) == 0 {
		return Condition{}, nil
	}
	if string(trimmed) == "null" {
		return Condition{}, errors.New("invalid condition: expected a JSON object")
	}
	var condition Condition
	if err := decodeStrictJSON(trimmed, &condition); err != nil {
		return Condition{}, fmt.Errorf("invalid condition: %w", err)
	}
	if err := ValidateCondition(condition); err != nil {
		return Condition{}, err
	}
	return condition, nil
}

// ValidateCondition checks a condition value.
func ValidateCondition(condition Condition) error {
	return validateCondition(condition, 0)
}

func validateCondition(condition Condition, depth int) error {
	if depth > 3 { return errors.New("condition nesting is too deep") }
	checkMap := func(m map[string]string, name string) error {
		for key, expected := range m {
			if strings.TrimSpace(key) == "" { return errors.New("condition payload field name is required") }
			if len(key) > 200 { return errors.New("condition payload field name is too long") }
			if len(expected) > 500 { return errors.New("condition payload value is too long") }
		}
		if len(m) > 50 { return fmt.Errorf("%s allows at most 50 keys", name) }
		return nil
	}
	if err := checkMap(condition.PayloadEquals, "payload_equals"); err != nil { return err }
	if err := checkMap(condition.PayloadNotEquals, "payload_not_equals"); err != nil { return err }
	if err := checkMap(condition.PayloadContains, "payload_contains"); err != nil { return err }
	if condition.AmountGTE != nil {
		if math.IsNaN(*condition.AmountGTE) || math.IsInf(*condition.AmountGTE, 0) { return errors.New("amount_gte must be a finite number") }
		if *condition.AmountGTE < 0 { return errors.New("amount_gte must not be negative") }
	}
	if condition.AmountLTE != nil {
		if math.IsNaN(*condition.AmountLTE) || math.IsInf(*condition.AmountLTE, 0) { return errors.New("amount_lte must be a finite number") }
		if *condition.AmountLTE < 0 { return errors.New("amount_lte must not be negative") }
	}
	if condition.AmountGTE != nil && condition.AmountLTE != nil && *condition.AmountGTE > *condition.AmountLTE { return errors.New("amount_gte must not exceed amount_lte") }
	if len(condition.StageNameIn) > 50 { return errors.New("stage_name_in allows at most 50 stage names") }
	for _, stage := range condition.StageNameIn {
		trimmed := strings.TrimSpace(stage)
		if trimmed == "" { return errors.New("stage_name_in entries must not be empty") }
		if len([]rune(trimmed)) > 200 { return errors.New("stage_name_in entries must be 200 characters or fewer") }
	}
	if len(condition.AnyOf) > 20 { return errors.New("any_of allows at most 20 conditions") }
	for i := range condition.AnyOf {
		if err := validateCondition(condition.AnyOf[i], depth+1); err != nil { return fmt.Errorf("any_of[%d]: %w", i, err) }
	}
	return nil
}

// ParseActionConfig decodes a stored action_config JSON object.
func ParseActionConfig(raw []byte, actionType string) (ActionConfig, error) {
	trimmed := bytes.TrimSpace(raw)
	if len(trimmed) == 0 {
		return ActionConfig{}, nil
	}
	if string(trimmed) == "null" {
		return ActionConfig{}, errors.New("invalid action configuration: expected a JSON object")
	}
	var config ActionConfig
	if err := decodeStrictJSON(trimmed, &config); err != nil {
		return ActionConfig{}, fmt.Errorf("invalid action configuration: %w", err)
	}
	return config, nil
}

func decodeStrictJSON(raw []byte, target any) error {
	decoder := json.NewDecoder(bytes.NewReader(raw))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(target); err != nil {
		return err
	}
	var extra any
	err := decoder.Decode(&extra)
	if errors.Is(err, io.EOF) {
		return nil
	}
	if err != nil {
		return fmt.Errorf("unexpected trailing JSON: %w", err)
	}
	return errors.New("unexpected trailing JSON")
}

func validateNoteConfig(config ActionConfig) error {
	body := strings.TrimSpace(config.Body)
	if body == "" {
		return errors.New("note body is required")
	}
	if len([]rune(body)) > 10000 {
		return errors.New("note body must be 10000 characters or fewer")
	}
	return nil
}

func validateCleanupConfig(config ActionConfig) error {
	if config.IdleDays < 0 || config.IdleDays > 3650 {
		return errors.New("cleanup idle days must be between 0 and 3650")
	}
	return nil
}

func validateWebhookConfig(config ActionConfig) error {
	u := strings.TrimSpace(config.URL)
	if u == "" {
		return errors.New("webhook url is required")
	}
	if err := validateWebhookURL(u); err != nil {
		return err
	}
	method := strings.ToUpper(strings.TrimSpace(config.Method))
	if method == "" { method = "POST" }
	switch method {
	case "POST","PUT","PATCH":
	default:
		return errors.New("webhook method must be POST, PUT, or PATCH")
	}
	for k, v := range config.Headers {
		name := strings.TrimSpace(k)
		if name == "" || len(name) > 200 { return errors.New("invalid webhook header name") }
		lower := strings.ToLower(name)
		if lower == "host" || strings.ContainsAny(name, "\r\n:") || strings.ContainsAny(v, "\r\n") {
			return fmt.Errorf("webhook header %q is not allowed", name)
		}
		if len(v) > 2000 { return errors.New("webhook header value is too long") }
	}
	if len(config.Secret) > 4096 { return errors.New("webhook secret is too long") }
	return nil
}

func validateTransformConfig(config ActionConfig) error {
	if strings.TrimSpace(config.Body) == "" { return errors.New("transform body is required") }
	return nil
}

func validateWebhookURL(raw string) error {
	u, err := urlParse(raw)
	if err != nil { return errors.New("invalid webhook url") }
	if u.Scheme != "http" && u.Scheme != "https" { return errors.New("webhook url must use http or https") }
	host := strings.ToLower(u.Hostname())
	if host == "" { return errors.New("webhook host is not allowed") }
	if allowPrivateWebhookHosts {
		return nil
	}
	if host == "localhost" || strings.HasSuffix(host, ".local") { return errors.New("webhook host is not allowed") }
	if ip := parseIP(host); ip != nil {
		if ip.IsLoopback() || ip.IsPrivate() || ip.IsLinkLocalUnicast() || ip.IsLinkLocalMulticast() || ip.IsMulticast() || ip.IsUnspecified() { return errors.New("webhook host is not allowed") }
	}
	return nil
}


func validateTaskConfig(config ActionConfig) error {
	title := strings.TrimSpace(config.Title)
	if title == "" {
		return errors.New("task title is required")
	}
	if len([]rune(title)) > 200 {
		return errors.New("task title must be 200 characters or fewer")
	}
	if len([]rune(config.Description)) > 5000 {
		return errors.New("task description must be 5000 characters or fewer")
	}
	if config.DueDays < 0 || config.DueDays > 3650 {
		return errors.New("task due days must be between 0 and 3650")
	}
	return nil
}

// ValidateRuleInput validates a rule before creation and before every run.
func ValidateRuleInput(input RuleInput) error {
	name := strings.TrimSpace(input.Name)
	if name == "" {
		return errors.New("name is required")
	}
	if len([]rune(name)) > 200 {
		return errors.New("name must be 200 characters or fewer")
	}
	schedule := strings.TrimSpace(input.Schedule)
	if schedule != "" {
		if err := ValidateCron(schedule); err != nil {
			return fmt.Errorf("invalid schedule: %w", err)
		}
		switch input.ActionType {
		case ActionScheduledReminder, ActionScheduledReport, ActionScheduledCleanup:
		default:
			return fmt.Errorf("scheduled rule requires a scheduled action type, got %q", input.ActionType)
		}
		if strings.TrimSpace(input.EventName) != "" {
			return fmt.Errorf("scheduled rule must not have an event trigger")
		}
	} else if !validEvents[input.EventName] {
		return fmt.Errorf("unsupported trigger %q", input.EventName)
	}
	if err := ValidateCondition(input.Condition); err != nil {
		return err
	}
	switch input.ActionType {
	case ActionAddNote:
		return validateNoteConfig(input.ActionConfig)
	case ActionCreateTask:
		return validateTaskConfig(input.ActionConfig)
	case ActionAddNoteAndTask:
		if err := validateNoteConfig(input.ActionConfig); err != nil {
			return err
		}
		return validateTaskConfig(input.ActionConfig)
	case ActionWebhook:
			return validateWebhookConfig(input.ActionConfig)
		case ActionTransform:
			return validateTransformConfig(input.ActionConfig)
		case ActionScheduledReminder:
		return validateTaskConfig(input.ActionConfig)
	case ActionScheduledReport:
		return validateNoteConfig(input.ActionConfig)
	case ActionScheduledCleanup:
		return validateCleanupConfig(input.ActionConfig)
	default:
		return fmt.Errorf("unsupported action type %q", input.ActionType)
	}
}

// Matches reports whether an enabled rule applies to an event.
func Matches(rule Rule, event extension.Event) bool {
	if !rule.Enabled {
		return false
	}
	if rule.WorkspaceID != "" && event.WorkspaceID != "" && rule.WorkspaceID != event.WorkspaceID {
		return false
	}
	if rule.EventName != event.Name {
		return false
	}
	c := rule.Condition
	if c.OnlyWonStage {
		won, ok := event.Payload["is_won"].(bool)
		if !ok || !won {
			return false
		}
	}
	for key, expected := range c.PayloadEquals {
		value, exists := event.Payload[key]
		if !exists || fmt.Sprint(value) != expected {
			return false
		}
	}
	for key, forbidden := range c.PayloadNotEquals {
		value, exists := event.Payload[key]
		if exists && fmt.Sprint(value) == forbidden {
			return false
		}
	}
	for key, needle := range c.PayloadContains {
		value, exists := event.Payload[key]
		if !exists || !strings.Contains(strings.ToLower(fmt.Sprint(value)), strings.ToLower(needle)) {
			return false
		}
	}
	if c.AmountGTE != nil || c.AmountLTE != nil {
		amount, ok := payloadNumber(event.Payload, "amount")
		if !ok {
			return false
		}
		if c.AmountGTE != nil && amount < *c.AmountGTE {
			return false
		}
		if c.AmountLTE != nil && amount > *c.AmountLTE {
			return false
		}
	}
	if len(c.StageNameIn) > 0 {
		stageName, _ := event.Payload["to_stage_name"].(string)
		stageName = strings.TrimSpace(stageName)
		if stageName == "" {
			return false
		}
		matched := false
		for _, candidate := range c.StageNameIn {
			if strings.EqualFold(strings.TrimSpace(candidate), stageName) {
				matched = true
				break
			}
		}
		if !matched {
			return false
		}
	}
	if len(c.AnyOf) > 0 {
		anyMatched := false
		for i := range c.AnyOf {
			if conditionMatches(c.AnyOf[i], event) { anyMatched = true; break }
		}
		if !anyMatched { return false }
	}
	return true
}

func conditionMatches(c Condition, event extension.Event) bool {
	// evaluate condition fields only (no enabled/workspace/event-name gate)
	rule := Rule{Enabled: true, EventName: event.Name, Condition: c}
	// avoid recursion on AnyOf nesting beyond validation by reusing logic
	if c.OnlyWonStage {
		won, ok := event.Payload["is_won"].(bool)
		if !ok || !won { return false }
	}
	for key, expected := range c.PayloadEquals {
		value, exists := event.Payload[key]
		if !exists || fmt.Sprint(value) != expected { return false }
	}
	for key, forbidden := range c.PayloadNotEquals {
		value, exists := event.Payload[key]
		if exists && fmt.Sprint(value) == forbidden { return false }
	}
	for key, needle := range c.PayloadContains {
		value, exists := event.Payload[key]
		if !exists || !strings.Contains(strings.ToLower(fmt.Sprint(value)), strings.ToLower(needle)) { return false }
	}
	if c.AmountGTE != nil || c.AmountLTE != nil {
		amount, ok := payloadNumber(event.Payload, "amount")
		if !ok { return false }
		if c.AmountGTE != nil && amount < *c.AmountGTE { return false }
		if c.AmountLTE != nil && amount > *c.AmountLTE { return false }
	}
	if len(c.StageNameIn) > 0 {
		stageName, _ := event.Payload["to_stage_name"].(string)
		stageName = strings.TrimSpace(stageName)
		matched := false
		for _, candidate := range c.StageNameIn {
			if strings.EqualFold(strings.TrimSpace(candidate), stageName) { matched = true; break }
		}
		if !matched { return false }
	}
	if len(c.AnyOf) > 0 {
		anyMatched := false
		for i := range c.AnyOf { if conditionMatches(c.AnyOf[i], event) { anyMatched = true; break } }
		if !anyMatched { return false }
	}
	_ = rule
	return true
}

func payloadNumber(payload map[string]any, key string) (float64, bool) {
	value, exists := payload[key]
	if !exists || value == nil {
		return 0, false
	}
	switch typed := value.(type) {
	case float64:
		return typed, true
	case float32:
		return float64(typed), true
	case int:
		return float64(typed), true
	case int32:
		return float64(typed), true
	case int64:
		return float64(typed), true
	case json.Number:
		parsed, err := typed.Float64()
		if err != nil {
			return 0, false
		}
		return parsed, true
	case string:
		parsed, err := strconv.ParseFloat(strings.TrimSpace(typed), 64)
		if err != nil {
			return 0, false
		}
		return parsed, true
	default:
		return 0, false
	}
}

var placeholderPattern = regexp.MustCompile(`\{\{\s*([a-zA-Z_]+)\s*\}\}`)

// InterpolateTemplate replaces supported placeholders in action text using the
// triggering event. Unknown placeholders are left untouched.
func InterpolateTemplate(text string, event extension.Event) string {
	if !strings.Contains(text, "{{") {
		return text
	}
	return placeholderPattern.ReplaceAllStringFunc(text, func(match string) string {
		parts := placeholderPattern.FindStringSubmatch(match)
		if len(parts) != 2 {
			return match
		}
		switch parts[1] {
		case "event_name":
			return event.Name
		case "record_title":
			return payloadFirstString(event.Payload, "record_title", "name", "title")
		case "stage_name":
			return payloadFirstString(event.Payload, "to_stage_name", "stage_name", "from_stage_name")
		default:
			return match
		}
	})
}

func payloadFirstString(payload map[string]any, keys ...string) string {
	for _, key := range keys {
		if value, ok := payload[key].(string); ok && strings.TrimSpace(value) != "" {
			return strings.TrimSpace(value)
		}
	}
	return ""
}

// ResolveTarget maps an event to the core record its action should target.
func ResolveTarget(event extension.Event) (extension.RecordKind, string, bool) {
	switch strings.ToLower(strings.TrimSpace(event.EntityType)) {
	case string(extension.RecordCompany):
		if event.EntityID != "" {
			return extension.RecordCompany, event.EntityID, true
		}
	case string(extension.RecordPerson):
		if event.EntityID != "" {
			return extension.RecordPerson, event.EntityID, true
		}
	case string(extension.RecordOpportunity):
		if event.EntityID != "" {
			return extension.RecordOpportunity, event.EntityID, true
		}
	}
	if event.Payload == nil {
		return "", "", false
	}
	if relationType, _ := event.Payload["relation_type"].(string); relationType != "" {
		if relationID, _ := event.Payload["relation_id"].(string); relationID != "" {
			if kind, ok := recordKind(relationType); ok {
				return kind, relationID, true
			}
		}
	}
	for _, candidate := range []struct {
		key  string
		kind extension.RecordKind
	}{
		{"opportunity_id", extension.RecordOpportunity},
		{"company_id", extension.RecordCompany},
		{"person_id", extension.RecordPerson},
	} {
		if id, _ := event.Payload[candidate.key].(string); id != "" {
			return candidate.kind, id, true
		}
	}
	return "", "", false
}

func recordKind(value string) (extension.RecordKind, bool) {
	switch strings.ToLower(strings.TrimSpace(value)) {
	case string(extension.RecordCompany):
		return extension.RecordCompany, true
	case string(extension.RecordPerson):
		return extension.RecordPerson, true
	case string(extension.RecordOpportunity):
		return extension.RecordOpportunity, true
	default:
		return "", false
	}
}

// DescribeCondition returns a short human-readable condition summary.
func DescribeCondition(condition Condition) string {
	parts := make([]string, 0, 4+len(condition.PayloadEquals))
	if condition.OnlyWonStage {
		parts = append(parts, "Only when won")
	}
	if condition.AmountGTE != nil {
		parts = append(parts, fmt.Sprintf("amount >= %g", *condition.AmountGTE))
	}
	if condition.AmountLTE != nil {
		parts = append(parts, fmt.Sprintf("amount <= %g", *condition.AmountLTE))
	}
	if len(condition.StageNameIn) > 0 {
		parts = append(parts, "stage in "+strings.Join(condition.StageNameIn, ", "))
	}
	keys := make([]string, 0, len(condition.PayloadEquals))
	for key := range condition.PayloadEquals {
		keys = append(keys, key)
	}
	sort.Strings(keys)
	for _, key := range keys {
		parts = append(parts, fmt.Sprintf("%s = %s", key, condition.PayloadEquals[key]))
	}
	if len(parts) == 0 {
		return "Every event"
	}
	return strings.Join(parts, ", ")
}

// DescribeAction returns a short human-readable action summary.
func DescribeAction(rule Rule) string {
	switch rule.ActionType {
	case ActionAddNote:
		return "Add note: " + strings.TrimSpace(rule.ActionConfig.Body)
	case ActionCreateTask:
		return fmt.Sprintf("Create task: %s (due in %d day(s))", strings.TrimSpace(rule.ActionConfig.Title), rule.ActionConfig.DueDays)
	case ActionAddNoteAndTask:
		return fmt.Sprintf("Add note + task: %s (due in %d day(s))", strings.TrimSpace(rule.ActionConfig.Title), rule.ActionConfig.DueDays)
	case ActionScheduledReminder:
		return fmt.Sprintf("Scheduled reminder: %s (due in %d day(s))", strings.TrimSpace(rule.ActionConfig.Title), rule.ActionConfig.DueDays)
	case ActionScheduledReport:
		return "Scheduled report: " + strings.TrimSpace(rule.ActionConfig.Body)
	case ActionScheduledCleanup:
		idleDays := rule.ActionConfig.IdleDays
		if idleDays <= 0 {
			idleDays = defaultCleanupIdleDays
		}
		return fmt.Sprintf("Scheduled cleanup: archive records idle %d day(s)", idleDays)
	default:
		return rule.ActionType
	}
}

// labelForEvent returns the display label for a trigger.
func labelForEvent(eventName string) string {
	if label, ok := eventLabels[eventName]; ok {
		return label
	}
	return eventName
}


func isScheduledEvent(name string) bool {
	return strings.TrimSpace(name) == "" || name == scheduledExecutionEventName
}
