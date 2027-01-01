package workflows

import (
	"context"
	"testing"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

func TestParseCronAndShouldRunSchedule(t *testing.T) {
	spec, err := ParseCron("*/15 9 * * 1-5")
	if err != nil {
		t.Fatalf("ParseCron() error: %v", err)
	}
	if len(spec.Minute) != 4 {
		t.Fatalf("minutes = %v", spec.Minute)
	}
	if _, err := ParseCron("bad"); err == nil {
		t.Fatal("ParseCron accepted invalid expression")
	}
	if _, err := ParseCron("61 0 * * *"); err == nil {
		t.Fatal("ParseCron accepted out-of-range minute")
	}

	rule := Rule{Enabled: true, Schedule: "0 9 * * 1"}
	if !ShouldRunSchedule(rule, time.Date(2026, 1, 5, 9, 0, 0, 0, time.UTC)) { // Monday
		t.Fatal("expected schedule to match")
	}
	if ShouldRunSchedule(rule, time.Date(2026, 1, 5, 9, 1, 0, 0, time.UTC)) {
		t.Fatal("minute mismatch should not match")
	}
	if ShouldRunSchedule(rule, time.Date(2026, 1, 6, 9, 0, 0, 0, time.UTC)) { // Tuesday
		t.Fatal("weekday mismatch should not match")
	}
	rule.Enabled = false
	if ShouldRunSchedule(rule, time.Date(2026, 1, 5, 9, 0, 0, 0, time.UTC)) {
		t.Fatal("disabled rule should not match")
	}
}

func TestValidateScheduledRuleInput(t *testing.T) {
	valid := RuleInput{
		Name:         "Daily reminder",
		Schedule:     "0 9 * * *",
		ActionType:   ActionScheduledReminder,
		ActionConfig: ActionConfig{Title: "Follow up", DueDays: 1},
		Enabled:      true,
	}
	if err := ValidateRuleInput(valid); err != nil {
		t.Fatalf("valid scheduled rule rejected: %v", err)
	}

	badEvent := valid
	badEvent.EventName = "opportunity.created"
	if err := ValidateRuleInput(badEvent); err == nil {
		t.Fatal("scheduled rule with event trigger should fail")
	}

	badAction := valid
	badAction.ActionType = ActionAddNote
	if err := ValidateRuleInput(badAction); err == nil {
		t.Fatal("scheduled rule with non-scheduled action should fail")
	}

	badCron := valid
	badCron.Schedule = "nope"
	if err := ValidateRuleInput(badCron); err == nil {
		t.Fatal("invalid cron should fail")
	}

	report := RuleInput{
		Name:         "Daily report",
		Schedule:     "0 8 * * 1-5",
		ActionType:   ActionScheduledReport,
		ActionConfig: ActionConfig{Body: "Daily summary"},
		Enabled:      true,
	}
	if err := ValidateRuleInput(report); err != nil {
		t.Fatalf("valid scheduled report rejected: %v", err)
	}

	cleanup := RuleInput{
		Name:         "Cleanup stale",
		Schedule:     "0 3 * * *",
		ActionType:   ActionScheduledCleanup,
		ActionConfig: ActionConfig{IdleDays: 30},
		Enabled:      true,
	}
	if err := ValidateRuleInput(cleanup); err != nil {
		t.Fatalf("valid scheduled cleanup rejected: %v", err)
	}
}

type fakeRecordWriter struct {
	deleted []struct {
		workspaceID, actorID string
		kind                 extension.RecordKind
		id                   string
	}
	err error
}

func (f *fakeRecordWriter) UpdateRecord(_ context.Context, _ string, _ string, _ extension.RecordKind, _ string, _ map[string]any) (extension.Record, error) {
	return extension.Record{}, nil
}

func (f *fakeRecordWriter) DeleteRecord(_ context.Context, workspaceID, actorID string, kind extension.RecordKind, id string) error {
	f.deleted = append(f.deleted, struct {
		workspaceID, actorID string
		kind                 extension.RecordKind
		id                   string
	}{workspaceID, actorID, kind, id})
	return f.err
}

func TestSchedulerExecutesScheduledReminder(t *testing.T) {
	repo := &fakeRepo{rules: []Rule{{
		ID: "r1", WorkspaceID: "ws1", Name: "Reminder", Schedule: "0 9 * * *", Enabled: true,
		ActionType: ActionScheduledReminder, ActionConfig: ActionConfig{Title: "Ping", Description: "Do it", DueDays: 2},
	}}}
	records := &fakeRecords{}
	now := func() time.Time { return time.Date(2026, 1, 5, 9, 0, 30, 0, time.UTC) } // Monday 09:00:30
	s := newScheduler(repo, records, nil, now, nil)

	if err := s.tick(context.Background(), "ws1", now()); err != nil {
		t.Fatalf("tick() error: %v", err)
	}
	if len(records.tasks) != 1 {
		t.Fatalf("tasks = %d, want 1", len(records.tasks))
	}
	task := records.tasks[0]
	if task.workspaceID != "ws1" || task.actorID != systemActorID {
		t.Fatalf("task meta = %+v", task)
	}
	if task.input.Title != "Ping" || task.input.Description != "Do it" {
		t.Fatalf("task input = %+v", task.input)
	}
	if task.input.DueDate == nil || !task.input.DueDate.Equal(time.Date(2026, 1, 7, 9, 0, 0, 0, time.UTC)) {
		t.Fatalf("due date = %v", task.input.DueDate)
	}
	if len(repo.executions) != 1 || repo.executions[0].Status != StatusSuccess {
		t.Fatalf("executions = %+v", repo.executions)
	}

	// idempotent on same minute
	if err := s.tick(context.Background(), "ws1", now()); err != nil {
		t.Fatalf("second tick() error: %v", err)
	}
	if len(records.tasks) != 1 {
		t.Fatalf("tasks after second tick = %d, want 1", len(records.tasks))
	}
}

func TestSchedulerExecutesScheduledReport(t *testing.T) {
	repo := &fakeRepo{rules: []Rule{{
		ID: "r2", WorkspaceID: "ws1", Name: "Report", Schedule: "*/5 * * * *", Enabled: true,
		ActionType: ActionScheduledReport, ActionConfig: ActionConfig{Body: "Summary"},
	}}}
	records := &fakeRecords{listRecords: []extension.Record{{ID: "c1", Kind: extension.RecordCompany}}}
	s := newScheduler(repo, records, nil, time.Now, nil)

	now := time.Date(2026, 1, 5, 9, 5, 0, 0, time.UTC)
	if err := s.tick(context.Background(), "ws1", now); err != nil {
		t.Fatalf("tick() error: %v", err)
	}
	if len(records.notes) != 1 {
		t.Fatalf("notes = %d, want 1", len(records.notes))
	}
	note := records.notes[0]
	if note.kind != extension.RecordCompany || note.id != "c1" || note.body != "Summary" {
		t.Fatalf("note = %+v", note)
	}
	if note.actorID != systemActorID {
		t.Fatalf("actor = %q", note.actorID)
	}
}

func TestSchedulerExecutesScheduledCleanup(t *testing.T) {
	repo := &fakeRepo{rules: []Rule{{
		ID: "r3", WorkspaceID: "ws1", Name: "Cleanup", Schedule: "0 3 * * *", Enabled: true,
		ActionType: ActionScheduledCleanup, ActionConfig: ActionConfig{IdleDays: 10},
	}}}
	now := time.Date(2026, 2, 1, 3, 0, 0, 0, time.UTC)
	old := now.AddDate(0, 0, -20)
	recent := now.AddDate(0, 0, -2)
	records := &fakeRecords{listRecords: []extension.Record{
		{ID: "old1", Kind: extension.RecordCompany, UpdatedAt: old},
		{ID: "new1", Kind: extension.RecordCompany, UpdatedAt: recent},
		{ID: "old2", Kind: extension.RecordPerson, UpdatedAt: old},
	}}
	writer := &fakeRecordWriter{}
	s := newScheduler(repo, records, writer, func() time.Time { return now }, nil)

	if err := s.tick(context.Background(), "ws1", now); err != nil {
		t.Fatalf("tick() error: %v", err)
	}
	if len(writer.deleted) != 2 {
		t.Fatalf("deleted = %+v", writer.deleted)
	}
	if writer.deleted[0].id != "old1" || writer.deleted[1].id != "old2" {
		t.Fatalf("deleted = %+v", writer.deleted)
	}
	for _, d := range writer.deleted {
		if d.actorID != systemActorID || d.workspaceID != "ws1" {
			t.Fatalf("delete meta = %+v", d)
		}
	}
}

func TestSchedulerSkipsWhenCronDoesNotMatch(t *testing.T) {
	repo := &fakeRepo{rules: []Rule{{
		ID: "r4", WorkspaceID: "ws1", Name: "Nope", Schedule: "0 9 * * *", Enabled: true,
		ActionType: ActionScheduledReminder, ActionConfig: ActionConfig{Title: "Ping"},
	}}}
	records := &fakeRecords{}
	s := newScheduler(repo, records, nil, time.Now, nil)

	if err := s.tick(context.Background(), "ws1", time.Date(2026, 1, 5, 10, 0, 0, 0, time.UTC)); err != nil {
		t.Fatalf("tick() error: %v", err)
	}
	if len(records.tasks) != 0 || len(repo.executions) != 0 {
		t.Fatalf("unexpected side effects tasks=%d exec=%d", len(records.tasks), len(repo.executions))
	}
}

func TestSchedulerSkipsEventConditionedRule(t *testing.T) {
	repo := &fakeRepo{rules: []Rule{{
		ID: "r5", WorkspaceID: "ws1", Name: "Conditional", Schedule: "0 9 * * *", Enabled: true,
		ActionType: ActionScheduledReminder, ActionConfig: ActionConfig{Title: "Ping"},
		Condition: Condition{OnlyWonStage: true},
	}}}
	records := &fakeRecords{}
	s := newScheduler(repo, records, nil, time.Now, nil)

	if err := s.tick(context.Background(), "ws1", time.Date(2026, 1, 5, 9, 0, 0, 0, time.UTC)); err != nil {
		t.Fatalf("tick() error: %v", err)
	}
	if len(records.tasks) != 0 {
		t.Fatalf("tasks = %d, want 0", len(records.tasks))
	}
	if len(repo.executions) != 1 || repo.executions[0].Status != StatusSkipped {
		t.Fatalf("executions = %+v", repo.executions)
	}
}
