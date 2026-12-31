package workflows

import (
	"encoding/json"
	"net/url"
	"strings"
	"testing"

	"github.com/driver005/manja/pkg/extension"
)

func TestValidateRuleInput(t *testing.T) {
	validNote := RuleInput{
		Name: "Won follow-up", EventName: EventStageChanged,
		Condition:  Condition{OnlyWonStage: true},
		ActionType: ActionAddNote, ActionConfig: ActionConfig{Body: "Send onboarding."},
		Enabled: true,
	}
	if err := ValidateRuleInput(validNote); err != nil {
		t.Fatalf("valid note rule rejected: %v", err)
	}
	validTask := RuleInput{
		Name: "Task follow-up", EventName: "opportunity.created",
		ActionType: ActionCreateTask,
		ActionConfig: ActionConfig{
			Title: "Call customer", Description: "Intro call", DueDays: 3,
		},
		Enabled: true,
	}
	if err := ValidateRuleInput(validTask); err != nil {
		t.Fatalf("valid task rule rejected: %v", err)
	}

	cases := []struct {
		name  string
		input RuleInput
		want  string
	}{
		{"missing name", RuleInput{EventName: "opportunity.created", ActionType: ActionAddNote, ActionConfig: ActionConfig{Body: "x"}}, "name is required"},
		{"bad event", RuleInput{Name: "x", EventName: "opportunity.exploded", ActionType: ActionAddNote, ActionConfig: ActionConfig{Body: "x"}}, "unsupported trigger"},
		{"bad action", RuleInput{Name: "x", EventName: "opportunity.created", ActionType: "send_email"}, "unsupported action"},
		{"missing body", RuleInput{Name: "x", EventName: "opportunity.created", ActionType: ActionAddNote}, "note body is required"},
		{"missing title", RuleInput{Name: "x", EventName: "opportunity.created", ActionType: ActionCreateTask}, "task title is required"},
		{"negative due", RuleInput{Name: "x", EventName: "opportunity.created", ActionType: ActionCreateTask, ActionConfig: ActionConfig{Title: "x", DueDays: -1}}, "due days"},
		{"bad payload condition", RuleInput{Name: "x", EventName: "opportunity.created", ActionType: ActionAddNote, ActionConfig: ActionConfig{Body: "x"}, Condition: Condition{PayloadEquals: map[string]string{" ": "x"}}}, "payload field name"},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			err := ValidateRuleInput(tc.input)
			if err == nil || !strings.Contains(err.Error(), tc.want) {
				t.Fatalf("ValidateRuleInput() = %v, want substring %q", err, tc.want)
			}
		})
	}
}

func TestMatches(t *testing.T) {
	event := extension.Event{
		Name: "opportunity.stage_changed", WorkspaceID: "ws-1",
		Payload: map[string]any{"is_won": true, "to_stage_name": "Won"},
	}
	base := Rule{
		WorkspaceID: "ws-1", EventName: "opportunity.stage_changed",
		ActionType: ActionAddNote, ActionConfig: ActionConfig{Body: "note"}, Enabled: true,
	}
	if !Matches(base, event) {
		t.Fatal("matching enabled rule did not match")
	}
	disabled := base
	disabled.Enabled = false
	if Matches(disabled, event) {
		t.Fatal("disabled rule matched")
	}
	wrongWorkspace := base
	wrongWorkspace.WorkspaceID = "ws-2"
	if Matches(wrongWorkspace, event) {
		t.Fatal("cross-workspace rule matched")
	}
	onlyWon := base
	onlyWon.Condition.OnlyWonStage = true
	if !Matches(onlyWon, event) {
		t.Fatal("only_won_stage did not match won event")
	}
	lost := event
	lost.Payload = map[string]any{"is_won": false}
	if Matches(onlyWon, lost) {
		t.Fatal("only_won_stage matched non-won event")
	}
	payloadEquals := base
	payloadEquals.Condition.PayloadEquals = map[string]string{"to_stage_name": "Won"}
	if !Matches(payloadEquals, event) {
		t.Fatal("payload_equals did not match")
	}
	payloadEquals.Condition.PayloadEquals["to_stage_name"] = "Lost"
	if Matches(payloadEquals, event) {
		t.Fatal("payload_equals matched wrong value")
	}
}

func TestResolveTarget(t *testing.T) {
	cases := []struct {
		name   string
		event  extension.Event
		kind   extension.RecordKind
		id     string
		wantOK bool
	}{
		{"opportunity entity", extension.Event{EntityType: "opportunity", EntityID: "opp-1"}, extension.RecordOpportunity, "opp-1", true},
		{"company entity", extension.Event{EntityType: "company", EntityID: "co-1"}, extension.RecordCompany, "co-1", true},
		{"person entity", extension.Event{EntityType: "person", EntityID: "p-1"}, extension.RecordPerson, "p-1", true},
		{"note relation", extension.Event{EntityType: "note", Payload: map[string]any{"relation_type": "person", "relation_id": "p-2"}}, extension.RecordPerson, "p-2", true},
		{"payload opportunity id", extension.Event{EntityType: "task", Payload: map[string]any{"opportunity_id": "opp-2"}}, extension.RecordOpportunity, "opp-2", true},
		{"no target", extension.Event{EntityType: "task", EntityID: "task-1", Payload: map[string]any{"title": "x"}}, "", "", false},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			kind, id, ok := ResolveTarget(tc.event)
			if ok != tc.wantOK || kind != tc.kind || id != tc.id {
				t.Fatalf("ResolveTarget() = (%q, %q, %v), want (%q, %q, %v)", kind, id, ok, tc.kind, tc.id, tc.wantOK)
			}
		})
	}
}

func TestParseConditionAndActionConfig(t *testing.T) {
	condition, err := ParseCondition([]byte(`{"only_won_stage":true}`))
	if err != nil || !condition.OnlyWonStage {
		t.Fatalf("ParseCondition() = %+v, %v", condition, err)
	}
	if _, err := ParseCondition([]byte(`{"only_won_stage":"yes"}`)); err == nil {
		t.Fatal("ParseCondition accepted wrong type")
	}
	if _, err := ParseCondition([]byte(`{"unknown":true}`)); err == nil {
		t.Fatal("ParseCondition accepted unknown field")
	}
	config, err := ParseActionConfig([]byte(`{"title":"Call","description":"Now","due_days":4}`), ActionCreateTask)
	if err != nil || config.Title != "Call" || config.DueDays != 4 {
		t.Fatalf("ParseActionConfig() = %+v, %v", config, err)
	}
	if _, err := ParseActionConfig([]byte(`{"due_days":-2}`), ActionCreateTask); err != nil {
		// Validation of ranges happens in ValidateRuleInput; parsing only shape.
		t.Fatalf("ParseActionConfig rejected valid JSON shape: %v", err)
	}
	raw, _ := json.Marshal(ActionConfig{Body: "hello"})
	if string(raw) != `{"body":"hello"}` {
		t.Fatalf("ActionConfig JSON = %s", raw)
	}
}

func TestParseRuleInput(t *testing.T) {
	values := url.Values{
		"name":           {" Won note "},
		"event_name":     {EventStageChanged},
		"only_won_stage": {"1"},
		"action_type":    {ActionAddNote},
		"body":           {" Follow up "},
	}
	input, err := parseRuleInput(values)
	if err != nil {
		t.Fatalf("parseRuleInput() error: %v", err)
	}
	if input.Name != "Won note" || !input.Condition.OnlyWonStage || input.ActionConfig.Body != "Follow up" || !input.Enabled {
		t.Fatalf("parseRuleInput() = %+v", input)
	}

	taskValues := url.Values{
		"name":        {" Task "},
		"event_name":  {"opportunity.updated"},
		"condition":   {"only_won_stage"},
		"action_type": {ActionCreateTask},
		"title":       {" Call "},
		"description": {" Details "},
		"due_days":    {"7"},
	}
	taskInput, err := parseRuleInput(taskValues)
	if err != nil {
		t.Fatalf("parseRuleInput(task) error: %v", err)
	}
	if !taskInput.Condition.OnlyWonStage || taskInput.ActionConfig.Title != "Call" || taskInput.ActionConfig.DueDays != 7 {
		t.Fatalf("parseRuleInput(task) = %+v", taskInput)
	}

	badDue := url.Values{
		"name": {"Task"}, "event_name": {"opportunity.updated"}, "action_type": {ActionCreateTask},
		"title": {"Call"}, "due_days": {"nope"},
	}
	if _, err := parseRuleInput(badDue); err == nil || !strings.Contains(err.Error(), "whole number") {
		t.Fatalf("parseRuleInput(bad due) error = %v", err)
	}
}

func TestDescribeHelpers(t *testing.T) {
	rule := Rule{
		ActionType: ActionCreateTask,
		ActionConfig: ActionConfig{
			Title: "Follow up", DueDays: 2,
		},
	}
	if got := DescribeAction(rule); !strings.Contains(got, "Follow up") || !strings.Contains(got, "2 day") {
		t.Fatalf("DescribeAction() = %q", got)
	}
	if got := DescribeCondition(Condition{}); got != "Every event" {
		t.Fatalf("DescribeCondition(empty) = %q", got)
	}
	if got := DescribeCondition(Condition{OnlyWonStage: true}); got != "Only when won" {
		t.Fatalf("DescribeCondition(won) = %q", got)
	}
}
