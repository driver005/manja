package web_test

import (
	"net/http"
	"strings"
	"testing"
	"time"

	"github.com/driver005/manja/internal/store"
)

func TestOpportunitiesInlineStatusFilter(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)
	signup(t, server.URL, client, st, "Opp Filter", "opp-filters@example.com", "Opp Filter WS", "password123")

	var wsID, userID string
	if err := pool.QueryRow(t.Context(), `SELECT id::text FROM workspaces WHERE name='Opp Filter WS'`).Scan(&wsID); err != nil { t.Fatalf("ws: %v", err) }
	if err := pool.QueryRow(t.Context(), `SELECT id::text FROM users WHERE email='opp-filters@example.com'`).Scan(&userID); err != nil { t.Fatalf("user: %v", err) }

	stages, err := st.ListStages(t.Context(), wsID)
	if err != nil || len(stages) == 0 { t.Fatalf("stages: %v", err) }
	openStage, wonStage := stages[0].ID, stages[0].ID
	for _, s := range stages { if s.IsWon { wonStage = s.ID }; if !s.IsWon && !s.IsLost { openStage = s.ID } }
	_, err = st.CreateOpportunity(t.Context(), wsID, userID, store.OpportunityInput{Name:"Open Deal", StageID: openStage, Amount: 10, Currency:"USD", CloseDate: ptrTime(time.Now().AddDate(0,0,7))})
	if err != nil { t.Fatalf("create: %v", err) }
	_, err = st.CreateOpportunity(t.Context(), wsID, userID, store.OpportunityInput{Name:"Won Deal", StageID: wonStage, Amount: 20, Currency:"USD"})
	if err != nil { t.Fatalf("create2: %v", err) }

	resp, err := client.Get(server.URL + "/opportunities?status=open&view=table")
	if err != nil { t.Fatalf("get: %v", err) }
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK { t.Fatalf("status=%d", resp.StatusCode) }
	buf := new(strings.Builder); b := make([]byte, 4096)
	for { n, _ := resp.Body.Read(b); if n==0 { break }; buf.Write(b[:n]); if buf.Len()>200000 { break } }
	body := buf.String()
	if !strings.Contains(body, "Open Deal") || strings.Contains(body, "Won Deal") {
		t.Fatalf("filter not applied open=%v won=%v", strings.Contains(body,"Open Deal"), strings.Contains(body,"Won Deal"))
	}
}

func ptrTime(t time.Time) *time.Time { return &t }
