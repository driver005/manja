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

func testBillingPool(t *testing.T) (*pgxpool.Pool, *Store) {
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

func TestBillingPlansAndSubscription(t *testing.T) {
	_, st := testBillingPool(t)
	ctx := context.Background()

	id1, err := st.CreateAccount(ctx, "A User", fmt.Sprintf("b1-%d@example.com", time.Now().UnixNano()), "hash", "WS B1")
	if err != nil {
		t.Fatal(err)
	}
	id2, err := st.CreateAccount(ctx, "B User", fmt.Sprintf("b2-%d@example.com", time.Now().UnixNano()), "hash", "WS B2")
	if err != nil {
		t.Fatal(err)
	}
	ws1, ws2 := id1.Workspace.ID, id2.Workspace.ID

	plans, err := st.ListBillingPlans(ctx)
	if err != nil || len(plans) < 3 {
		t.Fatalf("list plans: %v %d", err, len(plans))
	}
	var freePlan, proPlan BillingPlan
	for _, p := range plans {
		if p.Slug == "free" {
			freePlan = p
		}
		if p.Slug == "pro" {
			proPlan = p
		}
	}

	// Create subscription
	sid, err := st.CreateWorkspaceSubscription(ctx, ws1, freePlan.ID)
	if err != nil {
		t.Fatal(err)
	}
	if sid == "" {
		t.Fatal("empty id")
	}
	sub, err := st.GetWorkspaceSubscription(ctx, ws1)
	if err != nil {
		t.Fatal(err)
	}
	if sub.Plan.Slug != "free" {
		t.Fatalf("plan slug %s", sub.Plan.Slug)
	}

	// Update
	if err := st.UpdateWorkspaceSubscription(ctx, ws1, map[string]any{"plan_id": proPlan.ID, "status": "active"}); err != nil {
		t.Fatal(err)
	}
	sub2, _ := st.GetWorkspaceSubscription(ctx, ws1)
	if sub2.Plan.Slug != "pro" {
		t.Fatalf("updated plan %s", sub2.Plan.Slug)
	}

	// Cancel
	if err := st.CancelWorkspaceSubscription(ctx, ws1); err != nil {
		t.Fatal(err)
	}
	sub3, _ := st.GetWorkspaceSubscription(ctx, ws1)
	if sub3.Status != "canceled" {
		t.Fatalf("status %s", sub3.Status)
	}

	// Workspace isolation
	_, err = st.GetWorkspaceSubscription(ctx, ws2)
	if err != ErrNotFound {
		t.Fatalf("expected not found for ws2, got %v", err)
	}

	_ = fmt.Sprintf
}

func TestBillingUsageAndLimits(t *testing.T) {
	_, st := testBillingPool(t)
	ctx := context.Background()
	id, err := st.CreateAccount(ctx, "U User", fmt.Sprintf("bu-%d@example.com", time.Now().UnixNano()), "hash", "WS BU")
	if err != nil {
		t.Fatal(err)
	}
	ws := id.Workspace.ID

	plans, _ := st.ListBillingPlans(ctx)
	var freePlan BillingPlan
	for _, p := range plans {
		if p.Slug == "free" {
			freePlan = p
		}
	}
	_, err = st.CreateWorkspaceSubscription(ctx, ws, freePlan.ID)
	if err != nil {
		t.Fatal(err)
	}

	// no usage recorded -> under limit
	ok, err := st.CheckLimit(ctx, ws, "users")
	if err != nil || !ok {
		t.Fatalf("expected under limit: %v %v", ok, err)
	}

	if err := st.RecordUsage(ctx, ws, "users", 1); err != nil {
		t.Fatal(err)
	}
	v, err := st.GetUsage(ctx, ws, "users")
	if err != nil || v != 1 {
		t.Fatalf("usage %d %v", v, err)
	}
	ok2, _ := st.CheckLimit(ctx, ws, "users")
	if ok2 {
		t.Fatalf("expected at limit")
	}

	// Enterprise unlimited
	var entPlan BillingPlan
	for _, p := range plans {
		if p.Slug == "enterprise" {
			entPlan = p
		}
	}
	st.UpdateWorkspaceSubscription(ctx, ws, map[string]any{"plan_id": entPlan.ID})
	ok3, err := st.CheckLimit(ctx, ws, "users")
	if err != nil || !ok3 {
		t.Fatalf("enterprise limit %v %v", ok3, err)
	}
}
