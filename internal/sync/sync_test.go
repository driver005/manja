package sync

import (
	"bufio"
	"context"
	"net"
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"testing"
	"time"

	"github.com/driver005/manja/internal/db"
	"github.com/driver005/manja/internal/store"
)

func testSyncPool(t *testing.T) *store.Store {
	t.Helper()
	url := os.Getenv("TEST_DATABASE_URL")
	if url == "" {
		t.Skip("TEST_DATABASE_URL not set")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	pool, err := db.Open(ctx, url)
	if err != nil {
		t.Fatal(err)
	}
	if err := db.Migrate(ctx, pool); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(pool.Close)
	_ = pool
	return store.New(pool)
}

func TestSyncProviderIMAP(t *testing.T) {
	st := testSyncPool(t)
	ctx := context.Background()
	uid, err := st.CreateAccount(ctx, "U", "syncimap1798734172428@example.com", "hash", "WS")
	if err != nil {
		t.Fatal(err)
	}
	ws := uid.Workspace.ID

	// mock imap server
	ln, _ := net.Listen("tcp", "127.0.0.1:0")
	defer ln.Close()
	go func() {
		conn, _ := ln.Accept()
		defer conn.Close()
		rw := bufio.NewReadWriter(bufio.NewReader(conn), bufio.NewWriter(conn))
		rw.WriteString("* OK ready\r\n")
		rw.Flush()
		for {
			line, err := rw.ReadString('\n')
			if err != nil {
				return
			}
			line = strings.TrimSpace(line)
			if strings.Contains(line, "LOGIN") {
				rw.WriteString(strings.Fields(line)[0] + " OK login\r\n")
				rw.Flush()
			} else if strings.Contains(line, "SELECT") {
				rw.WriteString("* 1 EXISTS\r\n")
				rw.WriteString(strings.Fields(line)[0] + " OK select\r\n")
				rw.Flush()
			} else if strings.Contains(line, "UID FETCH") {
				msg := "From: a@b.com\r\nTo: c@d.com\r\nSubject: Hi\r\nDate: Mon, 01 Jan 2024 00:00:00 +0000\r\n\r\nHello"
				rw.WriteString("* 1 FETCH (UID 7 RFC822 {" + itoa(len(msg)) + "})\r\n")
				rw.WriteString(msg + "\r\n")
				rw.WriteString(strings.Fields(line)[0] + " OK fetch\r\n")
				rw.Flush()
			} else if strings.Contains(line, "LOGOUT") {
				rw.WriteString("* BYE\r\n")
				rw.WriteString(strings.Fields(line)[0] + " OK logout\r\n")
				rw.Flush()
				return
			} else {
				rw.WriteString(strings.Fields(line)[0] + " OK\r\n")
				rw.Flush()
			}
		}
	}()

	pid, err := st.CreateSyncProvider(ctx, store.SyncProvider{
		WorkspaceID: ws, ProviderType: "imap", Name: "IMAP", Enabled: true,
		Host: "127.0.0.1", Port: portOf(ln.Addr().String()), Username: "u", Password: "p", UseTLS: false,
	})
	if err != nil {
		t.Fatal(err)
	}
	p, _ := st.GetSyncProvider(ctx, ws, pid)
	if err := SyncProvider(ctx, p, st); err != nil {
		t.Fatal(err)
	}
	msgs, _ := st.ListSyncedMessages(ctx, ws, 10)
	if len(msgs) != 1 {
		t.Fatalf("expected 1 synced message, got %d", len(msgs))
	}
	pp, _ := st.GetSyncProvider(ctx, ws, pid)
	if pp.LastSyncStatus != "success" {
		t.Fatalf("status: %s %s", pp.LastSyncStatus, pp.LastSyncError)
	}
}

func TestSyncProviderCalDAV(t *testing.T) {
	st := testSyncPool(t)
	ctx := context.Background()
	uid, err := st.CreateAccount(ctx, "U2", "synccal1798734172428@example.com", "hash", "WS2")
	if err != nil {
		t.Fatal(err)
	}
	ws := uid.Workspace.ID

	ics := `BEGIN:VCALENDAR
VERSION:2.0
BEGIN:VEVENT
UID:ev1
SUMMARY:Meeting
DTSTART:20261231T162214Z
DTEND:20261231T162214Z
END:VEVENT
END:VCALENDAR`
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Write([]byte(ics))
	}))
	defer srv.Close()

	pid, err := st.CreateSyncProvider(ctx, store.SyncProvider{
		WorkspaceID: ws, ProviderType: "caldav", Name: "CAL", Enabled: true,
		Host: "127.0.0.1", Port: 80, Username: "u", Password: "p", UseTLS: false,
		CalendarURL: srv.URL,
	})
	if err != nil {
		t.Fatal(err)
	}
	p, _ := st.GetSyncProvider(ctx, ws, pid)
	if err := SyncProvider(ctx, p, st); err != nil {
		t.Fatal(err)
	}
	evs, _ := st.ListSyncedEvents(ctx, ws, 10)
	if len(evs) != 1 {
		t.Fatalf("expected 1 event, got %d", len(evs))
	}
}
