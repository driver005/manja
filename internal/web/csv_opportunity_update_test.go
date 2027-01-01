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

func TestCSVOpportunityUpdateMode(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)
	wsName := fmt.Sprintf("CSV Opp WS %d", time.Now().UnixNano())
	signup(t, server.URL, client, st, "CSV Opp", fmt.Sprintf("csv-opp-%d@manja.test", time.Now().UnixNano()), wsName, "test-password")
	_, dashboard := getPage(t, client, server.URL+"/dashboard")
	csrf := csrfFromBody(t, dashboard)

	var wsID, userID string
	if err := pool.QueryRow(context.Background(), `SELECT id::text FROM workspaces WHERE name=$1`, wsName).Scan(&wsID); err != nil { t.Fatalf("ws: %v", err) }
	if err := pool.QueryRow(context.Background(), `SELECT id::text FROM users WHERE email LIKE 'csv-opp-%@manja.test' LIMIT 1`).Scan(&userID); err != nil { t.Fatalf("user: %v", err) }
	companyID, err := st.CreateCompany(context.Background(), wsID, userID, store.CompanyInput{Name:"Acme"})
	if err != nil { t.Fatalf("company: %v", err) }
	stages, err := st.ListStages(context.Background(), wsID)
	if err != nil || len(stages)==0 { t.Fatalf("stages: %v", err) }
	stageName := stages[0].Name
	_, err = st.CreateOpportunity(context.Background(), wsID, userID, store.OpportunityInput{Name:"Deal X", CompanyID: companyID, StageID: stages[0].ID, Amount: 10, Currency:"USD"})
	if err != nil { t.Fatalf("create opp: %v", err) }

	csv := "name,company,contact,stage,amount,currency,close_date,description\nDeal X,Acme,,\""+stageName+"\",99,USD,,updated\n"
	var buf bytes.Buffer
	w := multipart.NewWriter(&buf)
	_ = w.WriteField("csrf_token", csrf)
	_ = w.WriteField("mode", "update")
	part, _ := w.CreateFormFile("file", "opportunities.csv")
	_, _ = io.WriteString(part, csv)
	_ = w.Close()
	req, _ := http.NewRequest(http.MethodPost, server.URL+"/opportunities/import", &buf)
	req.Header.Set("Content-Type", w.FormDataContentType())
	resp, err := client.Do(req)
	if err != nil { t.Fatalf("post: %v", err) }
	body := readBody(t, resp)
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Updated 1 opportunity.") { t.Fatalf("update: status=%d body=%s", resp.StatusCode, body) }

	var amt float64
	if err := pool.QueryRow(context.Background(), `SELECT amount::float8 FROM opportunities WHERE workspace_id=$1 AND name='Deal X'`, wsID).Scan(&amt); err != nil { t.Fatalf("query: %v", err) }
	if amt != 99 { t.Fatalf("amount=%v", amt) }
}
