package web

import (
	"net/http"
)

func (s *Server) analytics(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	summary, err := s.store.GetAnalyticsSummary(r.Context(), auth.Identity.Workspace.ID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	data := AnalyticsPage{
		Page:                s.page(r, "Analytics", "analytics"),
		Pipeline:            summary.Pipeline,
		Revenue:             summary.Revenue,
		Funnel:              summary.Funnel,
		TopCompanies:        summary.TopCompanies,
		TopPerformers:       summary.TopPerformers,
		RecentActivityCount: summary.RecentActivityCount,
		OverdueTasks:        summary.OverdueTasks,
	}
	s.render(w, r, http.StatusOK, "analytics", data)
}
