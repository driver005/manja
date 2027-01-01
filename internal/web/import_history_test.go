package web_test

import (
	"net/http"
	"testing"

	"github.com/driver005/manja/internal/store"
)

func TestImportHistoryPage(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)

	signup(t, server.URL, client, st, "Import Hist", "import-history@example.com", "Import WS", "password123")

	resp, err := client.Get(server.URL + "/imports/history")
	if err != nil { t.Fatalf("get: %v", err) }
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK { t.Fatalf("status=%d", resp.StatusCode) }
}
