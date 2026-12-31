package web

import (
	"errors"
	"fmt"
	"io"
	"net/http"
	"path/filepath"
	"strings"

	"github.com/driver005/manja/internal/store"
)

var allowedAttachmentTypes = map[string]bool{
	"application/pdf":    true,
	"image/png":          true,
	"image/jpeg":         true,
	"image/gif":          true,
	"image/webp":         true,
	"image/svg+xml":      true,
	"application/msword": true,
	"application/vnd.openxmlformats-officedocument.wordprocessingml.document": true,
	"application/vnd.ms-excel": true,
	"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet": true,
	"text/plain":                   true,
	"text/csv":                     true,
	"application/zip":              true,
	"application/x-zip-compressed": true,
}

func isAllowedAttachmentType(ct string) bool {
	ct = strings.TrimSpace(strings.ToLower(ct))
	if ct == "" {
		return false
	}
	// strip parameters
	if idx := strings.Index(ct, ";"); idx >= 0 {
		ct = strings.TrimSpace(ct[:idx])
	}
	if allowedAttachmentTypes[ct] {
		return true
	}
	if strings.HasPrefix(ct, "image/") {
		return true
	}
	if strings.HasPrefix(ct, "text/") {
		return true
	}
	return false
}

func attachmentBackURL(att store.Attachment) string {
	switch att.EntityType {
	case "company":
		return "/companies/" + att.EntityID
	case "person":
		return "/people/" + att.EntityID
	case "opportunity":
		return "/opportunities/" + att.EntityID
	default:
		return "/dashboard"
	}
}

func entityAttachmentBackURL(entityType, entityID string) string {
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

func (s *Server) companyAttachmentUpload(w http.ResponseWriter, r *http.Request) {
	s.attachmentUpload(w, r, "company")
}

func (s *Server) personAttachmentUpload(w http.ResponseWriter, r *http.Request) {
	s.attachmentUpload(w, r, "person")
}

func (s *Server) opportunityAttachmentUpload(w http.ResponseWriter, r *http.Request) {
	s.attachmentUpload(w, r, "opportunity")
}

func (s *Server) attachmentUpload(w http.ResponseWriter, r *http.Request, entityType string) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	entityID := r.PathValue("id")

	if err := r.ParseMultipartForm(10 << 20); err != nil {
		s.renderError(w, r, http.StatusBadRequest, "Bad request", "Could not parse upload.")
		return
	}
	file, header, err := r.FormFile("file")
	if err != nil {
		s.renderError(w, r, http.StatusBadRequest, "Bad request", "File is required.")
		return
	}
	defer file.Close()

	data, err := io.ReadAll(file)
	if err != nil {
		s.renderError(w, r, http.StatusBadRequest, "Bad request", "Could not read file.")
		return
	}
	if len(data) == 0 {
		s.renderError(w, r, http.StatusBadRequest, "Bad request", "File is empty.")
		return
	}
	if len(data) > store.MaxAttachmentSize {
		s.renderError(w, r, http.StatusRequestEntityTooLarge, "File too large", "Maximum file size is 10 MB.")
		return
	}
	ct := header.Header.Get("Content-Type")
	if ct == "" {
		ct = http.DetectContentType(data)
	}
	if !isAllowedAttachmentType(ct) {
		s.renderError(w, r, http.StatusUnsupportedMediaType, "Unsupported file type", "This file type is not allowed.")
		return
	}
	fileName := filepath.Base(header.Filename)
	if fileName == "" || fileName == "." {
		fileName = "attachment"
	}

	id, err := s.store.CreateAttachment(r.Context(), ws, entityType, entityID, fileName, ct, data, auth.Identity.User.ID)
	if err != nil {
		if errors.Is(err, store.ErrNotFound) {
			s.notFound(w, r)
			return
		}
		if strings.Contains(err.Error(), "too large") {
			s.renderError(w, r, http.StatusRequestEntityTooLarge, "File too large", "Maximum file size is 10 MB.")
			return
		}
		s.handleStoreError(w, r, err)
		return
	}
	_ = id
	redirectFlash(w, r, entityAttachmentBackURL(entityType, entityID), "Attachment uploaded.")
}

func (s *Server) attachmentDownload(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	id := r.PathValue("id")
	att, data, err := s.store.GetAttachment(r.Context(), ws, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	w.Header().Set("Content-Type", att.ContentType)
	w.Header().Set("Content-Disposition", fmt.Sprintf("attachment; filename=%q", att.FileName))
	w.Header().Set("Content-Length", fmt.Sprintf("%d", att.FileSize))
	w.WriteHeader(http.StatusOK)
	_, _ = w.Write(data)
}

func (s *Server) attachmentDelete(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	id := r.PathValue("id")
	att, _, err := s.store.GetAttachment(r.Context(), ws, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	if err := s.store.DeleteAttachment(r.Context(), ws, id); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, attachmentBackURL(att), "Attachment deleted.")
}
