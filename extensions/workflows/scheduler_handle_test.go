package workflows

import (
	"context"
	"testing"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

func TestSchedulerHandleExecutesAndReenqueues(t *testing.T) {
	repo := &fakeRepo{rules: []Rule{{
		ID: "r1", WorkspaceID: "ws1", Name: "Reminder", Schedule: "0 9 * * *", Enabled: true,
		ActionType: ActionScheduledReminder, ActionConfig: ActionConfig{Title: "Ping", DueDays: 1},
	}}}
	records := &fakeRecords{}
	jobs := &fakeJobs{}
	now := time.Date(2026, 1, 5, 9, 0, 30, 0, time.UTC)
	s := newScheduler(repo, records, nil, func() time.Time { return now }, jobs)

	err := s.handle(context.Background(), extension.Job{WorkspaceID: "ws1"})
	if err != nil { t.Fatalf("handle: %v", err) }
	if len(records.tasks) != 1 { t.Fatalf("tasks=%d", len(records.tasks)) }
	if len(jobs.reqs) != 1 { t.Fatalf("reenqueue=%d", len(jobs.reqs)) }
	if jobs.reqs[0].Name != schedulerJobName { t.Fatalf("name=%s", jobs.reqs[0].Name) }
}
