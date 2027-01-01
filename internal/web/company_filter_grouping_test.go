package web_test

import (
	"net/http"
	"strings"
	"testing"

	"github.com/driver005/manja/internal/store"
)

func TestCompaniesFilterAndGroupingTogether(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)
	signup(t, server.URL, client, st, "FG User", "fg@example.com", "FG WS", "password123")

	var wsID, userID string
	if err := pool.QueryRow(t.Context(), `SELECT id::text FROM workspaces WHERE name='FG WS'`).Scan(&wsID); err != nil { t.Fatalf("ws: %v", err) }
	if err := pool.QueryRow(t.Context(), `SELECT id::text FROM users WHERE email='fg@example.com'`).Scan(&userID); err != nil { t.Fatalf("user: %v", err) }
	_, _ = st.CreateCompany(t.Context(), wsID, userID, store.CompanyInput{Name: "Acme Soft", Industry: "Software", City: "Paris"})
	_, _ = st.CreateCompany(t.Context(), wsID, userID, store.CompanyInput{Name: "BuildCo", Industry: "Construction", City: "Paris"})
	_, _ = st.CreateCompany(t.Context(), wsID, userID, store.CompanyInput{Name: "BerlinSoft", Industry: "Software", City: "Berlin"})

	resp, err := client.Get(server.URL + "/companies?industry=Software&group_by=city")
	if err != nil { t.Fatalf("get: %v", err) }
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK { t.Fatalf("status=%d", resp.StatusCode) }
	buf := new(strings.Builder); b := make([]byte, 4096)
	for { n, _ := resp.Body.Read(b); if n == 0 { break }; buf.Write(b[:n]); if buf.Len() > 200000 { break } }
	body := buf.String()
	if !strings.Contains(body, "Acme Soft") || strings.Contains(body, "BuildCo") || !strings.Contains(body, "BerlinSoft") {
		t.Fatalf("filter+grouping not applied")
	}
}
