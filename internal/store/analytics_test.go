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

func testAnalyticsPool(t *testing.T) (*pgxpool.Pool, *Store) {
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

func TestAnalyticsPipelineAndSummary(t *testing.T) {
	_, st := testAnalyticsPool(t)
	ctx := context.Background()

	id1, err := st.CreateAccount(ctx, "A User", fmt.Sprintf("an1-%d@example.com", time.Now().UnixNano()), "hash", "WS Analytics")
	if err != nil {
		t.Fatalf("create account1: %v", err)
	}
	id2, err := st.CreateAccount(ctx, "B User", fmt.Sprintf("an2-%d@example.com", time.Now().UnixNano()), "hash", "WS Analytics2")
	if err != nil {
		t.Fatalf("create account2: %v", err)
	}
	ws1, ws2 := id1.Workspace.ID, id2.Workspace.ID
	user1 := id1.User.ID

	// stages
	stages, err := st.ListStages(ctx, ws1)
	if err != nil || len(stages) == 0 {
		t.Fatalf("list stages: %v", err)
	}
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

	companyID, err := st.CreateCompany(ctx, ws1, user1, CompanyInput{Name: "Acme"})
	if err != nil {
		t.Fatalf("create company: %v", err)
	}

	// opportunities
	if _, err := st.CreateOpportunity(ctx, ws1, user1, OpportunityInput{Name: "Open1", CompanyID: companyID, StageID: openStage, Amount: 100}); err != nil {
		t.Fatalf("opp open: %v", err)
	}
	wonID, err := st.CreateOpportunity(ctx, ws1, user1, OpportunityInput{Name: "Won1", CompanyID: companyID, StageID: wonStage, Amount: 200})
	if err != nil {
		t.Fatalf("opp won: %v", err)
	}
	_ = wonID
	if _, err := st.CreateOpportunity(ctx, ws1, user1, OpportunityInput{Name: "Lost1", StageID: lostStage, Amount: 50}); err != nil {
		t.Fatalf("opp lost: %v", err)
	}

	// pipeline analytics
	pa, err := st.GetPipelineAnalytics(ctx, ws1)
	if err != nil {
		t.Fatalf("pipeline analytics: %v", err)
	}
	if pa.TotalOpen != 1 {
		t.Fatalf("total open = %d", pa.TotalOpen)
	}
	if pa.TotalWon != 1 {
		t.Fatalf("total won = %d", pa.TotalWon)
	}
	if pa.TotalLost != 1 {
		t.Fatalf("total lost = %d", pa.TotalLost)
	}
	if pa.TotalValue != 100 {
		t.Fatalf("total value = %v", pa.TotalValue)
	}
	if pa.WinRate != 50 {
		t.Fatalf("win rate = %v", pa.WinRate)
	}
	if pa.LossRate != 50 {
		t.Fatalf("loss rate = %v", pa.LossRate)
	}

	// empty workspace
	paEmpty, err := st.GetPipelineAnalytics(ctx, ws2)
	if err != nil {
		t.Fatalf("pipeline empty: %v", err)
	}
	if paEmpty.TotalOpen != 0 || paEmpty.TotalWon != 0 || paEmpty.TotalLost != 0 {
		t.Fatalf("empty not zero: %+v", paEmpty)
	}

	// revenue analytics
	ra, err := st.GetRevenueAnalytics(ctx, ws1, 3)
	if err != nil {
		t.Fatalf("revenue: %v", err)
	}
	if len(ra.Months) != 3 {
		t.Fatalf("months len = %d", len(ra.Months))
	}
	if ra.TotalWonValue != 200 {
		t.Fatalf("total won value = %v", ra.TotalWonValue)
	}
	if ra.TotalLostValue != 50 {
		t.Fatalf("total lost value = %v", ra.TotalLostValue)
	}
	// current month has won/lost
	found := false
	for _, m := range ra.Months {
		if m.WonCount == 1 && m.LostCount == 1 {
			found = true
		}
	}
	if !found {
		t.Fatalf("revenue month not found: %+v", ra.Months)
	}

	raEmpty, err := st.GetRevenueAnalytics(ctx, ws2, 3)
	if err != nil {
		t.Fatalf("revenue empty: %v", err)
	}
	if raEmpty.TotalWonValue != 0 || raEmpty.TotalLostValue != 0 {
		t.Fatalf("revenue empty nonzero")
	}

	// conversion funnel
	funnel, err := st.GetConversionFunnel(ctx, ws1)
	if err != nil {
		t.Fatalf("funnel: %v", err)
	}
	if len(funnel) == 0 {
		t.Fatalf("funnel empty")
	}
	// workspace isolation: ws2 funnel counts all zero
	funnel2, err := st.GetConversionFunnel(ctx, ws2)
	if err != nil {
		t.Fatalf("funnel2: %v", err)
	}
	for _, f := range funnel2 {
		if f.Count != 0 {
			t.Fatalf("ws2 funnel nonzero: %+v", f)
		}
	}

	// top companies
	tc, err := st.GetTopCompanies(ctx, ws1, 5)
	if err != nil {
		t.Fatalf("top companies: %v", err)
	}
	if len(tc) == 0 || tc[0].CompanyName != "Acme" {
		t.Fatalf("top company: %+v", tc)
	}
	if tc[0].OpenDeals != 1 || tc[0].TotalValue != 100 || tc[0].WonDeals != 1 {
		t.Fatalf("top company stats: %+v", tc[0])
	}
	tcEmpty, err := st.GetTopCompanies(ctx, ws2, 5)
	if err != nil {
		t.Fatalf("tc empty: %v", err)
	}
	if len(tcEmpty) != 0 {
		t.Fatalf("tc empty nonzero: %d", len(tcEmpty))
	}

	// top performers
	tp, err := st.GetTopPerformers(ctx, ws1, 5)
	if err != nil {
		t.Fatalf("top performers: %v", err)
	}
	if len(tp) == 0 || tp[0].OwnerID != user1 {
		t.Fatalf("top performer: %+v", tp)
	}
	if tp[0].WonDeals != 1 || tp[0].OpenDeals != 1 {
		t.Fatalf("performer stats: %+v", tp[0])
	}
	tpEmpty, err := st.GetTopPerformers(ctx, ws2, 5)
	if err != nil {
		t.Fatalf("tp empty: %v", err)
	}
	if len(tpEmpty) != 0 {
		t.Fatalf("tp empty nonzero")
	}

	// recent activity count
	rac, err := st.GetRecentActivityCount(ctx, ws1, 365)
	if err != nil {
		t.Fatalf("rac: %v", err)
	}
	if rac == 0 {
		t.Fatalf("rac zero")
	}
	rac2, err := st.GetRecentActivityCount(ctx, ws2, 365)
	if err != nil {
		t.Fatalf("rac2: %v", err)
	}
	if rac2 != 0 {
		t.Fatalf("rac2 nonzero: %d", rac2)
	}

	// overdue task
	past := time.Now().AddDate(0, 0, -2)
	if _, err := st.CreateTask(ctx, ws1, user1, TaskInput{Title: "Overdue", DueDate: &past}); err != nil {
		t.Fatalf("create task: %v", err)
	}

	summary, err := st.GetAnalyticsSummary(ctx, ws1)
	if err != nil {
		t.Fatalf("summary: %v", err)
	}
	if summary.OverdueTasks < 1 {
		t.Fatalf("overdue tasks = %d", summary.OverdueTasks)
	}
	if summary.RecentActivityCount == 0 {
		t.Fatalf("summary rac zero")
	}
	if len(summary.TopCompanies) == 0 || len(summary.TopPerformers) == 0 {
		t.Fatalf("summary top empty")
	}

	// empty workspace summary
	summaryEmpty, err := st.GetAnalyticsSummary(ctx, ws2)
	if err != nil {
		t.Fatalf("summary empty: %v", err)
	}
	if summaryEmpty.Pipeline.TotalOpen != 0 {
		t.Fatalf("summary empty pipeline nonzero")
	}
	_ = fmt.Sprintf
}
