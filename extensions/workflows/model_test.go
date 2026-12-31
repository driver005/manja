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

func TestTypedConditionsValidationAndMatching(t *testing.T) {
	condition, err := ParseCondition([]byte(`{"amount_gte":1000,"amount_lte":5000,"stage_name_in":["Won"," Closed Won "],"payload_equals":{"is_won":true,"source":"referral"}}`))
	if err != nil {
		t.Fatalf("ParseCondition() error: %v", err)
	}
	if condition.AmountGTE == nil || *condition.AmountGTE != 1000 || condition.AmountLTE == nil || *condition.AmountLTE != 5000 {
		t.Fatalf("amounts = %+v", condition)
	}
	if len(condition.StageNameIn) != 2 {
		t.Fatalf("stage names = %+v", condition.StageNameIn)
	}
	if condition.PayloadEquals["is_won"] != "true" || condition.PayloadEquals["source"] != "referral" {
		t.Fatalf("payload equals = %+v", condition.PayloadEquals)
	}
	if _, err := ParseCondition([]byte(`{"payload_equals":{"is_won":12}}`)); err == nil {
		t.Fatal("ParseCondition accepted numeric payload_equals")
	}

	base := Rule{
		WorkspaceID: "ws-1", EventName: EventStageChanged,
		Condition: condition, ActionType: ActionAddNote,
		ActionConfig: ActionConfig{Body: "note"}, Enabled: true,
	}
	event := extension.Event{
		Name: EventStageChanged, WorkspaceID: "ws-1",
		Payload: map[string]any{
			"is_won": true, "source": "referral", "amount": float64(2500),
			"to_stage_name": "won",
		},
	}
	if !Matches(base, event) {
		t.Fatal("typed conditions did not match")
	}
	cases := []struct {
		name   string
		mutate func(*extension.Event)
	}{
		{"amount below gte", func(e *extension.Event) { e.Payload["amount"] = 999.0 }},
		{"amount above lte", func(e *extension.Event) { e.Payload["amount"] = 5001.0 }},
		{"amount missing", func(e *extension.Event) { delete(e.Payload, "amount") }},
		{"stage not in list", func(e *extension.Event) { e.Payload["to_stage_name"] = "Lost" }},
		{"stage missing", func(e *extension.Event) { delete(e.Payload, "to_stage_name") }},
		{"payload bool mismatch", func(e *extension.Event) { e.Payload["is_won"] = false }},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			copied := event
			copied.Payload = map[string]any{}
			for k, v := range event.Payload {
				copied.Payload[k] = v
			}
			tc.mutate(&copied)
			if Matches(base, copied) {
				t.Fatal("condition matched unexpected event")
			}
		})
	}
}

func TestValidateRuleInputRejectsBadTypedConditions(t *testing.T) {
	base := RuleInput{
		Name: "x", EventName: EventStageChanged, ActionType: ActionAddNote,
		ActionConfig: ActionConfig{Body: "x"}, Enabled: true,
	}
	negative, low, high := -1.0, 100.0, 10.0
	cases := []struct {
		name      string
		condition Condition
		want      string
	}{
		{"negative gte", Condition{AmountGTE: &negative}, "negative"},
		{"gte above lte", Condition{AmountGTE: &low, AmountLTE: &high}, "must not exceed"},
		{"blank stage", Condition{StageNameIn: []string{"Won", " "}}, "must not be empty"},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			input := base
			input.Condition = tc.condition
			if err := ValidateRuleInput(input); err == nil || !strings.Contains(err.Error(), tc.want) {
				t.Fatalf("ValidateRuleInput() = %v, want %q", err, tc.want)
			}
		})
	}
}

func TestValidateAndParseCombinedAction(t *testing.T) {
	values := url.Values{
		"name":          {"Combined"},
		"event_name":    {EventStageChanged},
		"action_type":   {ActionAddNoteAndTask},
		"body":          {"Won {{record_title}}"},
		"title":         {"Kickoff {{record_title}}"},
		"description":   {"Stage {{stage_name}}"},
		"due_days":      {"4"},
		"amount_gte":    {"500"},
		"stage_name_in": {"Won, Closed Won"},
		"payload_field": {"is_won"},
		"payload_value": {"true"},
	}
	input, err := parseRuleInput(values)
	if err != nil {
		t.Fatalf("parseRuleInput() error: %v", err)
	}
	if input.ActionType != ActionAddNoteAndTask || input.ActionConfig.Body == "" || input.ActionConfig.Title == "" || input.ActionConfig.DueDays != 4 {
		t.Fatalf("input = %+v", input)
	}
	if input.Condition.AmountGTE == nil || *input.Condition.AmountGTE != 500 || len(input.Condition.StageNameIn) != 2 || input.Condition.PayloadEquals["is_won"] != "true" {
		t.Fatalf("condition = %+v", input.Condition)
	}

	badFloat := url.Values{
		"name": {"x"}, "event_name": {EventStageChanged}, "action_type": {ActionAddNote},
		"body": {"x"}, "amount_lte": {"abc"},
	}
	if _, err := parseRuleInput(badFloat); err == nil || !strings.Contains(err.Error(), "amount_lte must be a number") {
		t.Fatalf("bad float error = %v", err)
	}

	missingTitle := RuleInput{
		Name: "x", EventName: EventStageChanged, ActionType: ActionAddNoteAndTask,
		ActionConfig: ActionConfig{Body: "note"}, Enabled: true,
	}
	if err := ValidateRuleInput(missingTitle); err == nil || !strings.Contains(err.Error(), "task title is required") {
		t.Fatalf("missing combined title error = %v", err)
	}
	missingBody := missingTitle
	missingBody.ActionConfig = ActionConfig{Title: "task"}
	if err := ValidateRuleInput(missingBody); err == nil || !strings.Contains(err.Error(), "note body is required") {
		t.Fatalf("missing combined body error = %v", err)
	}
}

func TestInterpolateTemplate(t *testing.T) {
	event := extension.Event{
		Name: EventStageChanged,
		Payload: map[string]any{
			"name": "Acme renewal", "to_stage_name": "Won",
		},
	}
	got := InterpolateTemplate("{{record_title}} moved to {{stage_name}} on {{event_name}} {{unknown}} {{ record_title }}", event)
	want := "Acme renewal moved to Won on opportunity.stage_changed {{unknown}} Acme renewal"
	if got != want {
		t.Fatalf("InterpolateTemplate() = %q, want %q", got, want)
	}
	if got := InterpolateTemplate("plain note", event); got != "plain note" {
		t.Fatalf("plain interpolate = %q", got)
	}
}

func TestDescribeConditionAndActionNewShapes(t *testing.T) {
	gte := 100.0
	summary := DescribeCondition(Condition{AmountGTE: &gte, StageNameIn: []string{"Won"}, PayloadEquals: map[string]string{"source": "web"}})
	for _, want := range []string{"amount >= 100", "stage in Won", "source = web"} {
		if !strings.Contains(summary, want) {
			t.Fatalf("DescribeCondition() = %q missing %q", summary, want)
		}
	}
	combined := DescribeAction(Rule{ActionType: ActionAddNoteAndTask, ActionConfig: ActionConfig{Title: "Kickoff", DueDays: 2}})
	if !strings.Contains(combined, "Kickoff") || !strings.Contains(combined, "2 day") {
		t.Fatalf("DescribeAction() = %q", combined)
	}
}
