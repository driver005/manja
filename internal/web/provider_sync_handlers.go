package web

import (
	"encoding/json"
	"fmt"
	"net/http"
	"strconv"
	"strings"
	"time"

	"github.com/driver005/manja/internal/store"
)

func (s *Server) providerSyncIndex(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	providers, err := s.store.ListSyncProviders(r.Context(), auth.Identity.Workspace.ID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	data := ProviderSyncPage{
		Page:      s.page(r, "Provider Sync", "settings"),
		Providers: providers,
	}
	s.render(w, r, http.StatusOK, "provider_sync", data)
}

func (s *Server) providerSyncCreate(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID

	providerType := strings.TrimSpace(r.PostFormValue("provider_type"))
	name := strings.TrimSpace(r.PostFormValue("name"))
	host := strings.TrimSpace(r.PostFormValue("host"))
	port, _ := strconv.Atoi(strings.TrimSpace(r.PostFormValue("port")))
	username := strings.TrimSpace(r.PostFormValue("username"))
	password := r.PostFormValue("password")
	useTLS := r.PostFormValue("use_tls") == "on"
	mailbox := strings.TrimSpace(r.PostFormValue("mailbox"))
	calendarURL := strings.TrimSpace(r.PostFormValue("calendar_url"))
	syncInterval, _ := strconv.Atoi(strings.TrimSpace(r.PostFormValue("sync_interval_minutes")))
	if syncInterval <= 0 {
		syncInterval = 15
	}
	enabled := r.PostFormValue("enabled") == "on"
	if name == "" {
		name = providerType
	}
	if providerType == "" || host == "" || username == "" {
		redirectFlash(w, r, "/settings/sync", "Provider type, host, and username are required.")
		return
	}
	if port == 0 {
		port = 993
	}

	provider := store.SyncProvider{
		WorkspaceID:         workspaceID,
		ProviderType:        providerType,
		Name:                name,
		Enabled:             enabled,
		Host:                host,
		Port:                port,
		Username:            username,
		Password:            password,
		UseTLS:              useTLS,
		Mailbox:             mailbox,
		CalendarURL:         calendarURL,
		SyncIntervalMinutes: syncInterval,
	}
	if _, err := s.store.CreateSyncProvider(r.Context(), provider); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/settings/sync", "Sync provider created.")
}

func (s *Server) providerSyncUpdate(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	id := r.PathValue("id")

	updates := map[string]any{}
	if v := strings.TrimSpace(r.PostFormValue("provider_type")); v != "" {
		updates["provider_type"] = v
	}
	if v := strings.TrimSpace(r.PostFormValue("name")); v != "" {
		updates["name"] = v
	}
	if v := strings.TrimSpace(r.PostFormValue("host")); v != "" {
		updates["host"] = v
	}
	if v := strings.TrimSpace(r.PostFormValue("port")); v != "" {
		if p, err := strconv.Atoi(v); err == nil {
			updates["port"] = p
		}
	}
	updates["username"] = strings.TrimSpace(r.PostFormValue("username"))
	if pw := r.PostFormValue("password"); pw != "" {
		updates["password"] = pw
	}
	updates["use_tls"] = r.PostFormValue("use_tls") == "on"
	updates["mailbox"] = strings.TrimSpace(r.PostFormValue("mailbox"))
	updates["calendar_url"] = strings.TrimSpace(r.PostFormValue("calendar_url"))
	if v := strings.TrimSpace(r.PostFormValue("sync_interval_minutes")); v != "" {
		if n, err := strconv.Atoi(v); err == nil {
			updates["sync_interval_minutes"] = n
		}
	}
	updates["enabled"] = r.PostFormValue("enabled") == "on"

	if err := s.store.UpdateSyncProvider(r.Context(), workspaceID, id, updates); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/settings/sync", "Sync provider updated.")
}

func (s *Server) providerSyncDelete(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	id := r.PathValue("id")
	if err := s.store.DeleteSyncProvider(r.Context(), auth.Identity.Workspace.ID, id); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/settings/sync", "Sync provider deleted.")
}

func (s *Server) providerSyncToggle(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	id := r.PathValue("id")
	p, err := s.store.GetSyncProvider(r.Context(), workspaceID, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	if err := s.store.UpdateSyncProvider(r.Context(), workspaceID, id, map[string]any{"enabled": !p.Enabled}); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/settings/sync", "Sync provider updated.")
}

func (s *Server) providerSyncNow(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	id := r.PathValue("id")
	p, err := s.store.GetSyncProvider(r.Context(), workspaceID, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	_ = s.store.EnqueueExtensionJob(r.Context(), "provider_sync", workspaceID, "sync_provider", []byte(fmt.Sprintf(`{"provider_id":%q}`, p.ID)), time.Now(), "sync:"+p.ID)
	redirectFlash(w, r, "/settings/sync", "Sync queued.")
}

func (s *Server) providerSyncStatus(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	providers, err := s.store.ListSyncProviders(r.Context(), auth.Identity.Workspace.ID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	type status struct {
		ID             string    `json:"id"`
		Name           string    `json:"name"`
		ProviderType   string    `json:"provider_type"`
		Enabled        bool      `json:"enabled"`
		LastSyncAt     time.Time `json:"last_sync_at"`
		LastSyncStatus string    `json:"last_sync_status"`
		LastSyncError  string    `json:"last_sync_error"`
	}
	out := make([]status, 0, len(providers))
	for _, p := range providers {
		out = append(out, status{
			ID:             p.ID,
			Name:           p.Name,
			ProviderType:   p.ProviderType,
			Enabled:        p.Enabled,
			LastSyncAt:     p.LastSyncAt,
			LastSyncStatus: p.LastSyncStatus,
			LastSyncError:  p.LastSyncError,
		})
	}
	w.Header().Set("Content-Type", "application/json")
	_ = json.NewEncoder(w).Encode(out)
}

var _ = store.SyncProvider{}

func (s *Server) providerSyncStatusOne(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	id := r.PathValue("id")
	p, err := s.store.GetSyncProvider(r.Context(), auth.Identity.Workspace.ID, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	w.Header().Set("Content-Type", "application/json")
	_ = json.NewEncoder(w).Encode(map[string]any{
		"id":               p.ID,
		"name":             p.Name,
		"provider_type":    p.ProviderType,
		"enabled":          p.Enabled,
		"last_sync_at":     p.LastSyncAt,
		"last_sync_status": p.LastSyncStatus,
		"last_sync_error":  p.LastSyncError,
		"sync_cursor":      p.SyncCursor,
	})
}
