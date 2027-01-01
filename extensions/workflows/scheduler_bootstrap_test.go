package workflows

import (
	"context"
	"testing"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

type fakeJobs struct{ reqs []extension.JobRequest }
func (f *fakeJobs) Enqueue(_ context.Context, req extension.JobRequest) error { f.reqs = append(f.reqs, req); return nil }

func TestEnsureScheduledEnqueuesBootstrapJob(t *testing.T) {
	jobs := &fakeJobs{}
	s := newScheduler(&fakeRepo{}, &fakeRecords{}, nil, time.Now, jobs)
	at := time.Date(2026, 1, 2, 3, 4, 5, 0, time.UTC)
	if err := s.ensureScheduled(context.Background(), "ws1", at); err != nil { t.Fatalf("ensureScheduled: %v", err) }
	if len(jobs.reqs) != 1 { t.Fatalf("reqs=%d", len(jobs.reqs)) }
	if jobs.reqs[0].Name != schedulerJobName { t.Fatalf("name=%s", jobs.reqs[0].Name) }
	if jobs.reqs[0].WorkspaceID != "ws1" { t.Fatalf("ws=%s", jobs.reqs[0].WorkspaceID) }
}
