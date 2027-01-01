package web_test

import (
	"github.com/driver005/manja/internal/store"
	"bytes"
	"context"
	"fmt"
	"io"
	"mime/multipart"
	"net/http"
	"strings"
	"testing"
	"time"
)

func TestCSVUpsertMode(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)
	signup(t, server.URL, client, st, "CSV Upsert2", fmt.Sprintf("csv-upsert2-%d@manja.test", time.Now().UnixNano()), "CSV Upsert Co2", "test-password")
	_, dashboard := getPage(t, client, server.URL+"/dashboard")
	csrf := csrfFromBody(t, dashboard)

	resp, body := uploadCSV(t, client, server.URL+"/companies/import", csrf, "companies.csv", "name,domain,industry\nAcme,acme.test,Old\n")
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Imported 1 company.") { t.Fatalf("create: status=%d body=%s", resp.StatusCode, body) }

	var buf bytes.Buffer
	w := multipart.NewWriter(&buf)
	_ = w.WriteField("csrf_token", csrf)
	_ = w.WriteField("mode", "upsert")
	part, _ := w.CreateFormFile("file", "companies.csv")
	_, _ = io.WriteString(part, "name,domain,industry\nAcme,acme.test,New\nNewCo,newco.test,Software\n")
	_ = w.Close()
	req, _ := http.NewRequest(http.MethodPost, server.URL+"/companies/import", &buf)
	req.Header.Set("Content-Type", w.FormDataContentType())
	resp, err := client.Do(req)
	if err != nil { t.Fatalf("post: %v", err) }
	body = readBody(t, resp)
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Upserted 2 companies.") { t.Fatalf("upsert: status=%d body=%s", resp.StatusCode, body) }

	var wsID string
	if err := pool.QueryRow(context.Background(), `SELECT id::text FROM workspaces WHERE name='CSV Upsert Co2'`).Scan(&wsID); err != nil { t.Fatalf("ws: %v", err) }
	var n int
	if err := pool.QueryRow(context.Background(), `SELECT COUNT(*) FROM companies WHERE workspace_id=$1 AND domain IN ('acme.test','newco.test')`, wsID).Scan(&n); err != nil { t.Fatalf("query: %v", err) }
	if n != 2 { t.Fatalf("count=%d", n) }
	var industry string
	if err := pool.QueryRow(context.Background(), `SELECT industry FROM companies WHERE workspace_id=$1 AND domain='acme.test' LIMIT 1`, wsID).Scan(&industry); err != nil { t.Fatalf("query2: %v", err) }
	if industry != "New" { t.Fatalf("industry=%q", industry) }
	_ = st
}
