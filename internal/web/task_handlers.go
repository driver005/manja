package web

import (
	"errors"
	"net/http"
	"strings"
	"time"

	"github.com/driver005/manja/internal/store"
)

func (s *Server) tasksIndex(w http.ResponseWriter, r *http.Request) {
	status := r.URL.Query().Get("status")
	if status != "done" && status != "all" {
		status = "open"
	}
	s.renderTasks(w, r, http.StatusOK, status, clean(r.URL.Query().Get("search")), TaskForm{}, map[string]string{})
}

func (s *Server) renderTasks(w http.ResponseWriter, r *http.Request, pageStatus int, status, search string, form TaskForm, errs map[string]string) {
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	tasks, counts, err := s.store.ListTasks(r.Context(), ws, store.TaskFilter{Status: status, Search: search})
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	companies, err := s.store.ListCompanyOptions(r.Context(), ws)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	people, err := s.store.ListPersonOptions(r.Context(), ws)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	opportunities, err := s.store.ListOpportunityOptions(r.Context(), ws)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	title := "Tasks"
	if status == "done" {
		title = "Completed tasks"
	} else if status == "all" {
		title = "All tasks"
	}
	data := TasksPage{
		Page: s.page(r, title, "tasks"), Tasks: tasks, Counts: counts, Status: status, Search: search,
		Form: form, Errors: errs, Companies: companies, People: people, Opportunities: opportunities,
		Today: time.Now().Format("2006-01-02"),
	}
	s.render(w, r, pageStatus, "tasks", data)
}

func splitRelated(value string) (string, string, bool) {
	value = clean(value)
	if value == "" {
		return "", "", true
	}
	parts := strings.SplitN(value, ":", 2)
	if len(parts) != 2 || parts[1] == "" {
		return "", "", false
	}
	switch parts[0] {
	case "company", "person", "opportunity":
		return parts[0], parts[1], true
	default:
		return "", "", false
	}
}

func parseTaskForm(r *http.Request) (store.TaskInput, TaskForm, map[string]string) {
	form := TaskForm{
		Title:       clean(r.PostFormValue("title")),
		Description: clean(r.PostFormValue("description")),
		DueDate:     clean(r.PostFormValue("due_date")),
		RelatedTo:   clean(r.PostFormValue("related_to")),
	}
	errs := map[string]string{}
	if form.Title == "" {
		errs["title"] = "Task title is required."
	} else if len([]rune(form.Title)) > 200 {
		errs["title"] = "Keep the title under 200 characters."
	}
	if len([]rune(form.Description)) > 2000 {
		errs["description"] = "Keep the description under 2,000 characters."
	}
	var dueDate *time.Time
	if form.DueDate != "" {
		parsed, err := time.Parse("2006-01-02", form.DueDate)
		if err != nil {
			errs["due_date"] = "Enter a valid due date."
		} else {
			date := time.Date(parsed.Year(), parsed.Month(), parsed.Day(), 0, 0, 0, 0, time.UTC)
			dueDate = &date
		}
	}
	relType, relID, ok := splitRelated(form.RelatedTo)
	if !ok {
		errs["related_to"] = "Choose a valid related record."
	}
	in := store.TaskInput{Title: form.Title, Description: form.Description, DueDate: dueDate, RelatedType: relType, RelatedID: relID}
	return in, form, errs
}

func (s *Server) taskCreate(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	status := r.PostFormValue("status_filter")
	if status != "done" && status != "all" {
		status = "open"
	}
	in, form, errs := parseTaskForm(r)
	if len(errs) > 0 {
		s.renderTasks(w, r, http.StatusUnprocessableEntity, status, "", form, errs)
		return
	}
	if _, err := s.store.CreateTask(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID, in); err != nil {
		if errors.Is(err, store.ErrNotFound) {
			errs["related_to"] = "Selected record is no longer available."
			s.renderTasks(w, r, http.StatusUnprocessableEntity, status, "", form, errs)
			return
		}
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/tasks", "Task created.")
}

func (s *Server) taskToggle(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	status, err := s.store.ToggleTask(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID, r.PathValue("id"))
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	message := "Task completed."
	if status == "open" {
		message = "Task reopened."
	}
	redirectFlash(w, r, "/tasks", message)
}

func (s *Server) taskDelete(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	if err := s.store.DeleteTask(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID, r.PathValue("id")); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/tasks", "Task deleted.")
}
