package store

import (
	"context"
	"fmt"
	"os"
	"time"
	"testing"

	"github.com/driver005/manja/internal/db"
	"github.com/jackc/pgx/v5/pgxpool"
)

func testNotifPool(t *testing.T) (*pgxpool.Pool, *Store) {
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

func TestNotificationCRUDAndIsolation(t *testing.T) {
	_, st := testNotifPool(t)
	ctx := context.Background()

	id1, err := st.CreateAccount(ctx, "User One", fmt.Sprintf("notif1-%d@example.com", time.Now().UnixNano()), "hash", "WS One")
	if err != nil {
		t.Fatalf("create account1: %v", err)
	}
	id2, err := st.CreateAccount(ctx, "User Two", fmt.Sprintf("notif2-%d@example.com", time.Now().UnixNano()), "hash", "WS Two")
	if err != nil {
		t.Fatalf("create account2: %v", err)
	}

	n1, err := st.CreateNotification(ctx, id1.Workspace.ID, id1.User.ID, "system", "Hello", "body", "/x")
	if err != nil {
		t.Fatalf("create notif: %v", err)
	}
	if _, err := st.CreateNotification(ctx, id2.Workspace.ID, id2.User.ID, "system", "Other", "", ""); err != nil {
		t.Fatalf("create notif2: %v", err)
	}

	// unread count
	c, err := st.UnreadNotificationCount(ctx, id1.Workspace.ID, id1.User.ID)
	if err != nil || c != 1 {
		t.Fatalf("unread count = %d, err %v", c, err)
	}

	// list
	list, err := st.ListNotifications(ctx, id1.Workspace.ID, id1.User.ID, false, 10)
	if err != nil || len(list) != 1 {
		t.Fatalf("list len = %d, err %v", len(list), err)
	}
	if list[0].Title != "Hello" || list[0].ReadAt != nil {
		t.Fatalf("unexpected notif: %+v", list[0])
	}

	// isolation: workspace2 user cannot see
	list2, err := st.ListNotifications(ctx, id1.Workspace.ID, id2.User.ID, false, 10)
	if err != nil {
		t.Fatalf("list iso: %v", err)
	}
	if len(list2) != 0 {
		t.Fatalf("expected 0, got %d", len(list2))
	}

	// mark read
	if err := st.MarkNotificationRead(ctx, id1.Workspace.ID, id1.User.ID, n1); err != nil {
		t.Fatalf("mark read: %v", err)
	}
	c, _ = st.UnreadNotificationCount(ctx, id1.Workspace.ID, id1.User.ID)
	if c != 0 {
		t.Fatalf("unread after read = %d", c)
	}
	// idempotent / not found for wrong user
	if err := st.MarkNotificationRead(ctx, id1.Workspace.ID, id2.User.ID, n1); err != ErrNotFound {
		t.Fatalf("expected not found, got %v", err)
	}

	// mark all read (create another unread)
	if _, err := st.CreateNotification(ctx, id1.Workspace.ID, id1.User.ID, "mention", "Second", "", ""); err != nil {
		t.Fatalf("create2: %v", err)
	}
	if err := st.MarkAllNotificationsRead(ctx, id1.Workspace.ID, id1.User.ID); err != nil {
		t.Fatalf("mark all: %v", err)
	}
	c, _ = st.UnreadNotificationCount(ctx, id1.Workspace.ID, id1.User.ID)
	if c != 0 {
		t.Fatalf("unread after all = %d", c)
	}

	// unread only filter
	if _, err := st.CreateNotification(ctx, id1.Workspace.ID, id1.User.ID, "system", "Third", "", ""); err != nil {
		t.Fatalf("create3: %v", err)
	}
	unread, err := st.ListNotifications(ctx, id1.Workspace.ID, id1.User.ID, true, 10)
	if err != nil || len(unread) != 1 {
		t.Fatalf("unread list len = %d, err %v", len(unread), err)
	}

	// delete
	if err := st.DeleteNotification(ctx, id1.Workspace.ID, id1.User.ID, unread[0].ID); err != nil {
		t.Fatalf("delete: %v", err)
	}
	if err := st.DeleteNotification(ctx, id1.Workspace.ID, id2.User.ID, unread[0].ID); err != ErrNotFound {
		t.Fatalf("delete iso expected not found, got %v", err)
	}

}
