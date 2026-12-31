package web

import (
	"fmt"
	"net/http"
	"strconv"
	"time"

	"github.com/driver005/manja/internal/store"
)

func (s *Server) audit(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID

	q := r.URL.Query()
	filters := store.AuditEventFilter{
		ActorID:    q.Get("actor"),
		EntityType: q.Get("entity_type"),
		Action:     q.Get("action"),
		DateFrom:   q.Get("date_from"),
		DateTo:     q.Get("date_to"),
		Search:     q.Get("search"),
	}

	pageNum := 1
	if raw := q.Get("page"); raw != "" {
		if n, err := strconv.Atoi(raw); err == nil && n > 0 {
			pageNum = n
		}
	}
	pageSize := 50
	offset := (pageNum - 1) * pageSize

	events, total, err := s.store.ListAuditEvents(r.Context(), workspaceID, filters, pageSize, offset)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}

	members, _ := s.store.ListTeamMembers(r.Context(), workspaceID)
	actors := make([]struct {
		ID   string
		Name string
	}, 0, len(members))
	for _, m := range members {
		actors = append(actors, struct {
			ID   string
			Name string
		}{ID: m.UserID, Name: m.Name})
	}

	entityTypes := []string{"company", "person", "opportunity", "task", "note"}
	actions := []string{
		"company.created", "company.updated", "company.archived",
		"person.created", "person.updated", "person.archived",
		"opportunity.created", "opportunity.updated", "opportunity.archived", "opportunity.stage_changed",
		"task.created", "task.updated", "task.completed", "task.reopened", "task.deleted",
		"note.added", "note.updated", "note.deleted",
	}

	data := AuditPage{
		Page:        s.page(r, "Audit log", "audit"),
		Events:      events,
		Total:       total,
		Filters:     filters,
		Actors:      actors,
		EntityTypes: entityTypes,
		Actions:     actions,
		PageNum:     pageNum,
		PageSize:    pageSize,
	}
	s.render(w, r, http.StatusOK, "audit", data)
}

func (s *Server) auditExportCSV(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID

	q := r.URL.Query()
	filters := store.AuditEventFilter{
		ActorID:    q.Get("actor"),
		EntityType: q.Get("entity_type"),
		Action:     q.Get("action"),
		DateFrom:   q.Get("date_from"),
		DateTo:     q.Get("date_to"),
		Search:     q.Get("search"),
	}

	csvData, err := s.store.ExportAuditEventsCSV(r.Context(), workspaceID, filters)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}

	filename := "audit-" + time.Now().Format("2006-01-02") + ".csv"
	w.Header().Set("Content-Type", "text/csv; charset=utf-8")
	w.Header().Set("Content-Disposition", fmt.Sprintf("attachment; filename=%q", filename))
	w.WriteHeader(http.StatusOK)
	_, _ = w.Write([]byte(csvData))
}
