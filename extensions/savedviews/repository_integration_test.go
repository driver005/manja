package savedviews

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

func savedViewsIntegrationPool(t *testing.T) *pgxpool.Pool {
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
	if _, err := pool.Exec(ctx, `CREATE SCHEMA IF NOT EXISTS ext_saved_views`); err != nil {
		t.Fatalf("create extension schema: %v", err)
	}
	tx, err := pool.Begin(ctx)
	if err != nil {
		t.Fatalf("begin migration: %v", err)
	}
	defer func() { _ = tx.Rollback(ctx) }()
	if _, err := tx.Exec(ctx, `SET LOCAL search_path TO ext_saved_views`); err != nil {
		t.Fatalf("scope migration: %v", err)
	}
	var tableExists bool
	if err := tx.QueryRow(ctx, `SELECT to_regclass('ext_saved_views.saved_views') IS NOT NULL`).Scan(&tableExists); err != nil {
		t.Fatalf("check saved_views table: %v", err)
	}
	if !tableExists {
		if _, err := tx.Exec(ctx, migrationSQL, pgx.QueryExecModeSimpleProtocol); err != nil {
			t.Fatalf("apply initial migration: %v", err)
		}
	}
	if _, err := tx.Exec(ctx, richFiltersMigrationSQL, pgx.QueryExecModeSimpleProtocol); err != nil {
		t.Fatalf("apply rich filters migration: %v", err)
	}
	if err := tx.Commit(ctx); err != nil {
		t.Fatalf("commit migration: %v", err)
	}
	return pool
}

func randomSavedViewUUID(t *testing.T) string {
	t.Helper()
	var b [16]byte
	if _, err := rand.Read(b[:]); err != nil {
		t.Fatalf("random uuid: %v", err)
	}
	b[6] = (b[6] & 0x0f) | 0x40
	b[8] = (b[8] & 0x3f) | 0x80
	return fmt.Sprintf("%x-%x-%x-%x-%x", b[0:4], b[4:6], b[6:8], b[8:10], b[10:16])
}

func TestSQLRepositoryFiltersRoundTripAndIsolation(t *testing.T) {
	pool := savedViewsIntegrationPool(t)
	ctx := context.Background()
	repo := NewSQLRepository(pool)
	workspaceA := randomSavedViewUUID(t)
	workspaceB := randomSavedViewUUID(t)
	userA := randomSavedViewUUID(t)
	userB := randomSavedViewUUID(t)
	suffix := randomSavedViewUUID(t)[:8]

	minEmployees := 25
	hasOpen := true
	minAmount := 1000.5
	maxAmount := 9000.0
	view, err := repo.Create(ctx, View{
		WorkspaceID: workspaceA, OwnerID: userA, Name: "Big software " + suffix,
		EntityType: "company", Search: "acme", Sort: "pipeline_desc", Shared: false,
		Filters: Filters{
			Industry: "Software", City: "Paris", Country: "France",
			MinEmployees: &minEmployees, HasOpenOpportunities: &hasOpen,
		},
	})
	if err != nil {
		t.Fatalf("Create: %v", err)
	}
	t.Cleanup(func() {
		_, _ = repo.DeleteOwned(context.Background(), workspaceA, userA, view.ID)
	})
	if view.ID == "" || view.Filters.Industry != "Software" || view.Filters.MinEmployees == nil || *view.Filters.MinEmployees != 25 ||
		view.Filters.HasOpenOpportunities == nil || !*view.Filters.HasOpenOpportunities {
		t.Fatalf("created view = %+v", view)
	}

	got, err := repo.GetForUser(ctx, workspaceA, userA, view.ID)
	if err != nil {
		t.Fatalf("GetForUser(owner): %v", err)
	}
	if got.Filters.Industry != "Software" || got.Filters.City != "Paris" || got.Filters.Country != "France" ||
		got.Filters.MinEmployees == nil || *got.Filters.MinEmployees != 25 {
		t.Fatalf("round-tripped filters = %+v", got.Filters)
	}
	if _, err := repo.GetForUser(ctx, workspaceA, userB, view.ID); !errors.Is(err, ErrNotFound) {
		t.Fatalf("private view visible to other user: %v", err)
	}
	if _, err := repo.GetForUser(ctx, workspaceB, userA, view.ID); !errors.Is(err, ErrNotFound) {
		t.Fatalf("cross-workspace view visible: %v", err)
	}

	// Non-owner and wrong-workspace updates are rejected and do not mutate.
	if ok, err := repo.UpdateOwned(ctx, workspaceA, userB, view.ID, View{
		OwnerID: userB, Name: "Stolen", EntityType: "person", Sort: "newest",
	}); err != nil || ok {
		t.Fatalf("other-user update = ok %v, err %v", ok, err)
	}
	if ok, err := repo.UpdateOwned(ctx, workspaceB, userA, view.ID, View{
		OwnerID: userA, Name: "Stolen", EntityType: "person", Sort: "newest",
	}); err != nil || ok {
		t.Fatalf("cross-workspace update = ok %v, err %v", ok, err)
	}

	// Owner update changes filters and share visibility.
	updatedTest, err := repo.UpdateOwned(ctx, workspaceA, userA, view.ID, View{
		WorkspaceID: workspaceA, OwnerID: userA, Name: "Shared deals " + suffix,
		EntityType: "opportunity", Search: "renewal", Sort: "amount_desc", Shared: true,
		Filters: Filters{
			StageName: "Negotiation", OwnerID: userB, CompanyID: workspaceB,
			Status: "open", CloseDateFrom: "2026-01-01", CloseDateTo: "2026-12-31",
			MinAmount: &minAmount, MaxAmount: &maxAmount,
		},
	})
	if err != nil || !updatedTest {
		t.Fatalf("UpdateOwned = ok %v, err %v", updatedTest, err)
	}
	shared, err := repo.GetForUser(ctx, workspaceA, userB, view.ID)
	if err != nil {
		t.Fatalf("shared GetForUser(other): %v", err)
	}
	if shared.Name != "Shared deals "+suffix || shared.EntityType != "opportunity" || !shared.Shared ||
		shared.Filters.StageName != "Negotiation" || shared.Filters.Status != "open" ||
		shared.Filters.MinAmount == nil || *shared.Filters.MinAmount != minAmount ||
		shared.Filters.CloseDateFrom != "2026-01-01" {
		t.Fatalf("updated shared view = %+v", shared)
	}
	list, err := repo.ListForUser(ctx, workspaceA, userB)
	if err != nil {
		t.Fatalf("ListForUser(other): %v", err)
	}
	found := false
	for _, candidate := range list {
		if candidate.ID == view.ID {
			found = true
		}
	}
	if !found {
		t.Fatal("shared view missing from other user's list")
	}
	otherWorkspaceList, err := repo.ListForUser(ctx, workspaceB, userB)
	if err != nil {
		t.Fatalf("ListForUser(other workspace): %v", err)
	}
	if len(otherWorkspaceList) != 0 {
		t.Fatalf("cross-workspace list leaked views: %+v", otherWorkspaceList)
	}

	// Duplicate names for the same owner are rejected on create and update.
	second, err := repo.Create(ctx, View{
		WorkspaceID: workspaceA, OwnerID: userA, Name: "Second " + suffix,
		EntityType: "person", Sort: "name_asc",
	})
	if err != nil {
		t.Fatalf("Create(second): %v", err)
	}
	t.Cleanup(func() {
		_, _ = repo.DeleteOwned(context.Background(), workspaceA, userA, second.ID)
	})
	if _, err := repo.Create(ctx, View{
		WorkspaceID: workspaceA, OwnerID: userA, Name: "second " + suffix,
		EntityType: "person", Sort: "name_asc",
	}); !errors.Is(err, ErrDuplicateName) {
		t.Fatalf("duplicate Create error = %v, want ErrDuplicateName", err)
	}
	if ok, err := repo.UpdateOwned(ctx, workspaceA, userA, second.ID, View{
		WorkspaceID: workspaceA, OwnerID: userA, Name: shared.Name,
		EntityType: "person", Sort: "name_asc",
	}); !errors.Is(err, ErrDuplicateName) || ok {
		t.Fatalf("duplicate UpdateOwned = ok %v, err %v, want ErrDuplicateName", ok, err)
	}

	if ok, err := repo.DeleteOwned(ctx, workspaceA, userB, view.ID); err != nil || ok {
		t.Fatalf("non-owner DeleteOwned = ok %v, err %v", ok, err)
	}
	if ok, err := repo.DeleteOwned(ctx, workspaceA, userA, view.ID); err != nil || !ok {
		t.Fatalf("owner DeleteOwned = ok %v, err %v", ok, err)
	}
}
