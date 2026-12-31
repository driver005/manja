package web_test

import (
	"context"
	"fmt"
	"net/http"
	"net/url"
	"testing"
	"time"

	"github.com/driver005/manja/internal/store"
)

func TestBillingPageAndSubscribe(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)

	email := fmt.Sprintf("billing-%d@example.com", time.Now().UnixNano())
	ident := signup(t, server.URL, client, st, "Billing User", email, "Billing WS", "password123")
	_ = ident

	// GET billing
	resp, body := getPage(t, client, server.URL+"/billing")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("billing page status %d", resp.StatusCode)
	}
	if !contains(body, "Billing") {
		t.Fatalf("billing page missing")
	}

	// get a plan id from store
	plans, err := st.ListBillingPlans(context.Background())
	if err != nil || len(plans) == 0 {
		t.Fatal(err)
	}
	planID := plans[1].ID // Pro

	csrf := csrfFromBody(t, body)
	// subscribe
	resp2, _ := postForm(t, client, server.URL+"/billing/subscribe", url.Values{
		"csrf_token": {csrf},
		"plan_id":    {planID},
	})
	_ = resp2

	// verify subscription
	sub, err := st.GetWorkspaceSubscription(context.Background(), ident.Workspace.ID)
	if err != nil || sub.Plan.ID != planID {
		t.Fatalf("subscription not updated: %v %v", err, sub.Plan.ID)
	}

	// cancel
	resp3, body3 := getPage(t, client, server.URL+"/billing")
	_ = resp3
	csrf3 := csrfFromBody(t, body3)
	resp4, _ := postForm(t, client, server.URL+"/billing/cancel", url.Values{"csrf_token": {csrf3}})
	_ = resp4
	sub2, _ := st.GetWorkspaceSubscription(context.Background(), ident.Workspace.ID)
	if sub2.Status != "canceled" {
		t.Fatalf("not canceled: %s", sub2.Status)
	}
}

func contains(s, sub string) bool {
	return len(s) >= len(sub) && (func() bool {
		for i := 0; i+len(sub) <= len(s); i++ {
			if s[i:i+len(sub)] == sub {
				return true
			}
		}
		return false
	})()
}
