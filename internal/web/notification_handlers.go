package web

import (
	"encoding/json"
	"net/http"

	"github.com/driver005/manja/internal/store"
)

func (s *Server) notificationsIndex(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	userID := auth.Identity.User.ID
	unreadOnly := r.URL.Query().Get("unread") == "1"
	notifications, err := s.store.ListNotifications(r.Context(), ws, userID, unreadOnly, 100)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	count, err := s.store.UnreadNotificationCount(r.Context(), ws, userID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	data := NotificationsPage{
		Page:          s.page(r, "Notifications", "notifications"),
		Notifications: notifications,
		UnreadCount:   count,
		UnreadOnly:    unreadOnly,
	}
	s.render(w, r, http.StatusOK, "notifications", data)
}

func (s *Server) notificationsUnreadCount(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	count, err := s.store.UnreadNotificationCount(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	w.Header().Set("Content-Type", "application/json")
	_ = json.NewEncoder(w).Encode(map[string]int{"count": count})
}

func (s *Server) notificationRead(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	if err := s.store.MarkNotificationRead(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID, r.PathValue("id")); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	w.WriteHeader(http.StatusOK)
}

func (s *Server) notificationsReadAll(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	if err := s.store.MarkAllNotificationsRead(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/notifications", "All notifications marked as read.")
}

func (s *Server) notificationDelete(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	if err := s.store.DeleteNotification(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID, r.PathValue("id")); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/notifications", "Notification deleted.")
}

var _ = store.Notification{}
