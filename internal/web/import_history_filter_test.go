package web_test

import (
	"github.com/driver005/manja/internal/store"
	"bytes"
	"fmt"
	"io"
	"mime/multipart"
	"net/http"
	"strings"
	"testing"
	"time"
)

func TestImportHistoryTypeFilter(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)
	signup(t, server.URL, client, st, "Hist Filter", fmt.Sprintf("hist-%d@manja.test", time.Now().UnixNano()), "Hist WS", "test-password")
	_, dashboard := getPage(t, client, server.URL+"/dashboard")
	csrf := csrfFromBody(t, dashboard)

	resp, body := uploadCSV(t, client, server.URL+"/companies/import", csrf, "companies.csv", "name,domain\nAcme,acme.test\n")
	if resp.StatusCode != http.StatusOK { t.Fatalf("import: status=%d body=%s", resp.StatusCode, body) }

	resp, body = getPage(t, client, server.URL+"/imports/history?type=company")
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "companies") { t.Fatalf("history: status=%d body=%s", resp.StatusCode, body) }
	resp, body = getPage(t, client, server.URL+"/imports/history?type=person")
	if resp.StatusCode != http.StatusOK { t.Fatalf("history person: status=%d", resp.StatusCode) }
	_ = st; _ = bytes.Buffer{}; _ = multipart.Writer{}; _ = io.Discard
}
