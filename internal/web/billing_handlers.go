package web

import (
	"crypto/hmac"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"net/url"
	"strconv"
	"strings"
	"time"

	"github.com/driver005/manja/internal/store"
)

func (s *Server) billing(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID

	plans, err := s.store.ListBillingPlans(r.Context())
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}

	var sub store.WorkspaceSubscription
	hasSub := false
	if s, err := s.store.GetWorkspaceSubscription(r.Context(), workspaceID); err == nil {
		sub = s
		hasSub = true
	}

	users, _ := s.store.GetUsage(r.Context(), workspaceID, "users")
	companies, _ := s.store.GetUsage(r.Context(), workspaceID, "companies")
	opps, _ := s.store.GetUsage(r.Context(), workspaceID, "opportunities")

	data := BillingPage{
		Page:            s.page(r, "Billing", "billing"),
		Subscription:    sub,
		HasSubscription: hasSub,
		Plans:           plans,
		UsageUsers:      users,
		UsageCompanies:  companies,
		UsageOpps:       opps,
	}
	s.render(w, r, http.StatusOK, "billing", data)
}

func (s *Server) billingSubscribe(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	planID := strings.TrimSpace(r.PostFormValue("plan_id"))
	if planID == "" {
		redirectFlash(w, r, "/billing", "Plan is required.")
		return
	}
	if _, err := s.store.CreateWorkspaceSubscription(r.Context(), workspaceID, planID); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/billing", "Subscribed.")
}

func (s *Server) billingCancel(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	if err := s.store.CancelWorkspaceSubscription(r.Context(), workspaceID); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/billing", "Subscription canceled.")
}

func (s *Server) billingUpgrade(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	planID := strings.TrimSpace(r.PostFormValue("plan_id"))
	if planID == "" {
		redirectFlash(w, r, "/billing", "Plan is required.")
		return
	}
	if err := s.store.UpdateWorkspaceSubscription(r.Context(), workspaceID, map[string]any{"plan_id": planID}); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/billing", "Plan updated.")
}

func (s *Server) billingCheckout(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	if s.stripe == nil || strings.TrimSpace(s.stripe.SecretKey) == "" {
		redirectFlash(w, r, "/billing", "Stripe checkout is not configured.")
		return
	}
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	planID := strings.TrimSpace(r.PostFormValue("plan_id"))
	if planID == "" {
		redirectFlash(w, r, "/billing", "Plan is required.")
		return
	}
	plan, err := s.store.GetBillingPlan(r.Context(), planID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	if plan.PriceCents <= 0 {
		if _, err := s.store.CreateWorkspaceSubscription(r.Context(), workspaceID, planID); err != nil {
			s.handleStoreError(w, r, err)
			return
		}
		redirectFlash(w, r, "/billing", "Free plan activated.")
		return
	}
	successURL := s.stripe.SuccessURL
	cancelURL := s.stripe.CancelURL
	base := s.baseURLForRequest(r)
	if successURL == "" { successURL = base + "/billing?checkout=success" }
	if cancelURL == "" { cancelURL = base + "/billing?checkout=cancel" }

	form := url.Values{}
	form.Set("mode", "subscription")
	form.Set("success_url", successURL)
	form.Set("cancel_url", cancelURL)
	form.Set("client_reference_id", workspaceID)
	form.Set("line_items[0][quantity]", "1")
	form.Set("line_items[0][price_data][currency]", "usd")
	form.Set("line_items[0][price_data][product_data][name]", plan.Name)
	form.Set("line_items[0][price_data][unit_amount]", strconv.Itoa(plan.PriceCents))
	interval := "month"
	if strings.EqualFold(plan.BillingInterval, "yearly") { interval = "year" }
	form.Set("line_items[0][price_data][recurring][interval]", interval)
	form.Set("metadata[workspace_id]", workspaceID)
	form.Set("metadata[plan_id]", planID)
	form.Set("subscription_data[metadata][workspace_id]", workspaceID)
	form.Set("subscription_data[metadata][plan_id]", planID)

	apiBase := strings.TrimRight(s.stripe.APIBaseURL, "/")
	if apiBase == "" { apiBase = "https://api.stripe.com" }
	req, err := http.NewRequestWithContext(r.Context(), http.MethodPost, apiBase+"/v1/checkout/sessions", strings.NewReader(form.Encode()))
	if err != nil { s.handleStoreError(w, r, err); return }
	req.Header.Set("Authorization", "Bearer "+s.stripe.SecretKey)
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	client := &http.Client{Timeout: 10 * time.Second}
	resp, err := client.Do(req)
	if err != nil {
		s.logger.Error("stripe checkout create", "error", err)
		redirectFlash(w, r, "/billing", "Could not start Stripe checkout.")
		return
	}
	defer resp.Body.Close()
	body, _ := io.ReadAll(io.LimitReader(resp.Body, 1<<20))
	if resp.StatusCode < 200 || resp.StatusCode >= 300 {
		s.logger.Error("stripe checkout create status", "status", resp.StatusCode, "body", string(body))
		redirectFlash(w, r, "/billing", "Could not start Stripe checkout.")
		return
	}
	var out struct {
		ID  string `json:"id"`
		URL string `json:"url"`
	}
	if err := json.Unmarshal(body, &out); err != nil || out.URL == "" {
		redirectFlash(w, r, "/billing", "Stripe checkout response was invalid.")
		return
	}
	_ = s.store.UpdateWorkspaceSubscriptionByWorkspace(r.Context(), workspaceID, map[string]any{
		"plan_id": planID,
		"status": "pending",
		"payment_provider": "stripe",
		"payment_provider_subscription_id": out.ID,
	})
	http.Redirect(w, r, out.URL, http.StatusSeeOther)
}

func (s *Server) billingStripeWebhook(w http.ResponseWriter, r *http.Request) {
	if s.stripe == nil || strings.TrimSpace(s.stripe.WebhookSecret) == "" {
		http.Error(w, "stripe webhook not configured", http.StatusNotFound)
		return
	}
	payload, err := io.ReadAll(io.LimitReader(r.Body, 1<<20))
	if err != nil { http.Error(w, "invalid payload", http.StatusBadRequest); return }
	if !verifyStripeSignature(payload, r.Header.Get("Stripe-Signature"), s.stripe.WebhookSecret, time.Now()) {
		http.Error(w, "invalid signature", http.StatusBadRequest)
		return
	}
	var event struct {
		Type string `json:"type"`
		Data struct {
			Object map[string]any `json:"object"`
		} `json:"data"`
	}
	if err := json.Unmarshal(payload, &event); err != nil {
		http.Error(w, "invalid json", http.StatusBadRequest)
		return
	}
	obj := event.Data.Object
	getMeta := func(key string) string {
		if m, ok := obj["metadata"].(map[string]any); ok {
			if v, _ := m[key].(string); v != "" { return v }
		}
		return ""
	}
	workspaceID := getMeta("workspace_id")
	if workspaceID == "" {
		if v, _ := obj["client_reference_id"].(string); v != "" { workspaceID = v }
	}
	planID := getMeta("plan_id")
	subID, _ := obj["id"].(string)
	status := "active"
	switch event.Type {
	case "checkout.session.completed":
		status = "active"
		if s2, _ := obj["subscription"].(string); s2 != "" { subID = s2 }
	case "customer.subscription.deleted":
		status = "canceled"
	case "customer.subscription.updated", "customer.subscription.created":
		if st, _ := obj["status"].(string); st != "" { status = st }
	default:
		w.WriteHeader(http.StatusOK)
		_, _ = w.Write([]byte("ignored"))
		return
	}
	if workspaceID == "" {
		http.Error(w, "missing workspace metadata", http.StatusBadRequest)
		return
	}
	updates := map[string]any{"status": status, "payment_provider": "stripe", "payment_provider_subscription_id": subID}
	if planID != "" { updates["plan_id"] = planID }
	if status == "active" {
		now := time.Now().UTC()
		updates["current_period_start"] = now
		updates["current_period_end"] = now.AddDate(0, 1, 0)
		updates["canceled_at"] = nil
	}
	if status == "canceled" { updates["canceled_at"] = time.Now().UTC() }
	if err := s.store.UpdateWorkspaceSubscriptionByWorkspace(r.Context(), workspaceID, updates); err != nil {
		if errors.Is(err, store.ErrNotFound) && planID != "" {
			if _, cerr := s.store.CreateWorkspaceSubscription(r.Context(), workspaceID, planID); cerr == nil {
				_ = s.store.UpdateWorkspaceSubscriptionByWorkspace(r.Context(), workspaceID, updates)
			}
		} else {
			s.logger.Error("stripe webhook update subscription", "error", err)
			http.Error(w, "db error", http.StatusInternalServerError)
			return
		}
	}
	w.WriteHeader(http.StatusOK)
	_, _ = w.Write([]byte("ok"))
}

func verifyStripeSignature(payload []byte, header, secret string, now time.Time) bool {
	parts := strings.Split(header, ",")
	var ts string
	var sigs []string
	for _, p := range parts {
		p = strings.TrimSpace(p)
		if strings.HasPrefix(p, "t=") { ts = strings.TrimPrefix(p, "t=") }
		if strings.HasPrefix(p, "v1=") { sigs = append(sigs, strings.TrimPrefix(p, "v1=")) }
	}
	if ts == "" || len(sigs) == 0 { return false }
	sec, err := strconv.ParseInt(ts, 10, 64)
	if err != nil { return false }
	tm := time.Unix(sec, 0)
	if now.Sub(tm) > 5*time.Minute || tm.Sub(now) > 5*time.Minute { return false }
	mac := hmac.New(sha256.New, []byte(secret))
	mac.Write([]byte(ts))
	mac.Write([]byte("."))
	mac.Write(payload)
	expected := hex.EncodeToString(mac.Sum(nil))
	for _, s := range sigs {
		if hmac.Equal([]byte(expected), []byte(s)) { return true }
	}
	return false
}
