package workflows

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"strings"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

const (
	ExtensionID = "workflows"

	ActionAddNote    = "add_note"
	ActionCreateTask = "create_task"

	EventStageChanged = "opportunity.stage_changed"

	StatusSuccess = "success"
	StatusSkipped = "skipped"
	StatusError   = "error"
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

// Condition narrows when a matching event runs a rule.
type Condition struct {
	OnlyWonStage  bool              `json:"only_won_stage,omitempty"`
	PayloadEquals map[string]string `json:"payload_equals,omitempty"`
}

// ActionConfig holds the validated configuration for a rule action.
type ActionConfig struct {
	Body        string `json:"body,omitempty"`
	Title       string `json:"title,omitempty"`
	Description string `json:"description,omitempty"`
	DueDays     int    `json:"due_days,omitempty"`
}

// Rule is one workspace-scoped workflow automation.
type Rule struct {
	ID           string
	WorkspaceID  string
	Name         string
	EventName    string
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
	Condition    Condition
	ActionType   string
	ActionConfig ActionConfig
	Enabled      bool
}

// Execution is one rule run for one event.
type Execution struct {
	ID           int64
	WorkspaceID  string
	RuleID       string
	RuleName     string
	EventID      int64
	EventName    string
	Status       string
	ErrorMessage string
	CreatedAt    time.Time
	UpdatedAt    time.Time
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
	for key, expected := range condition.PayloadEquals {
		if strings.TrimSpace(key) == "" {
			return errors.New("condition payload field name is required")
		}
		if len(expected) > 500 {
			return errors.New("condition payload value is too long")
		}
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

// ValidateRuleInput validates a rule before creation and before every run.
func ValidateRuleInput(input RuleInput) error {
	name := strings.TrimSpace(input.Name)
	if name == "" {
		return errors.New("name is required")
	}
	if len([]rune(name)) > 200 {
		return errors.New("name must be 200 characters or fewer")
	}
	if !validEvents[input.EventName] {
		return fmt.Errorf("unsupported trigger %q", input.EventName)
	}
	if err := ValidateCondition(input.Condition); err != nil {
		return err
	}
	switch input.ActionType {
	case ActionAddNote:
		body := strings.TrimSpace(input.ActionConfig.Body)
		if body == "" {
			return errors.New("note body is required for add_note")
		}
		if len([]rune(body)) > 10000 {
			return errors.New("note body must be 10000 characters or fewer")
		}
	case ActionCreateTask:
		title := strings.TrimSpace(input.ActionConfig.Title)
		if title == "" {
			return errors.New("task title is required for create_task")
		}
		if len([]rune(title)) > 200 {
			return errors.New("task title must be 200 characters or fewer")
		}
		if len([]rune(input.ActionConfig.Description)) > 5000 {
			return errors.New("task description must be 5000 characters or fewer")
		}
		if input.ActionConfig.DueDays < 0 || input.ActionConfig.DueDays > 3650 {
			return errors.New("task due days must be between 0 and 3650")
		}
	default:
		return fmt.Errorf("unsupported action type %q", input.ActionType)
	}
	return nil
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
	if rule.Condition.OnlyWonStage {
		won, ok := event.Payload["is_won"].(bool)
		if !ok || !won {
			return false
		}
	}
	for key, expected := range rule.Condition.PayloadEquals {
		value, exists := event.Payload[key]
		if !exists {
			return false
		}
		if fmt.Sprint(value) != expected {
			return false
		}
	}
	return true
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
	parts := make([]string, 0, 1+len(condition.PayloadEquals))
	if condition.OnlyWonStage {
		parts = append(parts, "Only when won")
	}
	for key, value := range condition.PayloadEquals {
		parts = append(parts, fmt.Sprintf("%s = %s", key, value))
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
