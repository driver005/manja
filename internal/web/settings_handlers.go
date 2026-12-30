package web

import (
	"net/http"
	"strings"

	"github.com/driver005/manja/internal/store"
)

var stageColorChoices = []string{"slate", "blue", "amber", "violet", "teal", "green", "red", "pink"}

func (s *Server) renderSettings(w http.ResponseWriter, r *http.Request, status int, accountName, workspaceName, profileErr, stageName, stageColor, stageErr string) {
	auth, _ := authFrom(r)
	stages, err := s.store.ListStages(r.Context(), auth.Identity.Workspace.ID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	if stageColor == "" {
		stageColor = "blue"
	}
	data := SettingsPage{
		Page:          s.page(r, "Settings", "settings"),
		AccountName:   accountName,
		AccountEmail:  auth.Identity.User.Email,
		WorkspaceName: workspaceName,
		WorkspaceSlug: auth.Identity.Workspace.Slug,
		Role:          auth.Identity.Role,
		Stages:        stages,
		ProfileError:  profileErr,
		StageError:    stageErr,
		StageName:     stageName,
		StageColor:    stageColor,
		Colors:        stageColorChoices,
	}
	s.render(w, r, status, "settings", data)
}

func (s *Server) settingsIndex(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	s.renderSettings(w, r, http.StatusOK, auth.Identity.User.Name, auth.Identity.Workspace.Name, "", "", "blue", "")
}

func (s *Server) settingsUpdate(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	name := clean(r.PostFormValue("name"))
	workspace := clean(r.PostFormValue("workspace"))
	message := ""
	switch {
	case name == "" || len([]rune(name)) > 120:
		message = "Enter your name (up to 120 characters)."
	case workspace == "" || len([]rune(workspace)) > 120:
		message = "Enter a workspace name (up to 120 characters)."
	}
	if message != "" {
		s.renderSettings(w, r, http.StatusUnprocessableEntity, name, workspace, message, "", "blue", "")
		return
	}
	if err := s.store.UpdateAccount(r.Context(), auth.Identity.User.ID, auth.Identity.Workspace.ID, name, workspace); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/settings", "Workspace updated.")
}

func (s *Server) settingsStageCreate(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	name := clean(r.PostFormValue("stage_name"))
	color := clean(r.PostFormValue("color"))
	if !store.ValidStageColors[color] {
		color = "blue"
	}
	stageErr := ""
	if name == "" {
		stageErr = "Stage name is required."
	} else if len([]rune(name)) > 80 {
		stageErr = "Keep the stage name under 80 characters."
	}
	if stageErr != "" {
		s.renderSettings(w, r, http.StatusUnprocessableEntity, auth.Identity.User.Name, auth.Identity.Workspace.Name, "", name, color, stageErr)
		return
	}
	if _, err := s.store.CreateStage(r.Context(), auth.Identity.Workspace.ID, name, color); err != nil {
		if strings.Contains(err.Error(), "already exists") {
			s.renderSettings(w, r, http.StatusUnprocessableEntity, auth.Identity.User.Name, auth.Identity.Workspace.Name, "", name, color, "A stage with that name already exists.")
			return
		}
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/settings", "Pipeline stage added.")
}
