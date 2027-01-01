package web_test

import (
	"net/http"
	"strings"
	"testing"

	"github.com/driver005/manja/internal/store"
)

func TestOpportunitiesGroupingEndToEnd(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)
	signup(t, server.URL, client, st, "OGroup User", "ogrouping@example.com", "OGroup WS", "password123")

	var wsID, userID string
	if err := pool.QueryRow(t.Context(), `SELECT id::text FROM workspaces WHERE name='OGroup WS'`).Scan(&wsID); err != nil { t.Fatalf("ws: %v", err) }
	if err := pool.QueryRow(t.Context(), `SELECT id::text FROM users WHERE email='ogrouping@example.com'`).Scan(&userID); err != nil { t.Fatalf("user: %v", err) }
	stages, err := st.ListStages(t.Context(), wsID)
	if err != nil || len(stages) == 0 { t.Fatalf("stages: %v", err) }
	stageID := stages[0].ID
	_, _ = st.CreateOpportunity(t.Context(), wsID, userID, store.OpportunityInput{Name: "Deal A", StageID: stageID, Amount: 1, Currency: "USD"})
	_, _ = st.CreateOpportunity(t.Context(), wsID, userID, store.OpportunityInput{Name: "Deal B", StageID: stageID, Amount: 2, Currency: "USD"})

	resp, err := client.Get(server.URL + "/opportunities?group_by=stage&view=table")
	if err != nil { t.Fatalf("get: %v", err) }
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK { t.Fatalf("status=%d", resp.StatusCode) }
	buf := new(strings.Builder); b := make([]byte, 4096)
	for { n, _ := resp.Body.Read(b); if n == 0 { break }; buf.Write(b[:n]); if buf.Len() > 200000 { break } }
	body := buf.String()
	if !strings.Contains(body, "Deal A") || !strings.Contains(body, "Deal B") { t.Fatalf("grouping not rendered") }
}
