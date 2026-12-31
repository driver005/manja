package web

import (
	"encoding/csv"
	"encoding/json"
	"fmt"
	"net/http"
	"strconv"
	"strings"
	"time"

	"github.com/driver005/manja/internal/store"
)

func (s *Server) reporting(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID

	defs, err := s.store.ListReportDefinitions(r.Context(), workspaceID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	runs, _ := s.store.ListReportRuns(r.Context(), workspaceID, "")
	data := ReportingPage{
		Page:       s.page(r, "Reporting", "reporting"),
		Reports:    defs,
		RecentRuns: runs,
	}
	s.render(w, r, http.StatusOK, "reporting", data)
}

func (s *Server) reportCreate(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID

	name := strings.TrimSpace(r.PostFormValue("name"))
	reportType := strings.TrimSpace(r.PostFormValue("report_type"))
	description := strings.TrimSpace(r.PostFormValue("description"))
	schedule := strings.TrimSpace(r.PostFormValue("schedule"))
	enabled := r.PostFormValue("enabled") == "on"
	if name == "" {
		redirectFlash(w, r, "/reports", "Name is required.")
		return
	}
	if reportType == "" {
		reportType = "pipeline_summary"
	}
	def := store.ReportDefinition{
		WorkspaceID: workspaceID,
		Name:        name,
		Description: description,
		ReportType:  reportType,
		Config:      map[string]any{},
		Schedule:    schedule,
		Enabled:     enabled,
		CreatedBy:   auth.Identity.User.ID,
	}
	if _, err := s.store.CreateReportDefinition(r.Context(), def); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/reports", "Report created.")
}

func (s *Server) reportDelete(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	id := r.PathValue("id")
	if err := s.store.DeleteReportDefinition(r.Context(), auth.Identity.Workspace.ID, id); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/reports", "Report deleted.")
}

func (s *Server) reportToggle(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	id := r.PathValue("id")
	def, err := s.store.GetReportDefinition(r.Context(), workspaceID, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	if err := s.store.UpdateReportDefinition(r.Context(), workspaceID, id, map[string]any{"enabled": !def.Enabled}); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/reports", "Report updated.")
}

func (s *Server) reportRunTrigger(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	id := r.PathValue("id")
	def, err := s.store.GetReportDefinition(r.Context(), workspaceID, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	now := time.Now()
	run := store.ReportRun{
		WorkspaceID: workspaceID,
		ReportID:    def.ID,
		Status:      "running",
		Result:      map[string]any{},
		StartedAt:   &now,
	}
	runID, err := s.store.CreateReportRun(r.Context(), run)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	result, err := s.computeReport(r, workspaceID, def)
	completed := time.Now()
	status := "completed"
	errMsg := ""
	if err != nil {
		status = "failed"
		errMsg = err.Error()
		result = map[string]any{}
	}
	_ = s.store.UpdateReportRun(r.Context(), workspaceID, runID, map[string]any{
		"status":        status,
		"result":        result,
		"error_message": errMsg,
		"completed_at":  completed,
	})
	redirectFlash(w, r, "/reports/runs/"+runID, "Report run completed.")
}

func (s *Server) computeReport(r *http.Request, workspaceID string, def store.ReportDefinition) (map[string]any, error) {
	ctx := r.Context()
	switch def.ReportType {
	case "pipeline_summary":
		pa, err := s.store.GetPipelineAnalytics(ctx, workspaceID)
		if err != nil {
			return nil, err
		}
		b, _ := json.Marshal(pa)
		var m map[string]any
		_ = json.Unmarshal(b, &m)
		return m, nil
	case "revenue_by_month":
		ra, err := s.store.GetRevenueAnalytics(ctx, workspaceID, 12)
		if err != nil {
			return nil, err
		}
		b, _ := json.Marshal(ra)
		var m map[string]any
		_ = json.Unmarshal(b, &m)
		return m, nil
	case "conversion_funnel":
		cf, err := s.store.GetConversionFunnel(ctx, workspaceID)
		if err != nil {
			return nil, err
		}
		return map[string]any{"funnel": cf}, nil
	case "top_companies":
		tc, err := s.store.GetTopCompanies(ctx, workspaceID, 10)
		if err != nil {
			return nil, err
		}
		return map[string]any{"companies": tc}, nil
	case "top_performers":
		tp, err := s.store.GetTopPerformers(ctx, workspaceID, 10)
		if err != nil {
			return nil, err
		}
		return map[string]any{"performers": tp}, nil
	case "activity_summary":
		c, err := s.store.GetRecentActivityCount(ctx, workspaceID, 30)
		if err != nil {
			return nil, err
		}
		return map[string]any{"recent_activity_count": c}, nil
	default:
		return map[string]any{}, nil
	}
}

func (s *Server) reportRunsList(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	id := r.PathValue("id")
	def, err := s.store.GetReportDefinition(r.Context(), workspaceID, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	runs, err := s.store.ListReportRuns(r.Context(), workspaceID, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	data := ReportingPage{
		Page:       s.page(r, "Report Runs", "reporting"),
		Reports:    []store.ReportDefinition{def},
		RecentRuns: runs,
	}
	s.render(w, r, http.StatusOK, "reporting", data)
}

func (s *Server) reportRunView(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	runID := r.PathValue("id")
	run, err := s.store.GetReportRun(r.Context(), workspaceID, runID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	def, err := s.store.GetReportDefinition(r.Context(), workspaceID, run.ReportID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	data := ReportRunPage{
		Page:       s.page(r, "Report Run", "reporting"),
		Run:        run,
		Definition: def,
	}
	s.render(w, r, http.StatusOK, "reporting", data)
}

func (s *Server) reportRunExportCSV(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	runID := r.PathValue("id")
	run, err := s.store.GetReportRun(r.Context(), workspaceID, runID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	w.Header().Set("Content-Type", "text/csv; charset=utf-8")
	w.Header().Set("Content-Disposition", fmt.Sprintf("attachment; filename=%q", "report-run-"+runID+".csv"))
	wr := csv.NewWriter(w)
	_ = wr.Write([]string{"key", "value"})
	for k, v := range run.Result {
		b, _ := json.Marshal(v)
		_ = wr.Write([]string{k, string(b)})
	}
	wr.Flush()
}

func (s *Server) reportRunExportPDF(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	runID := r.PathValue("id")
	run, err := s.store.GetReportRun(r.Context(), workspaceID, runID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	def, _ := s.store.GetReportDefinition(r.Context(), workspaceID, run.ReportID)
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	fmt.Fprintf(w, "<!DOCTYPE html><html><head><title>%s</title></head><body><h1>%s</h1><p>Status: %s</p><pre>%s</pre></body></html>",
		def.Name, def.Name, run.Status, prettyJSON(run.Result))
}

func prettyJSON(m map[string]any) string {
	b, _ := json.MarshalIndent(m, "", "  ")
	return string(b)
}

var _ = strconv.Itoa

func (s *Server) reportGetDispatch(w http.ResponseWriter, r *http.Request) {
	path := strings.TrimPrefix(r.URL.Path, "/reports/")
	parts := strings.Split(path, "/")
	// /reports/{id}/runs
	if len(parts) == 2 && parts[1] == "runs" {
		// need id in path value; set via query? We'll call with id from parts[0]
		r.SetPathValue("id", parts[0])
		s.reportRunsList(w, r)
		return
	}
	// /reports/runs/{id} and exports
	if len(parts) >= 2 && parts[0] == "runs" {
		r.SetPathValue("id", parts[1])
		if len(parts) == 2 {
			s.reportRunView(w, r)
			return
		}
		if len(parts) == 3 && parts[2] == "export.csv" {
			s.reportRunExportCSV(w, r)
			return
		}
		if len(parts) == 3 && parts[2] == "export.pdf" {
			s.reportRunExportPDF(w, r)
			return
		}
	}
	// /reports/{id} maybe
	http.NotFound(w, r)
}
