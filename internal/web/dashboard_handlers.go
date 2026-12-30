package web

import (
	"net/http"
	"time"
)

func (s *Server) dashboard(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	dashboard, err := s.store.LoadDashboard(r.Context(), auth.Identity.Workspace.ID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	hour := time.Now().Hour()
	greeting := "Good evening"
	switch {
	case hour < 12:
		greeting = "Good morning"
	case hour < 18:
		greeting = "Good afternoon"
	}
	data := DashboardPage{
		Page:      s.page(r, "Dashboard", "dashboard"),
		Dashboard: dashboard,
		Greeting:  greeting,
		Today:     time.Now().Format("Monday, January 2"),
		Widgets:   s.renderWidgets(r),
	}
	s.render(w, r, http.StatusOK, "dashboard", data)
}
