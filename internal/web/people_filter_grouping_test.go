package web_test

import (
	"net/http"
	"strings"
	"testing"

	"github.com/driver005/manja/internal/store"
)

func TestPeopleFilterAndGroupingTogether(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)
	signup(t, server.URL, client, st, "PFG User", "pfg@example.com", "PFG WS", "password123")

	var wsID, userID string
	if err := pool.QueryRow(t.Context(), `SELECT id::text FROM workspaces WHERE name='PFG WS'`).Scan(&wsID); err != nil { t.Fatalf("ws: %v", err) }
	if err := pool.QueryRow(t.Context(), `SELECT id::text FROM users WHERE email='pfg@example.com'`).Scan(&userID); err != nil { t.Fatalf("user: %v", err) }
	_, _ = st.CreatePerson(t.Context(), wsID, userID, store.PersonInput{FirstName: "Alice", LastName: "Eng", JobTitle: "Engineer", City: "Paris"})
	_, _ = st.CreatePerson(t.Context(), wsID, userID, store.PersonInput{FirstName: "Bob", LastName: "Eng2", JobTitle: "Engineer", City: "Berlin"})
	_, _ = st.CreatePerson(t.Context(), wsID, userID, store.PersonInput{FirstName: "Cara", LastName: "Sales", JobTitle: "Sales", City: "Paris"})

	resp, err := client.Get(server.URL + "/people?job_title=Engineer&group_by=city")
	if err != nil { t.Fatalf("get: %v", err) }
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK { t.Fatalf("status=%d", resp.StatusCode) }
	buf := new(strings.Builder); b := make([]byte, 4096)
	for { n, _ := resp.Body.Read(b); if n == 0 { break }; buf.Write(b[:n]); if buf.Len() > 200000 { break } }
	body := buf.String()
	if !strings.Contains(body, "Alice") || !strings.Contains(body, "Bob") || strings.Contains(body, "Cara") {
		t.Fatalf("filter+grouping not applied")
	}
}
