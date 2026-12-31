package store

import (
	"context"
	"encoding/csv"
	"fmt"
	"os"
	"strings"
	"testing"
	"time"

	"github.com/driver005/manja/internal/db"
	"github.com/jackc/pgx/v5/pgxpool"
)

func testAuditPool(t *testing.T) (*pgxpool.Pool, *Store) {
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

func TestAuditEventCRUDAndFilters(t *testing.T) {
	_, st := testAuditPool(t)
	ctx := context.Background()

	id1, err := st.CreateAccount(ctx, "A User", fmt.Sprintf("aud1-%d@example.com", time.Now().UnixNano()), "hash", "WS Audit1")
	if err != nil {
		t.Fatalf("create account1: %v", err)
	}
	id2, err := st.CreateAccount(ctx, "B User", fmt.Sprintf("aud2-%d@example.com", time.Now().UnixNano()), "hash", "WS Audit2")
	if err != nil {
		t.Fatalf("create account2: %v", err)
	}
	ws1, ws2 := id1.Workspace.ID, id2.Workspace.ID
	user1 := id1.User.ID
	user2 := id2.User.ID

	before := map[string]any{"name": "old"}
	after := map[string]any{"name": "new"}

	eid1, err := st.CreateAuditEvent(ctx, ws1, user1, "Alice", "update", "company", "comp-1", "Acme", before, after, "1.2.3.4", "ua1")
	if err != nil {
		t.Fatalf("create audit1: %v", err)
	}
	eid2, err := st.CreateAuditEvent(ctx, ws1, "", "System", "create", "person", "pers-1", "Bob", nil, map[string]any{"x": 1}, "", "")
	if err != nil {
		t.Fatalf("create audit2: %v", err)
	}
	// different workspace
	if _, err := st.CreateAuditEvent(ctx, ws2, user2, "Bob", "delete", "company", "comp-2", "Other", nil, nil, "", ""); err != nil {
		t.Fatalf("create audit3: %v", err)
	}

	// list all ws1
	events, total, err := st.ListAuditEvents(ctx, ws1, AuditEventFilter{}, 50, 0)
	if err != nil {
		t.Fatalf("list all: %v", err)
	}
	if total != 2 {
		t.Fatalf("total = %d", total)
	}
	if len(events) != 2 {
		t.Fatalf("len = %d", len(events))
	}

	// find eid1
	var found *AuditEvent
	for i := range events {
		if events[i].ID == eid1 {
			found = &events[i]
		}
	}
	if found == nil {
		t.Fatalf("eid1 not found")
	}
	if found.ActorID != user1 || found.ActorName != "Alice" || found.Action != "update" || found.EntityType != "company" || found.EntityID != "comp-1" || found.EntityName != "Acme" {
		t.Fatalf("fields mismatch: %+v", found)
	}
	if found.BeforeSnapshot["name"] != "old" || found.AfterSnapshot["name"] != "new" {
		t.Fatalf("snapshots mismatch: %+v", found)
	}
	if found.IPAddress != "1.2.3.4" || found.UserAgent != "ua1" {
		t.Fatalf("ip/ua mismatch")
	}

	// filter by actor
	evs, total, err := st.ListAuditEvents(ctx, ws1, AuditEventFilter{ActorID: user1}, 50, 0)
	if err != nil {
		t.Fatalf("filter actor: %v", err)
	}
	if total != 1 || len(evs) != 1 || evs[0].ID != eid1 {
		t.Fatalf("actor filter: total=%d len=%d", total, len(evs))
	}

	// filter by entity type
	evs, total, err = st.ListAuditEvents(ctx, ws1, AuditEventFilter{EntityType: "person"}, 50, 0)
	if err != nil || total != 1 || evs[0].ID != eid2 {
		t.Fatalf("entitytype filter: %v total=%d", err, total)
	}

	// filter by action
	evs, total, err = st.ListAuditEvents(ctx, ws1, AuditEventFilter{Action: "create"}, 50, 0)
	if err != nil || total != 1 || evs[0].ID != eid2 {
		t.Fatalf("action filter: %v total=%d", err, total)
	}

	// search
	evs, total, err = st.ListAuditEvents(ctx, ws1, AuditEventFilter{Search: "Alice"}, 50, 0)
	if err != nil || total != 1 || evs[0].ID != eid1 {
		t.Fatalf("search actor: %v total=%d", err, total)
	}
	evs, total, err = st.ListAuditEvents(ctx, ws1, AuditEventFilter{Search: "Acme"}, 50, 0)
	if err != nil || total != 1 || evs[0].ID != eid1 {
		t.Fatalf("search entity: %v total=%d", err, total)
	}

	// date range
	now := time.Now()
	evs, total, err = st.ListAuditEvents(ctx, ws1, AuditEventFilter{DateFrom: now.Add(-time.Hour).Format(time.RFC3339), DateTo: now.Add(time.Hour).Format(time.RFC3339)}, 50, 0)
	if err != nil || total != 2 {
		t.Fatalf("date filter: %v total=%d", err, total)
	}

	// workspace isolation
	evs, total, err = st.ListAuditEvents(ctx, ws2, AuditEventFilter{}, 50, 0)
	if err != nil || total != 1 {
		t.Fatalf("ws2: %v total=%d", err, total)
	}
	_ = evs

	// pagination
	evs, total, err = st.ListAuditEvents(ctx, ws1, AuditEventFilter{}, 1, 0)
	if err != nil || total != 2 || len(evs) != 1 {
		t.Fatalf("page1: %v total=%d len=%d", err, total, len(evs))
	}
	evs, total, err = st.ListAuditEvents(ctx, ws1, AuditEventFilter{}, 1, 1)
	if err != nil || total != 2 || len(evs) != 1 {
		t.Fatalf("page2: %v total=%d len=%d", err, total, len(evs))
	}

	// CSV export
	csvStr, err := st.ExportAuditEventsCSV(ctx, ws1, AuditEventFilter{})
	if err != nil {
		t.Fatalf("csv: %v", err)
	}
	if !strings.Contains(csvStr, "id,workspace_id") {
		t.Fatalf("csv header missing: %s", csvStr)
	}
	r := csv.NewReader(strings.NewReader(csvStr))
	records, err := r.ReadAll()
	if err != nil {
		t.Fatalf("parse csv: %v", err)
	}
	// header + 2 rows
	if len(records) != 3 {
		t.Fatalf("csv rows = %d", len(records))
	}
	// find eid1 row and check snapshot json present
	foundCSV := false
	for _, rec := range records[1:] {
		if rec[0] == eid1 {
			foundCSV = true
			if !strings.Contains(rec[8], "old") {
				t.Fatalf("before snapshot csv: %s", rec[8])
			}
			if !strings.Contains(rec[9], "new") {
				t.Fatalf("after snapshot csv: %s", rec[9])
			}
		}
	}
	if !foundCSV {
		t.Fatalf("eid1 not in csv")
	}

	// workspace isolation in csv
	csv2, err := st.ExportAuditEventsCSV(ctx, ws2, AuditEventFilter{})
	if err != nil {
		t.Fatalf("csv2: %v", err)
	}
	r2 := csv.NewReader(strings.NewReader(csv2))
	recs2, _ := r2.ReadAll()
	if len(recs2) != 2 { // header + 1
		t.Fatalf("csv2 rows = %d", len(recs2))
	}

	_ = fmt.Sprintf
}
