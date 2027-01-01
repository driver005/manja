package web_test

import (
	"net/http"
	"strings"
	"testing"

	"github.com/driver005/manja/internal/store"
)

func TestPeopleGroupingEndToEnd(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)
	signup(t, server.URL, client, st, "PGroup User", "pgrouping@example.com", "PGroup WS", "password123")

	var wsID, userID string
	if err := pool.QueryRow(t.Context(), `SELECT id::text FROM workspaces WHERE name='PGroup WS'`).Scan(&wsID); err != nil { t.Fatalf("ws: %v", err) }
	if err := pool.QueryRow(t.Context(), `SELECT id::text FROM users WHERE email='pgrouping@example.com'`).Scan(&userID); err != nil { t.Fatalf("user: %v", err) }
	_, _ = st.CreatePerson(t.Context(), wsID, userID, store.PersonInput{FirstName: "Alice", LastName: "Eng", City: "Paris"})
	_, _ = st.CreatePerson(t.Context(), wsID, userID, store.PersonInput{FirstName: "Bob", LastName: "Sales", City: "Berlin"})

	resp, err := client.Get(server.URL + "/people?group_by=city")
	if err != nil { t.Fatalf("get: %v", err) }
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK { t.Fatalf("status=%d", resp.StatusCode) }
	buf := new(strings.Builder); b := make([]byte, 4096)
	for { n, _ := resp.Body.Read(b); if n == 0 { break }; buf.Write(b[:n]); if buf.Len() > 200000 { break } }
	body := buf.String()
	if !strings.Contains(body, "Paris") || !strings.Contains(body, "Berlin") {
		t.Fatalf("grouping not rendered")
	}
}
