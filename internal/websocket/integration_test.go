package websocket

import (
	"context"
	"fmt"
	"net/http"
	"net/http/httptest"
	"os"
	"testing"
	"time"

	"github.com/driver005/manja/internal/auth"
	"github.com/driver005/manja/internal/db"
	"github.com/driver005/manja/internal/store"
	gw "github.com/gorilla/websocket"
)

func TestWSIntegrationUnauthorized(t *testing.T) {
	databaseURL := os.Getenv("TEST_DATABASE_URL")
	if databaseURL == "" {
		t.Skip("TEST_DATABASE_URL not set")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	pool, err := db.Open(ctx, databaseURL)
	if err != nil {
		t.Fatalf("open db: %v", err)
	}
	defer pool.Close()
	if err := db.Migrate(ctx, pool); err != nil {
		t.Fatalf("migrate: %v", err)
	}
	st := store.New(pool)
	hub := NewHub()
	ts := httptest.NewServer(Handler(hub, st))
	defer ts.Close()

	r, err := http.Get(ts.URL + "/ws")
	if err != nil {
		t.Fatal(err)
	}
	defer r.Body.Close()
	if r.StatusCode != http.StatusUnauthorized {
		t.Fatalf("expected 401, got %d", r.StatusCode)
	}
}

func TestWSIntegrationDial(t *testing.T) {
	databaseURL := os.Getenv("TEST_DATABASE_URL")
	if databaseURL == "" {
		t.Skip("TEST_DATABASE_URL not set")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	pool, err := db.Open(ctx, databaseURL)
	if err != nil {
		t.Fatalf("open db: %v", err)
	}
	defer pool.Close()
	if err := db.Migrate(ctx, pool); err != nil {
		t.Fatalf("migrate: %v", err)
	}
	st := store.New(pool)
	hash, err := auth.HashPassword("test-password")
	if err != nil {
		t.Fatal(err)
	}
	id, err := st.CreateAccount(ctx, "WS User", fmt.Sprintf("ws-%d@manja.test", time.Now().UnixNano()), hash, "WS Workspace")
	if err != nil {
		t.Fatalf("create account: %v", err)
	}
	token, _, err := st.CreateSession(ctx, id.User.ID, id.Workspace.ID, time.Hour)
	if err != nil {
		t.Fatalf("create session: %v", err)
	}

	hub := NewHub()
	ts := httptest.NewServer(Handler(hub, st))
	defer ts.Close()

	header := http.Header{}
	header.Add("Cookie", "manja_session="+token)
	wsURL := "ws://" + ts.URL[len("http://"):] + "/ws"
	conn, _, err := gw.DefaultDialer.Dial(wsURL, header)
	if err != nil {
		t.Fatalf("dial: %v", err)
	}
	defer conn.Close()

	if err := conn.WriteJSON(map[string]any{"type": "user.presence", "payload": map[string]any{"status": "joined"}}); err != nil {
		t.Fatalf("write: %v", err)
	}
	time.Sleep(100 * time.Millisecond)
	if hub.TotalClients() != 1 {
		t.Fatalf("expected 1 client, got %d", hub.TotalClients())
	}
}
