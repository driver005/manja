package workflows

import (
	"context"
	"encoding/json"
	"testing"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

func TestSchedulerHandleBackfillsMissedMinutes(t *testing.T) {
	repo := &fakeRepo{rules: []Rule{{
		ID: "r1", WorkspaceID: "ws1", Name: "Every minute", Schedule: "* * * * *", Enabled: true,
		ActionType: ActionScheduledReminder, ActionConfig: ActionConfig{Title: "Ping", DueDays: 1},
	}}}
	records := &fakeRecords{}
	jobs := &fakeJobs{}
	now := time.Date(2026, 1, 5, 9, 5, 20, 0, time.UTC)
	s := newScheduler(repo, records, nil, func() time.Time { return now }, jobs)

	payload, err := json.Marshal(schedulerJobPayload{ScheduledFor: now.Add(-3 * time.Minute)})
	if err != nil {
		t.Fatalf("marshal payload: %v", err)
	}
	// Simulate duplicate delivery of the same scheduled job: the first handle
	// catches up minutes 09:02..09:05 (4 tasks), a second delivery creates none.
	job := extension.Job{WorkspaceID: "ws1", Payload: payload}
	if err := s.handle(context.Background(), job); err != nil {
		t.Fatalf("handle: %v", err)
	}
	if len(records.tasks) != 4 {
		t.Fatalf("expected 4 backfilled tasks, got %d", len(records.tasks))
	}
	if err := s.handle(context.Background(), job); err != nil {
		t.Fatalf("second handle: %v", err)
	}
	if len(records.tasks) != 4 {
		t.Fatalf("duplicate delivery created extra tasks: %d", len(records.tasks))
	}
	if len(jobs.reqs) != 2 {
		t.Fatalf("expected each handle to re-enqueue next tick, got %d", len(jobs.reqs))
	}
}

func TestSchedulerHandleCapsBackfillWindow(t *testing.T) {
	repo := &fakeRepo{rules: []Rule{{
		ID: "r1", WorkspaceID: "ws1", Name: "Every minute", Schedule: "* * * * *", Enabled: true,
		ActionType: ActionScheduledReminder, ActionConfig: ActionConfig{Title: "Ping", DueDays: 1},
	}}}
	records := &fakeRecords{}
	now := time.Date(2026, 1, 5, 9, 0, 0, 0, time.UTC)
	s := newScheduler(repo, records, nil, func() time.Time { return now }, nil)

	payload, _ := json.Marshal(schedulerJobPayload{ScheduledFor: now.Add(-72 * time.Hour)})
	if err := s.handle(context.Background(), extension.Job{WorkspaceID: "ws1", Payload: payload}); err != nil {
		t.Fatalf("handle: %v", err)
	}
	want := int(maxBackfillWindow/time.Minute) + 1
	if len(records.tasks) != want {
		t.Fatalf("expected %d tasks within backfill cap, got %d", want, len(records.tasks))
	}
}
