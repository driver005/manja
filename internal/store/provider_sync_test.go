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

func testProviderSyncPool(t *testing.T) (*pgxpool.Pool, *Store) {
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

func TestProviderSyncCRUDAndDuplicates(t *testing.T) {
	_, st := testProviderSyncPool(t)
	ctx := context.Background()

	id1, err := st.CreateAccount(ctx, "A User", fmt.Sprintf("ps1-%d@example.com", time.Now().UnixNano()), "hash", "WS PS1")
	if err != nil {
		t.Fatalf("create account1: %v", err)
	}
	id2, err := st.CreateAccount(ctx, "B User", fmt.Sprintf("ps2-%d@example.com", time.Now().UnixNano()), "hash", "WS PS2")
	if err != nil {
		t.Fatalf("create account2: %v", err)
	}
	ws1, ws2 := id1.Workspace.ID, id2.Workspace.ID

	// Create provider
	pid, err := st.CreateSyncProvider(ctx, SyncProvider{
		WorkspaceID:  ws1,
		ProviderType: "imap",
		Name:         "Primary IMAP",
		Enabled:      true,
		Host:         "imap.example.com",
		Port:         993,
		Username:     "user@example.com",
		Password:     "secret",
		UseTLS:       true,
	})
	if err != nil {
		t.Fatalf("create provider: %v", err)
	}

	// Get
	p, err := st.GetSyncProvider(ctx, ws1, pid)
	if err != nil {
		t.Fatalf("get provider: %v", err)
	}
	if p.ProviderType != "imap" || p.Mailbox != "INBOX" {
		t.Fatalf("unexpected provider: %+v", p)
	}

	// List workspace isolation
	providers, err := st.ListSyncProviders(ctx, ws1)
	if err != nil || len(providers) != 1 {
		t.Fatalf("list ws1: %v %d", err, len(providers))
	}
	providers2, err := st.ListSyncProviders(ctx, ws2)
	if err != nil || len(providers2) != 0 {
		t.Fatalf("list ws2: %v %d", err, len(providers2))
	}

	// Update
	if err := st.UpdateSyncProvider(ctx, ws1, pid, map[string]any{"enabled": false, "mailbox": "Sent"}); err != nil {
		t.Fatalf("update provider: %v", err)
	}
	p2, _ := st.GetSyncProvider(ctx, ws1, pid)
	if p2.Enabled || p2.Mailbox != "Sent" {
		t.Fatalf("update not applied: %+v", p2)
	}

	// Update status
	if err := st.UpdateSyncProviderStatus(ctx, pid, time.Now(), "success", "", "uid-1"); err != nil {
		t.Fatalf("update status: %v", err)
	}
	p3, _ := st.GetSyncProvider(ctx, ws1, pid)
	if p3.LastSyncStatus != "success" || p3.SyncCursor != "uid-1" {
		t.Fatalf("status not applied: %+v", p3)
	}

	// Duplicate provider
	_, err = st.CreateSyncProvider(ctx, SyncProvider{
		WorkspaceID: ws1, ProviderType: "imap", Name: "Primary IMAP", Host: "h", Port: 1, Username: "u", Password: "p",
	})
	if err == nil {
		t.Fatalf("expected duplicate error")
	}

	// Delete
	if err := st.DeleteSyncProvider(ctx, ws1, pid); err != nil {
		t.Fatalf("delete provider: %v", err)
	}
	if _, err := st.GetSyncProvider(ctx, ws1, pid); err != ErrNotFound {
		t.Fatalf("expected not found, got %v", err)
	}

	// Synced message duplicate handling
	pid2, _ := st.CreateSyncProvider(ctx, SyncProvider{
		WorkspaceID: ws1, ProviderType: "imap", Name: "IMAP2", Host: "h", Port: 1, Username: "u", Password: "p",
	})
	mid1, err := st.CreateSyncedMessage(ctx, SyncedMessage{
		WorkspaceID: ws1, ProviderID: pid2, ExternalID: "msg-1", Subject: "Hi", OccurredAt: time.Now(),
	})
	if err != nil {
		t.Fatalf("create message: %v", err)
	}
	mid2, err := st.CreateSyncedMessage(ctx, SyncedMessage{
		WorkspaceID: ws1, ProviderID: pid2, ExternalID: "msg-1", Subject: "Hi2", OccurredAt: time.Now(),
	})
	if err != nil {
		t.Fatalf("duplicate message create: %v", err)
	}
	if mid1 != mid2 {
		t.Fatalf("expected same id on duplicate, got %s vs %s", mid1, mid2)
	}
	msgs, err := st.ListSyncedMessages(ctx, ws1, 10)
	if err != nil || len(msgs) != 1 {
		t.Fatalf("list messages: %v %d", err, len(msgs))
	}
	// workspace isolation
	msgs2, _ := st.ListSyncedMessages(ctx, ws2, 10)
	if len(msgs2) != 0 {
		t.Fatalf("expected 0 messages in ws2, got %d", len(msgs2))
	}

	_ = mid1

	// Synced event duplicate handling
	eid1, err := st.CreateSyncedEvent(ctx, SyncedEvent{
		WorkspaceID: ws1, ProviderID: pid2, ExternalID: "ev-1", Title: "Meeting", StartTime: time.Now(), EndTime: time.Now().Add(time.Hour),
	})
	if err != nil {
		t.Fatalf("create event: %v", err)
	}
	eid2, err := st.CreateSyncedEvent(ctx, SyncedEvent{
		WorkspaceID: ws1, ProviderID: pid2, ExternalID: "ev-1", Title: "Meeting2", StartTime: time.Now(), EndTime: time.Now().Add(time.Hour),
	})
	if err != nil {
		t.Fatalf("duplicate event create: %v", err)
	}
	if eid1 != eid2 {
		t.Fatalf("expected same id on duplicate event")
	}
	evs, err := st.ListSyncedEvents(ctx, ws1, 10)
	if err != nil || len(evs) != 1 {
		t.Fatalf("list events: %v %d", err, len(evs))
	}
	evs2, _ := st.ListSyncedEvents(ctx, ws2, 10)
	if len(evs2) != 0 {
		t.Fatalf("expected 0 events in ws2, got %d", len(evs2))
	}
}
