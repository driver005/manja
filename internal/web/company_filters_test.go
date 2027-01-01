package web_test

import (
	"net/http"
	"strings"
	"testing"

	"github.com/driver005/manja/internal/store"
)

func TestCompaniesInlineFilters(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)
	signup(t, server.URL, client, st, "Filter User", "filters@example.com", "Filter WS", "password123")

	var wsID, userID string
	if err := pool.QueryRow(t.Context(), `SELECT id::text FROM workspaces WHERE name='Filter WS'`).Scan(&wsID); err != nil { t.Fatalf("ws: %v", err) }
	if err := pool.QueryRow(t.Context(), `SELECT id::text FROM users WHERE email='filters@example.com'`).Scan(&userID); err != nil { t.Fatalf("user: %v", err) }
	if _, err := st.CreateCompany(t.Context(), wsID, userID, store.CompanyInput{Name: "Acme Soft", Industry: "Software", City: "Paris", Country: "France"}); err != nil { t.Fatalf("create: %v", err) }
	if _, err := st.CreateCompany(t.Context(), wsID, userID, store.CompanyInput{Name: "BuildCo", Industry: "Construction", City: "Berlin", Country: "Germany"}); err != nil { t.Fatalf("create2: %v", err) }

	resp, err := client.Get(server.URL + "/companies?industry=Software")
	if err != nil { t.Fatalf("get: %v", err) }
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK { t.Fatalf("status=%d", resp.StatusCode) }
	// read body
	buf := new(strings.Builder)
	b := make([]byte, 4096)
	for { n, _ := resp.Body.Read(b); if n == 0 { break }; buf.Write(b[:n]); if buf.Len() > 200000 { break } }
	body := buf.String()
	if !strings.Contains(body, "Acme Soft") || strings.Contains(body, "BuildCo") {
		t.Fatalf("filter not applied, body contains Acme=%v BuildCo=%v", strings.Contains(body, "Acme Soft"), strings.Contains(body, "BuildCo"))
	}
}
