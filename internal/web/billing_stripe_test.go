package web_test

import (
	"context"
	"crypto/hmac"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"net/url"
	"strings"
	"testing"
	"time"

	"github.com/driver005/manja/internal/store"
	"github.com/driver005/manja/internal/web"
)

func stripeSig(secret string, payload []byte, ts int64) string {
	mac := hmac.New(sha256.New, []byte(secret))
	mac.Write([]byte(fmt.Sprintf("%d.%s", ts, string(payload))))
	return hex.EncodeToString(mac.Sum(nil))
}

func TestBillingStripeCheckoutAndWebhook(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)

	// fake stripe API
	stripeAPI := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost || r.URL.Path != "/v1/checkout/sessions" {
			http.NotFound(w, r)
			return
		}
		if got := r.Header.Get("Authorization"); got != "Bearer sk_test_123" {
			t.Fatalf("auth=%q", got)
		}
		b, _ := io.ReadAll(r.Body)
		vals, err := url.ParseQuery(string(b))
		if err != nil {
			t.Fatalf("parse form: %v", err)
		}
		if vals.Get("metadata[workspace_id]") == "" || vals.Get("metadata[plan_id]") == "" {
			t.Fatalf("missing metadata: %v", vals)
		}
		_ = json.NewEncoder(w).Encode(map[string]any{
			"id":  "cs_test_123",
			"url": "https://checkout.stripe.test/pay/cs_test_123",
		})
	}))
	defer stripeAPI.Close()

	srv := testServerWithOptions(t, st, web.Options{Stripe: &web.StripeConfig{
		SecretKey:     "sk_test_123",
		WebhookSecret: "whsec_test",
		APIBaseURL:    stripeAPI.URL,
		SuccessURL:    "http://example.test/billing?ok=1",
		CancelURL:     "http://example.test/billing?cancel=1",
	}})
	client := newHTTPClient(t)

	email := fmt.Sprintf("billstripe-%d@example.com", time.Now().UnixNano())
	ident := signup(t, srv.URL, client, st, "Billing Stripe", email, "Billing Stripe WS", "password123")

	plans, err := st.ListBillingPlans(context.Background())
	if err != nil || len(plans) < 2 {
		t.Fatalf("plans: %v %v", err, plans)
	}
	var paid store.BillingPlan
	for _, p := range plans {
		if p.PriceCents > 0 {
			paid = p
			break
		}
	}
	if paid.ID == "" {
		t.Fatal("no paid plan")
	}

	// GET billing page for csrf
	resp, body := getPage(t, client, srv.URL+"/billing")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("billing status=%d", resp.StatusCode)
	}
	csrf := csrfFromBody(t, body)

	// checkout should redirect to stripe
	resp2, _ := postFormNoRedirect(t, client, srv.URL+"/billing/checkout", url.Values{
		"csrf_token": {csrf},
		"plan_id":    {paid.ID},
	})
	if resp2.StatusCode != http.StatusSeeOther {
		t.Fatalf("checkout status=%d", resp2.StatusCode)
	}
	loc := resp2.Header.Get("Location")
	if loc != "https://checkout.stripe.test/pay/cs_test_123" {
		t.Fatalf("location=%q", loc)
	}

	// webhook activates subscription
	event := map[string]any{
		"type": "checkout.session.completed",
		"data": map[string]any{
			"object": map[string]any{
				"id":           "cs_test_123",
				"subscription": "sub_test_123",
				"metadata": map[string]any{
					"workspace_id": ident.Workspace.ID,
					"plan_id":      paid.ID,
				},
			},
		},
	}
	payload, _ := json.Marshal(event)
	ts := time.Now().Unix()
	req, _ := http.NewRequest(http.MethodPost, srv.URL+"/billing/webhook/stripe", strings.NewReader(string(payload)))
	req.Header.Set("Stripe-Signature", fmt.Sprintf("t=%d,v1=%s", ts, stripeSig("whsec_test", payload, ts)))
	req.Header.Set("Content-Type", "application/json")
	resp3, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatalf("webhook: %v", err)
	}
	defer resp3.Body.Close()
	b, _ := io.ReadAll(resp3.Body)
	if resp3.StatusCode != http.StatusOK {
		t.Fatalf("webhook status=%d body=%s", resp3.StatusCode, string(b))
	}

	sub, err := st.GetWorkspaceSubscription(context.Background(), ident.Workspace.ID)
	if err != nil {
		t.Fatalf("get sub: %v", err)
	}
	if sub.Status != "active" || sub.Plan.ID != paid.ID {
		t.Fatalf("sub=%+v", sub)
	}
	if sub.PaymentProvider != "stripe" || sub.PaymentProviderSubscriptionID != "sub_test_123" {
		t.Fatalf("payment fields=%+v", sub)
	}

	// bad signature rejected
	reqBad, _ := http.NewRequest(http.MethodPost, srv.URL+"/billing/webhook/stripe", strings.NewReader(string(payload)))
	reqBad.Header.Set("Stripe-Signature", fmt.Sprintf("t=%d,v1=bad", ts))
	respBad, err := http.DefaultClient.Do(reqBad)
	if err != nil {
		t.Fatalf("bad webhook: %v", err)
	}
	respBad.Body.Close()
	if respBad.StatusCode != http.StatusBadRequest {
		t.Fatalf("bad sig status=%d", respBad.StatusCode)
	}
}

func postFormNoRedirect(t *testing.T, client *http.Client, endpoint string, values url.Values) (*http.Response, string) {
	t.Helper()
	nrClient := &http.Client{Jar: client.Jar, Timeout: client.Timeout, CheckRedirect: func(req *http.Request, via []*http.Request) error { return http.ErrUseLastResponse }}
	req, err := http.NewRequest(http.MethodPost, endpoint, strings.NewReader(values.Encode()))
	if err != nil {
		t.Fatalf("new request: %v", err)
	}
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	resp, err := nrClient.Do(req)
	if err != nil {
		t.Fatalf("post form: %v", err)
	}
	defer resp.Body.Close()
	b, _ := io.ReadAll(resp.Body)
	return resp, string(b)
}
