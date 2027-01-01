package web

import (
	"errors"
	"net/http"
	"strings"

	"github.com/driver005/manja/internal/store"
)

func (s *Server) peopleIndex(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	search := clean(r.URL.Query().Get("search"))
	sort := r.URL.Query().Get("sort")
	groupBy := clean(r.URL.Query().Get("group_by"))
	jobTitle := clean(r.URL.Query().Get("job_title"))
	city := clean(r.URL.Query().Get("city"))
	country := clean(r.URL.Query().Get("country"))
	if sort == "" {
		sort = "name"
	}
	page := s.page(r, "People", "people")
	savedView := s.attachSavedViews(r, &page, "person", "/people")
	var filters savedViewFilters
	if savedView != nil {
		filters = parseSavedViewFilters(savedView.Filters)
		if search == "" {
			search = savedView.Search
		}
		if groupBy == "" {
			groupBy = filters.GroupBy
		}
		if r.URL.Query().Get("sort") == "" {
			if mapped := savedViewHostSort("person", savedView.Sort); mapped != "" {
				sort = mapped
			}
		}
	}
	people, err := s.store.ListPeople(r.Context(), auth.Identity.Workspace.ID, store.PersonFilter{Search: search, Sort: sort, JobTitle: jobTitle, City: city, Country: country})
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	if savedView != nil {
		people = filterPeopleBySavedView(people, filters)
	}
	data := PeoplePage{
		Page:    page,
		People:  people,
		Search:  search,
		Sort:    sort,
		GroupBy: groupBy,
		JobTitle: jobTitle,
		City:    city,
		Country: country,
		Total:   len(people),
	}
	if groupBy != "" {
		data.Groups = groupPeople(people, groupBy)
	}
	s.render(w, r, http.StatusOK, "people", data)
}

func (s *Server) personFormDeps(r *http.Request) ([]store.Option, error) {
	auth, _ := authFrom(r)
	return s.store.ListCompanyOptions(r.Context(), auth.Identity.Workspace.ID)
}

func groupPeople(items []store.Person, by string) []PersonGroup {
	order := []string{}
	m := map[string][]store.Person{}
	for _, p := range items {
		key := ""
		switch strings.ToLower(strings.TrimSpace(by)) {
		case "company", "company_name":
			key = strings.TrimSpace(p.CompanyName)
		case "country":
			key = strings.TrimSpace(p.Country)
		case "city":
			key = strings.TrimSpace(p.City)
		case "job_title":
			key = strings.TrimSpace(p.JobTitle)
		default:
			key = strings.TrimSpace(p.CompanyName)
		}
		if key == "" {
			key = "Unspecified"
		}
		if _, ok := m[key]; !ok {
			order = append(order, key)
		}
		m[key] = append(m[key], p)
	}
	out := make([]PersonGroup, 0, len(order))
	for _, k := range order {
		out = append(out, PersonGroup{Label: k, People: m[k]})
	}
	return out
}

func (s *Server) personNew(w http.ResponseWriter, r *http.Request) {
	companies, err := s.personFormDeps(r)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	defs, err := s.customFieldDefs(r, "person")
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	data := PersonFormPage{
		Page:         s.page(r, "New person", "people"),
		Form:         PersonForm{CompanyID: clean(r.URL.Query().Get("company_id"))},
		Errors:       map[string]string{},
		ActionURL:    "/people",
		CancelURL:    "/people",
		Companies:    companies,
		CustomFields: customFieldInputsFromValues(defs, nil),
	}
	if data.Form.CompanyID == "" {
		data.CancelURL = "/people"
	}
	s.render(w, r, http.StatusOK, "person_form", data)
}

func parsePersonForm(r *http.Request) (store.PersonInput, PersonForm, map[string]string) {
	form := PersonForm{
		FirstName:   clean(r.PostFormValue("first_name")),
		LastName:    clean(r.PostFormValue("last_name")),
		Email:       strings.ToLower(clean(r.PostFormValue("email"))),
		Phone:       clean(r.PostFormValue("phone")),
		JobTitle:    clean(r.PostFormValue("job_title")),
		CompanyID:   clean(r.PostFormValue("company_id")),
		City:        clean(r.PostFormValue("city")),
		Country:     clean(r.PostFormValue("country")),
		Description: clean(r.PostFormValue("description")),
	}
	errs := map[string]string{}
	if form.FirstName == "" {
		errs["first_name"] = "First name is required."
	} else if len([]rune(form.FirstName)) > 100 {
		errs["first_name"] = "Keep the first name under 100 characters."
	}
	if len([]rune(form.LastName)) > 100 {
		errs["last_name"] = "Keep the last name under 100 characters."
	}
	if form.Email != "" && !validEmail(form.Email) {
		errs["email"] = "Enter a valid email address."
	}
	if len([]rune(form.Phone)) > 60 {
		errs["phone"] = "Keep the phone number under 60 characters."
	}
	if len([]rune(form.JobTitle)) > 150 {
		errs["job_title"] = "Keep the job title under 150 characters."
	}
	if len([]rune(form.City)) > 100 {
		errs["city"] = "Keep the city under 100 characters."
	}
	if len([]rune(form.Country)) > 100 {
		errs["country"] = "Keep the country under 100 characters."
	}
	if len([]rune(form.Description)) > 5000 {
		errs["description"] = "Keep the description under 5,000 characters."
	}
	in := store.PersonInput{
		FirstName: form.FirstName, LastName: form.LastName, Email: form.Email, Phone: form.Phone,
		JobTitle: form.JobTitle, CompanyID: form.CompanyID, City: form.City, Country: form.Country, Description: form.Description,
	}
	return in, form, errs
}

func (s *Server) personCreate(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	companies, err := s.personFormDeps(r)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	defs, err := s.customFieldDefs(r, "person")
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	in, form, errs := parsePersonForm(r)
	in.CustomFields = parseCustomFields(r, defs, errs)
	if len(errs) > 0 {
		data := PersonFormPage{
			Page: s.page(r, "New person", "people"), Form: form, Errors: errs,
			ActionURL: "/people", CancelURL: "/people", Companies: companies,
			CustomFields: customFieldInputsFromRequest(r, defs, errs),
		}
		s.render(w, r, http.StatusUnprocessableEntity, "person_form", data)
		return
	}
	id, err := s.store.CreatePerson(r.Context(), ws, auth.Identity.User.ID, in)
	if errors.Is(err, store.ErrNotFound) {
		errs["company_id"] = "Selected company is no longer available."
		data := PersonFormPage{
			Page: s.page(r, "New person", "people"), Form: form, Errors: errs,
			ActionURL: "/people", CancelURL: "/people", Companies: companies,
			CustomFields: customFieldInputsFromRequest(r, defs, errs),
		}
		s.render(w, r, http.StatusUnprocessableEntity, "person_form", data)
		return
	}
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/people/"+id, "Person added.")
}

func (s *Server) personShow(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	id := r.PathValue("id")
	person, err := s.store.GetPerson(r.Context(), ws, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	opportunities, err := s.store.ListOpportunities(r.Context(), ws, store.OpportunityFilter{ContactID: id})
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	notes, err := s.store.ListNotes(r.Context(), ws, "person", id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	activities, err := s.store.ListActivities(r.Context(), ws, "person", id, 20)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	attachments, err := s.store.ListAttachments(r.Context(), ws, "person", id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	interactions, err := s.store.ListInteractions(r.Context(), ws, "person", id, 50)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	defs, err := s.customFieldDefs(r, "person")
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	data := PersonPage{
		Page:          s.page(r, person.FullName(), "people"),
		Person:        person,
		Opportunities: opportunities,
		Notes:         notes,
		Activities:    activities,
		Attachments:   attachments,
		Interactions:  interactions,
		NoteError:     noteError(r),
		CustomFields:  customFieldViews(defs, person.CustomFields),
	}
	s.render(w, r, http.StatusOK, "person_show", data)
}

func (s *Server) personEdit(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	person, err := s.store.GetPerson(r.Context(), auth.Identity.Workspace.ID, r.PathValue("id"))
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	companies, err := s.personFormDeps(r)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	defs, err := s.customFieldDefs(r, "person")
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	data := PersonFormPage{
		Page: s.page(r, "Edit "+person.FullName(), "people"),
		Form: PersonForm{
			FirstName: person.FirstName, LastName: person.LastName, Email: person.Email, Phone: person.Phone,
			JobTitle: person.JobTitle, CompanyID: person.CompanyID, City: person.City, Country: person.Country, Description: person.Description,
		},
		Errors: map[string]string{}, IsEdit: true,
		ActionURL: "/people/" + person.ID, CancelURL: "/people/" + person.ID,
		Companies: companies, CustomFields: customFieldInputsFromValues(defs, person.CustomFields),
	}
	s.render(w, r, http.StatusOK, "person_form", data)
}

func (s *Server) personUpdate(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	id := r.PathValue("id")
	person, err := s.store.GetPerson(r.Context(), ws, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	companies, err := s.personFormDeps(r)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	defs, err := s.customFieldDefs(r, "person")
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	in, form, errs := parsePersonForm(r)
	in.CustomFields = parseCustomFields(r, defs, errs)
	renderInvalid := func() {
		data := PersonFormPage{
			Page: s.page(r, "Edit "+person.FullName(), "people"), Form: form, Errors: errs, IsEdit: true,
			ActionURL: "/people/" + id, CancelURL: "/people/" + id, Companies: companies,
			CustomFields: customFieldInputsFromRequest(r, defs, errs),
		}
		s.render(w, r, http.StatusUnprocessableEntity, "person_form", data)
	}
	if len(errs) > 0 {
		renderInvalid()
		return
	}
	if err := s.store.UpdatePerson(r.Context(), ws, auth.Identity.User.ID, id, in); err != nil {
		if errors.Is(err, store.ErrNotFound) {
			errs["company_id"] = "Selected company is no longer available."
			renderInvalid()
			return
		}
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/people/"+id, "Person updated.")
}

func (s *Server) personArchive(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	if err := s.store.ArchivePerson(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID, r.PathValue("id")); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/people", "Person archived.")
}
