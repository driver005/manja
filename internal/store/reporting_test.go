package store

import (
	"context"
	"fmt"
	"os"
	"testing"
	"time"

	"github.com/driver005/manja/internal/db"
	"github.com/jackc/pgx/v5/pgxpool"
)

func testReportingPool(t *testing.T) (*pgxpool.Pool, *Store) {
	t.Helper()
	databaseURL := os.Getenv("TEST_DATABASE_URL")
	if databaseURL == "" {
		t.Skip("TEST_DATABASE_URL not set; skipping PostgreSQL integration test")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	pool, err := db.Open(ctx, databaseURL)
	if err != nil {
		t.Fatalf("open test database: %v", err)
	}
	if err := db.Migrate(ctx, pool); err != nil {
		t.Fatalf("migrate test database: %v", err)
	}
	t.Cleanup(pool.Close)
	return pool, New(pool)
}

func TestReportingCRUDAndFilters(t *testing.T) {
	_, st := testReportingPool(t)
	ctx := context.Background()

	id1, err := st.CreateAccount(ctx, "Rep User1", fmt.Sprintf("rep1-%d@example.com", time.Now().UnixNano()), "hash", "WS Rep1")
	if err != nil {
		t.Fatalf("create account1: %v", err)
	}
	id2, err := st.CreateAccount(ctx, "Rep User2", fmt.Sprintf("rep2-%d@example.com", time.Now().UnixNano()), "hash", "WS Rep2")
	if err != nil {
		t.Fatalf("create account2: %v", err)
	}
	ws1, ws2 := id1.Workspace.ID, id2.Workspace.ID
	user1 := id1.User.ID

	sched := "0 0 * * *"
	defID, err := st.CreateReportDefinition(ctx, ReportDefinition{
		WorkspaceID: ws1,
		Name:        "Pipeline Report",
		Description: "desc",
		ReportType:  "pipeline_summary",
		Config:      map[string]any{"months": float64(3)},
		Schedule:    sched,
		Enabled:     true,
		CreatedBy:   user1,
	})
	if err != nil {
		t.Fatalf("create def: %v", err)
	}

	// get
	rd, err := st.GetReportDefinition(ctx, ws1, defID)
	if err != nil {
		t.Fatalf("get def: %v", err)
	}
	if rd.Name != "Pipeline Report" || rd.ReportType != "pipeline_summary" {
		t.Fatalf("def mismatch: %+v", rd)
	}
	if rd.Schedule != sched {
		t.Fatalf("schedule mismatch: %q", rd.Schedule)
	}
	if rd.CreatedByName != "Rep User1" {
		t.Fatalf("created by name: %q", rd.CreatedByName)
	}

	// workspace isolation get
	if _, err := st.GetReportDefinition(ctx, ws2, defID); err == nil {
		t.Fatalf("expected not found in other workspace")
	}

	// list filter
	defs, err := st.ListReportDefinitions(ctx, ws1, ReportFilter{ReportType: "pipeline_summary"})
	if err != nil || len(defs) == 0 {
		t.Fatalf("list defs: %v %d", err, len(defs))
	}
	defs2, err := st.ListReportDefinitions(ctx, ws1, ReportFilter{CreatedBy: user1})
	if err != nil || len(defs2) == 0 {
		t.Fatalf("list by creator: %v %d", err, len(defs2))
	}
	defsEmpty, err := st.ListReportDefinitions(ctx, ws2, ReportFilter{})
	if err != nil {
		t.Fatalf("list ws2: %v", err)
	}
	if len(defsEmpty) != 0 {
		t.Fatalf("ws2 defs nonzero: %d", len(defsEmpty))
	}

	// update
	if err := st.UpdateReportDefinition(ctx, ws1, defID, map[string]any{"name": "Updated", "enabled": false, "schedule": ""}); err != nil {
		t.Fatalf("update: %v", err)
	}
	rd2, _ := st.GetReportDefinition(ctx, ws1, defID)
	if rd2.Name != "Updated" || rd2.Enabled {
		t.Fatalf("update not applied: %+v", rd2)
	}
	if rd2.Schedule != "" {
		t.Fatalf("schedule not cleared: %q", rd2.Schedule)
	}

	// scheduled reports: none now (disabled)
	scheds, err := st.GetScheduledReports(ctx)
	if err != nil {
		t.Fatalf("scheduled: %v", err)
	}
	_ = scheds

	// re-enable with schedule for scheduled test
	st.UpdateReportDefinition(ctx, ws1, defID, map[string]any{"enabled": true, "schedule": "0 0 * * *"})

	scheds2, err := st.GetScheduledReports(ctx)
	if err != nil {
		t.Fatalf("scheduled2: %v", err)
	}
	found := false
	for _, r := range scheds2 {
		if r.ID == defID {
			found = true
		}
	}
	if !found {
		t.Fatalf("scheduled report not found")
	}

	// report runs
	runID, err := st.CreateReportRun(ctx, ReportRun{WorkspaceID: ws1, ReportID: defID, Status: "pending"})
	if err != nil {
		t.Fatalf("create run: %v", err)
	}
	run, err := st.GetReportRun(ctx, ws1, runID)
	if err != nil {
		t.Fatalf("get run: %v", err)
	}
	if run.Status != "pending" {
		t.Fatalf("status: %q", run.Status)
	}
	if run.ReportName != "Updated" {
		t.Fatalf("report name: %q", run.ReportName)
	}

	// update run
	if err := st.UpdateReportRun(ctx, ws1, runID, map[string]any{"status": "running", "started_at": time.Now()}); err != nil {
		t.Fatalf("update running: %v", err)
	}
	run2, _ := st.GetReportRun(ctx, ws1, runID)
	if run2.Status != "running" || run2.StartedAt == nil {
		t.Fatalf("running not updated: %+v", run2)
	}

	res := map[string]any{"total": float64(5)}
	if err := st.UpdateReportRun(ctx, ws1, runID, map[string]any{"status": "completed", "result": res, "completed_at": time.Now()}); err != nil {
		t.Fatalf("update completed: %v", err)
	}
	run3, _ := st.GetReportRun(ctx, ws1, runID)
	if run3.Status != "completed" || run3.Result == nil || run3.CompletedAt == nil {
		t.Fatalf("completed not updated: %+v", run3)
	}
	if v, _ := run3.Result["total"].(float64); v != 5 {
		t.Fatalf("result mismatch: %+v", run3.Result)
	}

	// failed run
	runID2, _ := st.CreateReportRun(ctx, ReportRun{WorkspaceID: ws1, ReportID: defID, Status: "pending"})
	st.UpdateReportRun(ctx, ws1, runID2, map[string]any{"status": "failed", "error_message": "boom", "completed_at": time.Now()})
	run4, _ := st.GetReportRun(ctx, ws1, runID2)
	if run4.Status != "failed" || run4.ErrorMessage != "boom" {
		t.Fatalf("failed run: %+v", run4)
	}

	// list runs
	runs, err := st.ListReportRuns(ctx, ws1, defID)
	if err != nil || len(runs) < 2 {
		t.Fatalf("list runs: %v %d", err, len(runs))
	}

	// delete
	if err := st.DeleteReportDefinition(ctx, ws1, defID); err != nil {
		t.Fatalf("delete: %v", err)
	}
	if _, err := st.GetReportDefinition(ctx, ws1, defID); err == nil {
		t.Fatalf("expected not found after delete")
	}
}

func TestReportingGenerateData(t *testing.T) {
	_, st := testReportingPool(t)
	ctx := context.Background()

	id1, err := st.CreateAccount(ctx, "Gen User", fmt.Sprintf("gen-%d@example.com", time.Now().UnixNano()), "hash", "WS Gen")
	if err != nil {
		t.Fatalf("create account: %v", err)
	}
	ws := id1.Workspace.ID
	user := id1.User.ID

	stages, _ := st.ListStages(ctx, ws)
	var openStage, wonStage, lostStage string
	for _, s := range stages {
		if s.IsWon {
			wonStage = s.ID
		} else if s.IsLost {
			lostStage = s.ID
		} else if openStage == "" {
			openStage = s.ID
		}
	}
	companyID, _ := st.CreateCompany(ctx, ws, user, CompanyInput{Name: "Acme"})
	st.CreateOpportunity(ctx, ws, user, OpportunityInput{Name: "Open1", CompanyID: companyID, StageID: openStage, Amount: 100})
	st.CreateOpportunity(ctx, ws, user, OpportunityInput{Name: "Won1", CompanyID: companyID, StageID: wonStage, Amount: 200})
	st.CreateOpportunity(ctx, ws, user, OpportunityInput{Name: "Lost1", StageID: lostStage, Amount: 50})

	for _, rt := range []string{"pipeline_summary", "revenue_by_month", "conversion_funnel", "top_companies", "top_performers", "activity_summary"} {
		data, err := st.GenerateReportData(ctx, ws, rt, map[string]any{"limit": float64(5), "months": float64(3)})
		if err != nil {
			t.Fatalf("generate %s: %v", rt, err)
		}
		if data == nil {
			t.Fatalf("nil data for %s", rt)
		}
	}
	// custom
	data, err := st.GenerateReportData(ctx, ws, "custom", nil)
	if err != nil || data == nil {
		t.Fatalf("custom: %v", err)
	}
	// unknown
	if _, err := st.GenerateReportData(ctx, ws, "nope", nil); err == nil {
		t.Fatalf("expected error for unknown type")
	}
}

func TestReportingWorkspaceIsolationRuns(t *testing.T) {
	_, st := testReportingPool(t)
	ctx := context.Background()
	id1, _ := st.CreateAccount(ctx, "U1", fmt.Sprintf("wi1-%d@example.com", time.Now().UnixNano()), "hash", "WSWI1")
	id2, _ := st.CreateAccount(ctx, "U2", fmt.Sprintf("wi2-%d@example.com", time.Now().UnixNano()), "hash", "WSWI2")
	ws1, ws2 := id1.Workspace.ID, id2.Workspace.ID
	user1 := id1.User.ID
	defID, _ := st.CreateReportDefinition(ctx, ReportDefinition{WorkspaceID: ws1, Name: "R", ReportType: "activity_summary", CreatedBy: user1})
	runID, _ := st.CreateReportRun(ctx, ReportRun{WorkspaceID: ws1, ReportID: defID, Status: "pending"})
	// run not visible in ws2
	if _, err := st.GetReportRun(ctx, ws2, runID); err == nil {
		t.Fatalf("run visible in other workspace")
	}
	runs, _ := st.ListReportRuns(ctx, ws2, defID)
	if len(runs) != 0 {
		t.Fatalf("runs listed in other workspace: %d", len(runs))
	}
}
