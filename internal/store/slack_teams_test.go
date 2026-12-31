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

func testSlackTeamsPool(t *testing.T) (*pgxpool.Pool, *Store) {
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

func TestSlackTeamsCRUDAndWorkspaceIsolation(t *testing.T) {
	_, st := testSlackTeamsPool(t)
	ctx := context.Background()

	id1, err := st.CreateAccount(ctx, "A User", fmt.Sprintf("st1-%d@example.com", time.Now().UnixNano()), "hash", "WS ST1")
	if err != nil {
		t.Fatalf("create account1: %v", err)
	}
	id2, err := st.CreateAccount(ctx, "B User", fmt.Sprintf("st2-%d@example.com", time.Now().UnixNano()), "hash", "WS ST2")
	if err != nil {
		t.Fatalf("create account2: %v", err)
	}
	ws1, ws2 := id1.Workspace.ID, id2.Workspace.ID

	cfgID, err := st.CreateSlackTeamsConfig(ctx, SlackTeamsConfig{
		WorkspaceID:  ws1,
		ProviderType: "slack",
		Name:         "Primary Slack",
		Enabled:      true,
		WebhookURL:   "https://hooks.example.com/abc",
		BotToken:     "xoxb-token",
		ChannelID:    "C123",
	})
	if err != nil {
		t.Fatalf("create config: %v", err)
	}

	got, err := st.GetSlackTeamsConfig(ctx, ws1, cfgID)
	if err != nil {
		t.Fatalf("get config: %v", err)
	}
	if got.ProviderType != "slack" || got.WebhookURL != "https://hooks.example.com/abc" {
		t.Fatalf("unexpected config: %+v", got)
	}
	if !got.NotifyOnNewCompany || got.NotifyOnNoteAdded {
		t.Fatalf("unexpected notify defaults: %+v", got)
	}

	// List workspace isolation
	cfgs, err := st.ListSlackTeamsConfigs(ctx, ws1)
	if err != nil || len(cfgs) != 1 {
		t.Fatalf("list ws1: %v %d", err, len(cfgs))
	}
	cfgs2, err := st.ListSlackTeamsConfigs(ctx, ws2)
	if err != nil || len(cfgs2) != 0 {
		t.Fatalf("list ws2: %v %d", err, len(cfgs2))
	}

	// Update
	err = st.UpdateSlackTeamsConfig(ctx, ws1, cfgID, map[string]any{"enabled": false, "notify_on_note_added": true})
	if err != nil {
		t.Fatalf("update config: %v", err)
	}
	got2, _ := st.GetSlackTeamsConfig(ctx, ws1, cfgID)
	if got2.Enabled || !got2.NotifyOnNoteAdded {
		t.Fatalf("update not applied: %+v", got2)
	}

	// Cross-workspace get/update/delete should fail
	if _, err := st.GetSlackTeamsConfig(ctx, ws2, cfgID); err == nil {
		t.Fatalf("expected not found cross-workspace get")
	}
	if err := st.UpdateSlackTeamsConfig(ctx, ws2, cfgID, map[string]any{"name": "x"}); err == nil {
		t.Fatalf("expected not found cross-workspace update")
	}
	if err := st.DeleteSlackTeamsConfig(ctx, ws2, cfgID); err == nil {
		t.Fatalf("expected not found cross-workspace delete")
	}

	// Message CRUD
	msgID, err := st.CreateSlackTeamsMessage(ctx, SlackTeamsMessage{
		WorkspaceID:   ws1,
		ConfigID:      cfgID,
		Channel:       "C123",
		MessageType:   "notification",
		Content:       "hello",
	})
	if err != nil {
		t.Fatalf("create message: %v", err)
	}
	msgs, err := st.ListSlackTeamsMessages(ctx, ws1, cfgID, 10)
	if err != nil || len(msgs) != 1 {
		t.Fatalf("list messages: %v %d", err, len(msgs))
	}
	if err := st.UpdateSlackTeamsMessageStatus(ctx, msgID, "sent", "ext-1", ""); err != nil {
		t.Fatalf("update status: %v", err)
	}
	msgs2, _ := st.ListSlackTeamsMessages(ctx, ws1, cfgID, 10)
	if msgs2[0].Status != "sent" || msgs2[0].ExternalMessageID != "ext-1" {
		t.Fatalf("status not updated: %+v", msgs2[0])
	}

	// workspace isolation messages
	msgs3, err := st.ListSlackTeamsMessages(ctx, ws2, cfgID, 10)
	if err != nil || len(msgs3) != 0 {
		t.Fatalf("expected no messages ws2: %v %d", err, len(msgs3))
	}

	// Delete config cascades messages
	if err := st.DeleteSlackTeamsConfig(ctx, ws1, cfgID); err != nil {
		t.Fatalf("delete config: %v", err)
	}
	msgs4, _ := st.ListSlackTeamsMessages(ctx, ws1, cfgID, 10)
	if len(msgs4) != 0 {
		t.Fatalf("expected cascade delete messages, got %d", len(msgs4))
	}
}

func TestSlackTeamsDuplicateConfig(t *testing.T) {
	_, st := testSlackTeamsPool(t)
	ctx := context.Background()
	id, err := st.CreateAccount(ctx, "A User", fmt.Sprintf("std-%d@example.com", time.Now().UnixNano()), "hash", "WS STD")
	if err != nil {
		t.Fatalf("create account: %v", err)
	}
	ws := id.Workspace.ID
	_, err = st.CreateSlackTeamsConfig(ctx, SlackTeamsConfig{WorkspaceID: ws, ProviderType: "teams", Name: "T", WebhookURL: "https://x"})
	if err != nil {
		t.Fatalf("create first: %v", err)
	}
	_, err = st.CreateSlackTeamsConfig(ctx, SlackTeamsConfig{WorkspaceID: ws, ProviderType: "teams", Name: "T", WebhookURL: "https://y"})
	if err == nil {
		t.Fatalf("expected duplicate error")
	}
}

func TestSlackTeamsUpdateMessageStatusNotFound(t *testing.T) {
	_, st := testSlackTeamsPool(t)
	ctx := context.Background()
	if err := st.UpdateSlackTeamsMessageStatus(ctx, "00000000-0000-0000-0000-000000000000", "sent", "", ""); err == nil {
		t.Fatalf("expected not found")
	}
}