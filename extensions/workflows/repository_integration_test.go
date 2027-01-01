package workflows

import (
	"context"
	"crypto/rand"
	"errors"
	"fmt"
	"os"
	"testing"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"
)

func integrationPool(t *testing.T) *pgxpool.Pool {
	t.Helper()
	databaseURL := os.Getenv("TEST_DATABASE_URL")
	if databaseURL == "" {
		t.Skip("TEST_DATABASE_URL not set; skipping PostgreSQL integration test")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	pool, err := pgxpool.New(ctx, databaseURL)
	if err != nil {
		t.Fatalf("open database: %v", err)
	}
	t.Cleanup(pool.Close)
	if _, err := pool.Exec(ctx, `DROP SCHEMA IF EXISTS ext_workflows CASCADE`); err != nil {
		t.Fatalf("drop extension schema: %v", err)
	}
	if _, err := pool.Exec(ctx, `CREATE SCHEMA ext_workflows`); err != nil {
		t.Fatalf("create extension schema: %v", err)
	}
	tx, err := pool.Begin(ctx)
	if err != nil {
		t.Fatalf("begin migration: %v", err)
	}
	defer func() { _ = tx.Rollback(ctx) }()
	if _, err := tx.Exec(ctx, `SET LOCAL search_path TO ext_workflows`); err != nil {
		t.Fatalf("scope migration: %v", err)
	}
	if _, err := tx.Exec(ctx, migrationSQL, pgx.QueryExecModeSimpleProtocol); err != nil {
		t.Fatalf("apply migration: %v", err)
	}
	if _, err := tx.Exec(ctx, combinedActionMigrationSQL, pgx.QueryExecModeSimpleProtocol); err != nil {
		t.Fatalf("apply combined action migration: %v", err)
	}
	if _, err := tx.Exec(ctx, scheduledRulesMigrationSQL, pgx.QueryExecModeSimpleProtocol); err != nil {
		t.Fatalf("apply scheduled rules migration: %v", err)
	}
	if _, err := tx.Exec(ctx, advancedActionsMigrationSQL, pgx.QueryExecModeSimpleProtocol); err != nil {
		t.Fatalf("apply advanced actions migration: %v", err)
	}
	if err := tx.Commit(ctx); err != nil {
		t.Fatalf("commit migration: %v", err)
	}
	return pool
}

func randomUUID(t *testing.T) string {
	t.Helper()
	var b [16]byte
	if _, err := rand.Read(b[:]); err != nil {
		t.Fatalf("random uuid: %v", err)
	}
	b[6] = (b[6] & 0x0f) | 0x40
	b[8] = (b[8] & 0x3f) | 0x80
	return fmt.Sprintf("%x-%x-%x-%x-%x", b[0:4], b[4:6], b[6:8], b[8:10], b[10:16])
}

func TestPostgresRepositoryIntegration(t *testing.T) {
	pool := integrationPool(t)
	ctx := context.Background()
	repo := NewPostgresRepository(pool)
	workspaceA := randomUUID(t)
	workspaceB := randomUUID(t)

	inputA := RuleInput{
		Name: "Won note", EventName: EventStageChanged,
		Condition:  Condition{OnlyWonStage: true},
		ActionType: ActionAddNote,
		ActionConfig: ActionConfig{
			Body: "Follow up after won stage",
		},
		Enabled: true,
	}
	ruleA, err := repo.CreateRule(ctx, workspaceA, inputA)
	if err != nil {
		t.Fatalf("CreateRule(A): %v", err)
	}
	if ruleA.ID == "" || ruleA.WorkspaceID != workspaceA || !ruleA.Enabled {
		t.Fatalf("created rule A = %+v", ruleA)
	}
	ruleB, err := repo.CreateRule(ctx, workspaceB, RuleInput{
		Name: "Task", EventName: EventStageChanged,
		ActionType: ActionCreateTask,
		ActionConfig: ActionConfig{
			Title: "Call", Description: "Intro", DueDays: 2,
		},
		Enabled: true,
	})
	if err != nil {
		t.Fatalf("CreateRule(B): %v", err)
	}

	rules, err := repo.ListRules(ctx, workspaceA)
	if err != nil {
		t.Fatalf("ListRules(A): %v", err)
	}
	if len(rules) != 1 || rules[0].ID != ruleA.ID || !rules[0].Condition.OnlyWonStage || rules[0].ActionConfig.Body != inputA.ActionConfig.Body {
		t.Fatalf("ListRules(A) = %+v", rules)
	}
	enabled, err := repo.ListEnabledRulesForEvent(ctx, workspaceA, EventStageChanged)
	if err != nil || len(enabled) != 1 || enabled[0].ID != ruleA.ID {
		t.Fatalf("ListEnabledRulesForEvent(A) = %+v, %v", enabled, err)
	}

	combined, err := repo.CreateRule(ctx, workspaceA, RuleInput{
		Name: "Combined", EventName: EventStageChanged,
		Condition: Condition{
			AmountGTE: floatPtr(100), AmountLTE: floatPtr(5000),
			StageNameIn:   []string{"Won", "Closed Won"},
			PayloadEquals: map[string]string{"source": "referral", "is_won": "true"},
		},
		ActionType: ActionAddNoteAndTask,
		ActionConfig: ActionConfig{
			Body: "{{record_title}} won", Title: "Kickoff {{record_title}}",
			Description: "Stage {{stage_name}}", DueDays: 3,
		},
		Enabled: true,
	})
	if err != nil {
		t.Fatalf("CreateRule(combined): %v", err)
	}
	fetched, err := repo.GetRule(ctx, workspaceA, combined.ID)
	if err != nil || fetched.Name != "Combined" || fetched.ActionType != ActionAddNoteAndTask || len(fetched.Condition.StageNameIn) != 2 {
		t.Fatalf("GetRule(combined) = %+v, %v", fetched, err)
	}
	if _, err := repo.GetRule(ctx, workspaceB, combined.ID); !errors.Is(err, ErrRuleNotFound) {
		t.Fatalf("cross-workspace GetRule error = %v, want ErrRuleNotFound", err)
	}
	if found, err := repo.UpdateRule(ctx, workspaceB, combined.ID, RuleInput{
		Name: "Stolen", EventName: EventStageChanged, ActionType: ActionAddNote,
		ActionConfig: ActionConfig{Body: "x"}, Enabled: true,
	}); err != nil || found {
		t.Fatalf("cross-workspace UpdateRule = found %v, err %v", found, err)
	}
	if found, err := repo.UpdateRule(ctx, workspaceA, combined.ID, RuleInput{
		Name: "Combined updated", EventName: EventStageChanged,
		Condition:  Condition{AmountGTE: floatPtr(200)},
		ActionType: ActionAddNoteAndTask,
		ActionConfig: ActionConfig{
			Body: "{{record_title}} updated", Title: "Follow up {{record_title}}", DueDays: 1,
		},
		Enabled: false,
	}); err != nil || !found {
		t.Fatalf("UpdateRule(combined) = found %v, err %v", found, err)
	}
	updated, err := repo.GetRule(ctx, workspaceA, combined.ID)
	if err != nil || updated.Name != "Combined updated" || updated.Enabled || updated.Condition.AmountGTE == nil || *updated.Condition.AmountGTE != 200 {
		t.Fatalf("GetRule(updated) = %+v, %v", updated, err)
	}
	if found, err := repo.DeleteRule(ctx, workspaceA, combined.ID); err != nil || !found {
		t.Fatalf("DeleteRule(combined) = found %v, err %v", found, err)
	}

	if _, found, err := repo.ToggleRule(ctx, workspaceB, ruleA.ID); err != nil || found {
		t.Fatalf("cross-workspace toggle = found %v, err %v", found, err)
	}
	disabled, found, err := repo.ToggleRule(ctx, workspaceA, ruleA.ID)
	if err != nil || !found || disabled {
		t.Fatalf("ToggleRule(A) = %v, %v, %v", disabled, found, err)
	}
	enabled, err = repo.ListEnabledRulesForEvent(ctx, workspaceA, EventStageChanged)
	if err != nil || len(enabled) != 0 {
		t.Fatalf("disabled rule still enabled = %+v, %v", enabled, err)
	}
	if enabled, found, err := repo.ToggleRule(ctx, workspaceA, ruleA.ID); err != nil || !found || !enabled {
		t.Fatalf("ToggleRule(A) back = %v, %v, %v", enabled, found, err)
	}

	if err := repo.RecordExecution(ctx, Execution{
		WorkspaceID: workspaceA, RuleID: ruleA.ID, EventID: 99,
		EventName: EventStageChanged, Status: StatusError, ErrorMessage: "first attempt failed",
	}); err != nil {
		t.Fatalf("RecordExecution(error): %v", err)
	}
	done, err := repo.HasSuccessfulExecution(ctx, workspaceA, ruleA.ID, 99)
	if err != nil || done {
		t.Fatalf("HasSuccessfulExecution after error = %v, %v", done, err)
	}
	if err := repo.RecordExecution(ctx, Execution{
		WorkspaceID: workspaceA, RuleID: ruleA.ID, EventID: 99,
		EventName: EventStageChanged, Status: StatusSuccess,
	}); err != nil {
		t.Fatalf("RecordExecution(success): %v", err)
	}
	done, err = repo.HasSuccessfulExecution(ctx, workspaceA, ruleA.ID, 99)
	if err != nil || !done {
		t.Fatalf("HasSuccessfulExecution after success = %v, %v", done, err)
	}
	executions, err := repo.ListRecentExecutions(ctx, workspaceA, 10)
	if err != nil {
		t.Fatalf("ListRecentExecutions(A): %v", err)
	}
	if len(executions) != 1 || executions[0].Status != StatusSuccess || executions[0].RuleName != "Won note" {
		t.Fatalf("ListRecentExecutions(A) = %+v", executions)
	}
	otherExecutions, err := repo.ListRecentExecutions(ctx, workspaceB, 10)
	if err != nil || len(otherExecutions) != 0 {
		t.Fatalf("ListRecentExecutions(B) = %+v, %v", otherExecutions, err)
	}

	if found, err := repo.DeleteRule(ctx, workspaceB, ruleA.ID); err != nil || found {
		t.Fatalf("cross-workspace delete = found %v, err %v", found, err)
	}
	if found, err := repo.DeleteRule(ctx, workspaceA, ruleA.ID); err != nil || !found {
		t.Fatalf("DeleteRule(A) = found %v, err %v", found, err)
	}
	if rules, err := repo.ListRules(ctx, workspaceA); err != nil || len(rules) != 0 {
		t.Fatalf("ListRules(A) after delete = %+v, %v", rules, err)
	}
	if executions, err := repo.ListRecentExecutions(ctx, workspaceA, 10); err != nil || len(executions) != 0 {
		t.Fatalf("executions after cascade delete = %+v, %v", executions, err)
	}
	if found, err := repo.DeleteRule(ctx, workspaceB, ruleB.ID); err != nil || !found {
		t.Fatalf("cleanup rule B = found %v, err %v", found, err)
	}
}

func TestPostgresRepositoryScheduledRuleIntegration(t *testing.T) {
	pool := integrationPool(t)
	ctx := context.Background()
	repo := NewPostgresRepository(pool)
	workspaceID := randomUUID(t)

	rule, err := repo.CreateRule(ctx, workspaceID, RuleInput{
		Name:       "Daily reminder",
		Schedule:   "0 9 * * 1-5",
		ActionType: ActionScheduledReminder,
		ActionConfig: ActionConfig{
			Title:       "Check pipeline",
			Description: "Review stale deals",
			DueDays:     1,
		},
		Enabled: true,
	})
	if err != nil {
		t.Fatalf("CreateRule: %v", err)
	}
	if rule.Schedule != "0 9 * * 1-5" {
		t.Fatalf("schedule = %q", rule.Schedule)
	}

	got, err := repo.GetRule(ctx, workspaceID, rule.ID)
	if err != nil {
		t.Fatalf("GetRule: %v", err)
	}
	if got.Schedule != rule.Schedule || got.ActionType != ActionScheduledReminder || got.ActionConfig.Title != "Check pipeline" {
		t.Fatalf("GetRule = %+v", got)
	}

	now := time.Date(2026, 1, 5, 9, 0, 0, 0, time.UTC)
	if err := repo.RecordExecution(ctx, Execution{WorkspaceID: workspaceID, RuleID: rule.ID, EventID: now.Unix(), EventName: scheduledExecutionEventName, Status: StatusSuccess}); err != nil {
		t.Fatalf("RecordExecution: %v", err)
	}
	ok, err := repo.HasSuccessfulExecution(ctx, workspaceID, rule.ID, now.Unix())
	if err != nil || !ok {
		t.Fatalf("HasSuccessfulExecution = %v, %v", ok, err)
	}
	execs, err := repo.ListRecentExecutionsForRule(ctx, workspaceID, rule.ID, 10)
	if err != nil || len(execs) != 1 {
		t.Fatalf("ListRecentExecutionsForRule = %+v, %v", execs, err)
	}
}
