package web_test

import (
	"github.com/driver005/manja/internal/store"
	"net/http"
	"strings"
	"testing"
)

func TestImportHistoryCSVExport(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)
	signup(t, server.URL, client, st, "Hist CSV", "hist-csv@example.com", "Hist CSV WS", "password123")
	resp, err := client.Get(server.URL + "/imports/history.csv")
	if err != nil { t.Fatalf("get: %v", err) }
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK { t.Fatalf("status=%d", resp.StatusCode) }
	buf := new(strings.Builder); b := make([]byte, 1024)
	for { n, _ := resp.Body.Read(b); if n==0 { break }; buf.Write(b[:n]) }
	if !strings.Contains(buf.String(), "created_at") { t.Fatalf("missing header: %s", buf.String()) }
	_ = st
}
