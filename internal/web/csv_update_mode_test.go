package web_test

import (
	"bytes"
	"context"
	"fmt"
	"io"
	"mime/multipart"
	"net/http"
	"strings"
	"testing"
	"time"

	"github.com/driver005/manja/internal/store"
)

func TestCSVUpdateModeAndHistoryPage(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)
	signup(t, server.URL, client, st, "CSV Upsert", fmt.Sprintf("csv-upsert-%d@manja.test", time.Now().UnixNano()), "CSV Upsert Co", "test-password")
	_, dashboard := getPage(t, client, server.URL+"/dashboard")
	csrf := csrfFromBody(t, dashboard)

	resp, body := uploadCSV(t, client, server.URL+"/companies/import", csrf, "companies.csv", "name,domain,industry\nAcme,acme.test,Old\n")
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Imported 1 company.") { t.Fatalf("create: status=%d body=%s", resp.StatusCode, body) }

	// update mode
	var buf bytes.Buffer
	w := multipart.NewWriter(&buf)
	_ = w.WriteField("csrf_token", csrf)
	_ = w.WriteField("mode", "update")
	part, _ := w.CreateFormFile("file", "companies.csv")
	_, _ = io.WriteString(part, "name,domain,industry\nAcme,acme.test,New\n")
	_ = w.Close()
	req, _ := http.NewRequest(http.MethodPost, server.URL+"/companies/import", &buf)
	req.Header.Set("Content-Type", w.FormDataContentType())
	resp, err := client.Do(req)
	if err != nil { t.Fatalf("post: %v", err) }
	body = readBody(t, resp)
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Updated 1 company.") { t.Fatalf("update: status=%d body=%s", resp.StatusCode, body) }

	var industry string
	if err := pool.QueryRow(context.Background(), `SELECT industry FROM companies WHERE domain='acme.test' LIMIT 1`).Scan(&industry); err != nil { t.Fatalf("query: %v", err) }
	if industry != "New" { t.Fatalf("industry=%q", industry) }

	resp, body = getPage(t, client, server.URL+"/imports/history")
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Import history") { t.Fatalf("history: status=%d", resp.StatusCode) }
	_ = st
}
