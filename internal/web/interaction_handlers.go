package web

import (
	"errors"
	"net/http"
	"strconv"
	"strings"
	"time"

	"github.com/driver005/manja/internal/store"
)

func interactionBackURL(entityType, entityID string) string {
	switch entityType {
	case "company":
		return "/companies/" + entityID
	case "person":
		return "/people/" + entityID
	case "opportunity":
		return "/opportunities/" + entityID
	default:
		return "/dashboard"
	}
}

func parseOccurredAt(raw string) time.Time {
	raw = strings.TrimSpace(raw)
	if raw == "" {
		return time.Time{}
	}
	for _, layout := range []string{"2006-01-02T15:04", "2006-01-02T15:04:05", "2006-01-02 15:04", "2006-01-02"} {
		if t, err := time.Parse(layout, raw); err == nil {
			return t
		}
	}
	return time.Time{}
}

func (s *Server) companyInteractionCreate(w http.ResponseWriter, r *http.Request) {
	s.interactionCreate(w, r, "company")
}

func (s *Server) personInteractionCreate(w http.ResponseWriter, r *http.Request) {
	s.interactionCreate(w, r, "person")
}

func (s *Server) opportunityInteractionCreate(w http.ResponseWriter, r *http.Request) {
	s.interactionCreate(w, r, "opportunity")
}

func (s *Server) interactionCreate(w http.ResponseWriter, r *http.Request, entityType string) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	entityID := r.PathValue("id")
	back := interactionBackURL(entityType, entityID)

	itype := clean(r.PostFormValue("type"))
	if itype == "" {
		itype = "note"
	}
	direction := clean(r.PostFormValue("direction"))
	subject := clean(r.PostFormValue("subject"))
	body := clean(r.PostFormValue("body"))
	fromAddr := clean(r.PostFormValue("from"))
	toAddr := clean(r.PostFormValue("to"))
	occurredAt := parseOccurredAt(r.PostFormValue("occurred_at"))
	var duration *int
	if raw := strings.TrimSpace(r.PostFormValue("duration")); raw != "" {
		if n, err := strconv.Atoi(raw); err == nil {
			duration = &n
		}
	}

	id, err := s.store.CreateInteraction(r.Context(), ws, entityType, entityID, itype, direction, subject, body, fromAddr, toAddr, occurredAt, duration, "manual", "", auth.Identity.User.ID)
	if err != nil {
		if errors.Is(err, store.ErrNotFound) {
			s.notFound(w, r)
			return
		}
		s.handleStoreError(w, r, err)
		return
	}
	_ = id
	redirectFlash(w, r, back, "Interaction logged.")
}

func (s *Server) interactionDelete(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	id := r.PathValue("id")
	in, err := s.store.GetInteraction(r.Context(), ws, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	if err := s.store.DeleteInteraction(r.Context(), ws, id); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, interactionBackURL(in.EntityType, in.EntityID), "Interaction deleted.")
}
