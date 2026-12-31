package web

import (
	"net/http"
	"strings"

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
