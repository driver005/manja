package workflows

import (
	"context"
	"crypto/rand"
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
	if _, err := pool.Exec(ctx, `CREATE SCHEMA IF NOT EXISTS ext_workflows`); err != nil {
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
