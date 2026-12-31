package web

import (
	"errors"
	"net/http"
	"strings"

	"github.com/driver005/manja/internal/store"
)

var stageColorChoices = []string{"slate", "blue", "amber", "violet", "teal", "green", "red", "pink"}

func (s *Server) renderSettings(w http.ResponseWriter, r *http.Request, status int, form SettingsForm) {
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	stages, err := s.store.ListStages(r.Context(), workspaceID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	groups, err := s.loadCustomFieldGroups(r.Context(), workspaceID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	if form.StageColor == "" {
		form.StageColor = "blue"
	}
	if form.FieldEntity == "" {
		form.FieldEntity = "company"
	}
	if form.FieldType == "" {
		form.FieldType = "text"
	}
	data := SettingsPage{
		Page:              s.page(r, "Settings", "settings"),
		AccountName:       form.AccountName,
		AccountEmail:      auth.Identity.User.Email,
		WorkspaceName:     form.WorkspaceName,
		WorkspaceSlug:     auth.Identity.Workspace.Slug,
		Role:              auth.Identity.Role,
		Stages:            stages,
		ProfileError:      form.ProfileError,
		StageError:        form.StageError,
		StageName:         form.StageName,
		StageColor:        form.StageColor,
		Colors:            stageColorChoices,
		Extensions:        s.extensionSettings(r),
		CustomFieldGroups: groups,
		FieldEntity:       form.FieldEntity,
		FieldLabel:        form.FieldLabel,
		FieldType:         form.FieldType,
		FieldOptions:      form.FieldOptions,
		FieldError:        form.FieldError,
	}
	s.render(w, r, status, "settings", data)
}

func defaultSettingsForm(r *http.Request) SettingsForm {
	auth, _ := authFrom(r)
	return SettingsForm{
		AccountName:   auth.Identity.User.Name,
		WorkspaceName: auth.Identity.Workspace.Name,
		StageColor:    "blue",
		FieldEntity:   "company",
		FieldType:     "text",
	}
}

func (s *Server) settingsIndex(w http.ResponseWriter, r *http.Request) {
	s.renderSettings(w, r, http.StatusOK, defaultSettingsForm(r))
}

func (s *Server) settingsUpdate(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	form := defaultSettingsForm(r)
	form.AccountName = clean(r.PostFormValue("name"))
	form.WorkspaceName = clean(r.PostFormValue("workspace"))
	switch {
	case form.AccountName == "" || len([]rune(form.AccountName)) > 120:
		form.ProfileError = "Enter your name (up to 120 characters)."
	case form.WorkspaceName == "" || len([]rune(form.WorkspaceName)) > 120:
		form.ProfileError = "Enter a workspace name (up to 120 characters)."
	}
	if form.ProfileError != "" {
		s.renderSettings(w, r, http.StatusUnprocessableEntity, form)
		return
	}
	if err := s.store.UpdateAccount(r.Context(), auth.Identity.User.ID, auth.Identity.Workspace.ID, form.AccountName, form.WorkspaceName); err != nil {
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
	form := defaultSettingsForm(r)
	form.StageName = clean(r.PostFormValue("stage_name"))
	form.StageColor = clean(r.PostFormValue("color"))
	if !store.ValidStageColors[form.StageColor] {
		form.StageColor = "blue"
	}
	switch {
	case form.StageName == "":
		form.StageError = "Stage name is required."
	case len([]rune(form.StageName)) > 80:
		form.StageError = "Keep the stage name under 80 characters."
	}
	if form.StageError != "" {
		s.renderSettings(w, r, http.StatusUnprocessableEntity, form)
		return
	}
	if _, err := s.store.CreateStage(r.Context(), auth.Identity.Workspace.ID, form.StageName, form.StageColor); err != nil {
		if strings.Contains(err.Error(), "already exists") {
			form.StageError = "A stage with that name already exists."
			s.renderSettings(w, r, http.StatusUnprocessableEntity, form)
			return
		}
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/settings", "Pipeline stage added.")
}

func (s *Server) settingsFieldCreate(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	form := defaultSettingsForm(r)
	form.FieldEntity = clean(r.PostFormValue("entity_type"))
	form.FieldLabel = clean(r.PostFormValue("label"))
	form.FieldType = clean(r.PostFormValue("field_type"))
	form.FieldOptions = clean(r.PostFormValue("options"))
	options, message := validateCustomFieldDefinition(form.FieldEntity, form.FieldLabel, form.FieldType, form.FieldOptions)
	if message != "" {
		form.FieldError = message
		s.renderSettings(w, r, http.StatusUnprocessableEntity, form)
		return
	}
	_, err := s.store.CreateCustomField(r.Context(), auth.Identity.Workspace.ID, form.FieldEntity, form.FieldLabel, form.FieldType, options)
	if errors.Is(err, store.ErrDuplicateCustomField) {
		form.FieldError = "A custom field with that label already exists for this record type."
		s.renderSettings(w, r, http.StatusUnprocessableEntity, form)
		return
	}
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/settings", "Custom field added.")
}

func (s *Server) settingsTheme(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	theme := clean(r.PostFormValue("theme"))
	switch theme {
	case "light", "dark", "system":
	default:
		theme = "light"
	}
	s.setThemeCookie(w, theme)
	next := safeNext(r.PostFormValue("next"))
	if next == "" {
		next = "/settings"
	}
	http.Redirect(w, r, next, http.StatusSeeOther)
}

func (s *Server) settingsFieldDelete(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	if err := s.store.DeleteCustomField(r.Context(), auth.Identity.Workspace.ID, r.PathValue("id")); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/settings", "Custom field deleted.")
}
