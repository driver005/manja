package web_test

import (
	"net/http"
	"strings"
	"testing"

	"github.com/driver005/manja/internal/store"
)

func TestPeopleInlineFilters(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)
	signup(t, server.URL, client, st, "People Filter", "people-filters@example.com", "People Filter WS", "password123")

	var wsID, userID string
	if err := pool.QueryRow(t.Context(), `SELECT id::text FROM workspaces WHERE name='People Filter WS'`).Scan(&wsID); err != nil { t.Fatalf("ws: %v", err) }
	if err := pool.QueryRow(t.Context(), `SELECT id::text FROM users WHERE email='people-filters@example.com'`).Scan(&userID); err != nil { t.Fatalf("user: %v", err) }
	if _, err := st.CreatePerson(t.Context(), wsID, userID, store.PersonInput{FirstName: "Alice", LastName: "Eng", JobTitle: "Engineer", City: "Paris", Country: "France"}); err != nil { t.Fatalf("create: %v", err) }
	if _, err := st.CreatePerson(t.Context(), wsID, userID, store.PersonInput{FirstName: "Bob", LastName: "Sales", JobTitle: "Sales", City: "Berlin", Country: "Germany"}); err != nil { t.Fatalf("create2: %v", err) }

	resp, err := client.Get(server.URL + "/people?job_title=Engineer")
	if err != nil { t.Fatalf("get: %v", err) }
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK { t.Fatalf("status=%d", resp.StatusCode) }
	buf := new(strings.Builder)
	b := make([]byte, 4096)
	for { n, _ := resp.Body.Read(b); if n == 0 { break }; buf.Write(b[:n]); if buf.Len() > 200000 { break } }
	body := buf.String()
	if !strings.Contains(body, "Alice") || strings.Contains(body, "Bob") {
		t.Fatalf("filter not applied, body contains Alice=%v Bob=%v", strings.Contains(body, "Alice"), strings.Contains(body, "Bob"))
	}
}
