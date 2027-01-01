package workflows

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

const (
	// schedulerJobName is the durable job name registered via reg.AddJob.
	schedulerJobName = "workflows_scheduler"
	// schedulerTickInterval is how often the scheduler job re-enqueues itself.
	schedulerTickInterval = time.Minute
	// systemActorID is the actor used for scheduled actions.
	systemActorID = "system"
	// defaultCleanupIdleDays is used when a cleanup rule has no idle_days config.
	defaultCleanupIdleDays = 30
	// scheduledExecutionEventName labels scheduled runs in the execution log.
	scheduledExecutionEventName = "schedule"
	// maxBackfillWindow bounds how far behind schedule one job run will catch up.
	maxBackfillWindow = 24 * time.Hour
)

type schedulerJobPayload struct {
	ScheduledFor time.Time `json:"scheduled_for"`
}

// scheduler processes rules with a cron schedule. The job handler registered
// via reg.AddJob is invoked by the host job dispatcher; each invocation runs
// the tick for the job's workspace and re-enqueues the next tick.
type scheduler struct {
	repo         Repository
	records      extension.RecordService
	recordWriter extension.RecordWriter
	now          func() time.Time
	jobs         extension.JobQueue
}

func newScheduler(repo Repository, records extension.RecordService, recordWriter extension.RecordWriter, now func() time.Time, jobs extension.JobQueue) *scheduler {
	if now == nil {
		now = time.Now
	}
	return &scheduler{
		repo:         repo,
		records:      records,
		recordWriter: recordWriter,
		now:          now,
		jobs:         jobs,
	}
}

// handle is an extension.JobHandler. It runs the tick for the job's
// workspace, then enqueues the next tick so scheduled rules keep firing.
// ensureScheduled bootstraps the per-workspace scheduler loop on first event.
func (s *scheduler) ensureScheduled(ctx context.Context, workspaceID string, at time.Time) error {
	if s.jobs == nil || strings.TrimSpace(workspaceID) == "" {
		return nil
	}
	// Target the next minute with the same idempotency key a live chain uses
	// for its self-enqueue: if the chain is already alive this is a no-op, and
	// if it died (for example while the extension was disabled) it revives it.
	next := at.UTC().Truncate(time.Minute).Add(schedulerTickInterval)
	request := extension.JobRequest{
		WorkspaceID:    workspaceID,
		ExtensionID:    ExtensionID,
		Name:           schedulerJobName,
		Payload:        schedulerJobPayload{ScheduledFor: next},
		RunAt:          next,
		IdempotencyKey: fmt.Sprintf("workflows:scheduler:%s:%d", workspaceID, next.Unix()),
	}
	return s.jobs.Enqueue(ctx, request)
}

func (s *scheduler) handle(ctx context.Context, job extension.Job) error {
	workspaceID := strings.TrimSpace(job.WorkspaceID)
	if workspaceID == "" {
		return errors.New("workflows scheduler job requires a workspace id")
	}
	now := s.now().UTC()
	minute := now.Truncate(time.Minute)
	start := minute
	if len(job.Payload) > 0 {
		var payload schedulerJobPayload
		if err := json.Unmarshal(job.Payload, &payload); err == nil && !payload.ScheduledFor.IsZero() {
			start = payload.ScheduledFor.UTC().Truncate(time.Minute)
		}
	}
	if start.After(minute) {
		start = minute
	}
	if earliest := minute.Add(-maxBackfillWindow); start.Before(earliest) {
		start = earliest
	}
	// Catch up every minute since the scheduled run time (bounded by
	// maxBackfillWindow) so rules missed during downtime or job delays still
	// fire. Execution records are idempotent per rule and minute.
	var failures []error
	for tickAt := start; !tickAt.After(minute); tickAt = tickAt.Add(schedulerTickInterval) {
		if err := s.tick(ctx, workspaceID, tickAt); err != nil {
			failures = append(failures, err)
		}
	}
	if s.jobs != nil {
		next := minute.Add(schedulerTickInterval)
		request := extension.JobRequest{
			WorkspaceID:    workspaceID,
			ExtensionID:    ExtensionID,
			Name:           schedulerJobName,
			Payload:        schedulerJobPayload{ScheduledFor: next},
			RunAt:          next,
			IdempotencyKey: fmt.Sprintf("workflows:scheduler:%s:%d", workspaceID, next.Unix()),
		}
		if err := s.jobs.Enqueue(ctx, request); err != nil {
			failures = append(failures, err)
		}
	}
	return errors.Join(failures...)
}

// tick runs every enabled rule in the workspace whose cron matches now.
func (s *scheduler) tick(ctx context.Context, workspaceID string, now time.Time) error {
	now = now.UTC().Truncate(time.Minute)
	rules, err := s.repo.ListRules(ctx, workspaceID)
	if err != nil {
		return fmt.Errorf("workflows: list rules: %w", err)
	}
	var failures []error
	for _, rule := range rules {
		if !ShouldRunSchedule(rule, now) {
			continue
		}
		if err := s.executeScheduledRuleSafely(ctx, rule, now); err != nil {
			failures = append(failures, fmt.Errorf("workflow %s: %w", rule.ID, err))
		}
	}
	return errors.Join(failures...)
}

// executeScheduledRuleSafely contains panics per rule, matching the event
// handler behavior, and records the execution as an error if a panic occurs.
func (s *scheduler) executeScheduledRuleSafely(ctx context.Context, rule Rule, now time.Time) (err error) {
	defer func() {
		if recovered := recover(); recovered != nil {
			err = fmt.Errorf("panic while running scheduled workflow: %v", recovered)
			recordErr := s.repo.RecordExecution(ctx, Execution{
				WorkspaceID:  rule.WorkspaceID,
				RuleID:       rule.ID,
				EventID:      int64(now.Unix()),
				EventName:    scheduledExecutionEventName,
				Status:       StatusError,
				ErrorMessage: err.Error(),
			})
			if recordErr != nil {
				err = errors.Join(err, fmt.Errorf("record execution: %w", recordErr))
			}
		}
	}()
	return s.executeScheduledRule(ctx, rule, now)
}

// executeScheduledRule validates the stored rule, applies the idempotency
// check, evaluates the condition, and runs the scheduled action.
func (s *scheduler) executeScheduledRule(ctx context.Context, rule Rule, now time.Time) error {
	input := RuleInput{
		Name:         rule.Name,
		Schedule:     rule.Schedule,
		Condition:    rule.Condition,
		ActionType:   rule.ActionType,
		ActionConfig: rule.ActionConfig,
		Enabled:      rule.Enabled,
	}
	if err := ValidateRuleInput(input); err != nil {
		return s.recordScheduledExecution(ctx, rule, now, StatusError, "invalid workflow configuration: "+err.Error())
	}
	eventID := int64(now.Unix())
	alreadyDone, err := s.repo.HasSuccessfulExecution(ctx, rule.WorkspaceID, rule.ID, eventID)
	if err != nil {
		return fmt.Errorf("check previous execution: %w", err)
	}
	if alreadyDone {
		return nil
	}
	if !scheduledConditionMatches(rule) {
		return s.recordScheduledExecution(ctx, rule, now, StatusSkipped, "scheduled rule condition is not evaluable without an event")
	}
	var actionErr error
	switch rule.ActionType {
	case ActionScheduledReminder:
		actionErr = s.runScheduledReminder(ctx, rule, now)
	case ActionScheduledReport:
		actionErr = s.runScheduledReport(ctx, rule, now)
	case ActionScheduledCleanup:
		actionErr = s.runScheduledCleanup(ctx, rule, now)
	default:
		actionErr = fmt.Errorf("unsupported scheduled action type %q", rule.ActionType)
	}
	if actionErr != nil {
		return s.recordScheduledExecution(ctx, rule, now, StatusError, actionErr.Error())
	}
	return s.recordScheduledExecution(ctx, rule, now, StatusSuccess, "")
}

// scheduledConditionMatches reports whether a scheduled rule's condition can
// be evaluated without an event payload. Event-anchored conditions cannot be
// satisfied, so such rules are skipped.
func scheduledConditionMatches(rule Rule) bool {
	return len(rule.Condition.PayloadEquals) == 0 &&
		!rule.Condition.OnlyWonStage &&
		rule.Condition.AmountGTE == nil &&
		rule.Condition.AmountLTE == nil &&
		len(rule.Condition.StageNameIn) == 0
}

func (s *scheduler) runScheduledReminder(ctx context.Context, rule Rule, now time.Time) error {
	if s.records == nil {
		return errors.New("record service is unavailable")
	}
	due := now.AddDate(0, 0, rule.ActionConfig.DueDays)
	_, err := s.records.CreateTask(ctx, rule.WorkspaceID, systemActorID, extension.TaskInput{
		Title:       strings.TrimSpace(rule.ActionConfig.Title),
		Description: strings.TrimSpace(rule.ActionConfig.Description),
		DueDate:     &due,
	})
	return err
}

// runScheduledReport creates a note in the workspace. Without an event
// target, the note is attached to the workspace's first available record.
func (s *scheduler) runScheduledReport(ctx context.Context, rule Rule, now time.Time) error {
	if s.records == nil {
		return errors.New("record service is unavailable")
	}
	kind, id, ok := s.firstWorkspaceRecord(ctx, rule.WorkspaceID)
	if !ok {
		return errors.New("scheduled report has no record target in the workspace")
	}
	body := strings.TrimSpace(rule.ActionConfig.Body)
	key := fmt.Sprintf("workflow:%s:%d", rule.ID, now.Unix())
	return s.records.AddRecordNoteOnce(ctx, rule.WorkspaceID, systemActorID, kind, id, body, key)
}

// runScheduledCleanup archives workspace records idle for the configured
// number of days (default: defaultCleanupIdleDays).
func (s *scheduler) runScheduledCleanup(ctx context.Context, rule Rule, now time.Time) error {
	if s.records == nil {
		return errors.New("record service is unavailable")
	}
	if s.recordWriter == nil {
		return errors.New("record writer is unavailable")
	}
	idleDays := rule.ActionConfig.IdleDays
	if idleDays <= 0 {
		idleDays = defaultCleanupIdleDays
	}
	cutoff := now.AddDate(0, 0, -idleDays)
	var stale []extension.Record
	for _, kind := range []extension.RecordKind{extension.RecordCompany, extension.RecordPerson, extension.RecordOpportunity} {
		records, err := s.records.ListRecords(ctx, rule.WorkspaceID, kind, extension.RecordFilter{})
		if err != nil {
			return fmt.Errorf("list %s records: %w", kind, err)
		}
		for _, record := range records {
			if record.UpdatedAt.IsZero() {
				continue
			}
			if !record.UpdatedAt.After(cutoff) {
				stale = append(stale, record)
			}
		}
	}
	for _, record := range stale {
		if err := s.recordWriter.DeleteRecord(ctx, rule.WorkspaceID, systemActorID, record.Kind, record.ID); err != nil {
			return fmt.Errorf("archive record %s: %w", record.ID, err)
		}
	}
	return nil
}

// firstWorkspaceRecord returns the first record found in the workspace.
func (s *scheduler) firstWorkspaceRecord(ctx context.Context, workspaceID string) (extension.RecordKind, string, bool) {
	if s.records == nil {
		return "", "", false
	}
	for _, kind := range []extension.RecordKind{extension.RecordCompany, extension.RecordPerson, extension.RecordOpportunity} {
		records, err := s.records.ListRecords(ctx, workspaceID, kind, extension.RecordFilter{})
		if err != nil {
			return "", "", false
		}
		for _, record := range records {
			if record.ID != "" {
				return record.Kind, record.ID, true
			}
		}
	}
	return "", "", false
}

func (s *scheduler) recordScheduledExecution(ctx context.Context, rule Rule, now time.Time, status, message string) error {
	return s.repo.RecordExecution(ctx, Execution{
		WorkspaceID:  rule.WorkspaceID,
		RuleID:       rule.ID,
		EventID:      int64(now.Unix()),
		EventName:    scheduledExecutionEventName,
		Status:       status,
		ErrorMessage: message,
	})
}
