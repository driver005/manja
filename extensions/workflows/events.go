package workflows

import (
	"net/http"
	"context"
	"errors"
	"fmt"
	"strings"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

func newEventHandler(repo Repository, records extension.RecordService, now func() time.Time, sched *scheduler) extension.EventHandler {
	if now == nil {
		now = time.Now
	}
	return func(ctx context.Context, event extension.Event) (err error) {
		defer func() {
			if recovered := recover(); recovered != nil {
				err = fmt.Errorf("workflows: event handler panic: %v", recovered)
			}
		}()
		if strings.TrimSpace(event.WorkspaceID) == "" {
			return errors.New("workflows: event is missing workspace id")
		}
		if sched != nil {
			_ = sched.ensureScheduled(ctx, event.WorkspaceID, now())
		}
		rules, err := repo.ListEnabledRulesForEvent(ctx, event.WorkspaceID, event.Name)
		if err != nil {
			return fmt.Errorf("workflows: load rules for %s: %w", event.Name, err)
		}
		var failures []error
		for _, rule := range rules {
			if !Matches(rule, event) {
				continue
			}
			if ruleErr := executeRuleSafely(ctx, repo, records, now, rule, event); ruleErr != nil {
				failures = append(failures, fmt.Errorf("workflow %s: %w", rule.ID, ruleErr))
			}
		}
		return errors.Join(failures...)
	}
}

func executeRuleSafely(ctx context.Context, repo Repository, records extension.RecordService, now func() time.Time, rule Rule, event extension.Event) (err error) {
	defer func() {
		if recovered := recover(); recovered != nil {
			err = fmt.Errorf("panic while running workflow: %v", recovered)
			recordErr := repo.RecordExecution(ctx, Execution{
				WorkspaceID:  event.WorkspaceID,
				RuleID:       rule.ID,
				EventID:      event.ID,
				EventName:    event.Name,
				Status:       StatusError,
				ErrorMessage: err.Error(),
				InputPayload: map[string]any{"event": event.Payload, "event_name": event.Name},
			})
			if recordErr != nil {
				err = errors.Join(err, fmt.Errorf("record execution: %w", recordErr))
			}
		}
	}()
	return executeRule(ctx, repo, records, now, rule, event)
}

func executeRule(ctx context.Context, repo Repository, records extension.RecordService, now func() time.Time, rule Rule, event extension.Event) error {
	input := RuleInput{
		Name:         rule.Name,
		EventName:    rule.EventName,
		Condition:    rule.Condition,
		ActionType:   rule.ActionType,
		ActionConfig: rule.ActionConfig,
		Enabled:      rule.Enabled,
	}
	var output map[string]any
	inputPayload := map[string]any{"event": event.Payload, "event_name": event.Name}
	if err := ValidateRuleInput(input); err != nil {
		recordErr := repo.RecordExecution(ctx, Execution{
			WorkspaceID:   event.WorkspaceID,
			RuleID:        rule.ID,
			EventID:       event.ID,
			EventName:     event.Name,
			Status:        StatusError,
			ErrorMessage:  "invalid workflow configuration: " + err.Error(),
			InputPayload:  inputPayload,
			OutputPayload: output,
		})
		if recordErr != nil {
			return errors.Join(err, fmt.Errorf("record execution: %w", recordErr))
		}
		return err
	}

	kind, id, ok := ResolveTarget(event)
	if !ok {
		if err := repo.RecordExecution(ctx, Execution{
			WorkspaceID:  event.WorkspaceID,
			RuleID:       rule.ID,
			EventID:      event.ID,
			EventName:    event.Name,
			Status:       StatusSkipped,
			ErrorMessage: "event has no supported core record",
			InputPayload: inputPayload,
		}); err != nil {
			return fmt.Errorf("record skipped execution: %w", err)
		}
		return nil
	}

	alreadyDone, err := repo.HasSuccessfulExecution(ctx, event.WorkspaceID, rule.ID, event.ID)
	if err != nil {
		return fmt.Errorf("check previous execution: %w", err)
	}
	if alreadyDone {
		return nil
	}

	if records == nil {
		err = errors.New("record service is unavailable")
	} else {
		switch rule.ActionType {
		case ActionAddNote:
			err = records.AddRecordNoteOnce(
				ctx, event.WorkspaceID, event.ActorID, kind, id,
				InterpolateTemplate(strings.TrimSpace(rule.ActionConfig.Body), event),
				fmt.Sprintf("workflow:%s:%d", rule.ID, event.ID),
			)
		case ActionCreateTask:
			err = createRuleTask(ctx, records, rule, event, kind, id, now().AddDate(0, 0, rule.ActionConfig.DueDays))
		case ActionAddNoteAndTask:
			noteErr := records.AddRecordNoteOnce(
				ctx, event.WorkspaceID, event.ActorID, kind, id,
				InterpolateTemplate(strings.TrimSpace(rule.ActionConfig.Body), event),
				fmt.Sprintf("workflow:%s:%d:note", rule.ID, event.ID),
			)
			taskErr := createRuleTask(ctx, records, rule, event, kind, id, now().AddDate(0, 0, rule.ActionConfig.DueDays))
			err = errors.Join(noteErr, taskErr)
		case ActionWebhook:
			out, whErr := runWebhookAction(ctx, http.DefaultClient, rule, event)
			output = out
			err = whErr
		case ActionTransform:
			out, tErr := renderTransformTemplate(rule.ActionConfig.Body, event)
			output = out
			err = tErr
		default:
			err = fmt.Errorf("unsupported action type %q", rule.ActionType)
		}
	}

	status := StatusSuccess
	message := ""
	if err != nil {
		status = StatusError
		message = err.Error()
	}
	if recordErr := repo.RecordExecution(ctx, Execution{
		WorkspaceID:   event.WorkspaceID,
		RuleID:        rule.ID,
		EventID:       event.ID,
		EventName:     event.Name,
		Status:        status,
		ErrorMessage:  message,
		InputPayload:  inputPayload,
		OutputPayload: output,
	}); recordErr != nil {
		if err != nil {
			return errors.Join(err, fmt.Errorf("record execution: %w", recordErr))
		}
		return fmt.Errorf("record execution: %w", recordErr)
	}
	return err
}

func createRuleTask(ctx context.Context, records extension.RecordService, rule Rule, event extension.Event, kind extension.RecordKind, id string, due time.Time) error {
	_, err := records.CreateTask(ctx, event.WorkspaceID, event.ActorID, extension.TaskInput{
		Title:       InterpolateTemplate(strings.TrimSpace(rule.ActionConfig.Title), event),
		Description: InterpolateTemplate(strings.TrimSpace(rule.ActionConfig.Description), event),
		DueDate:     &due,
		RelatedType: string(kind),
		RelatedID:   id,
	})
	return err
}
