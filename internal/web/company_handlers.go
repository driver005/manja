package web

import (
	"errors"
	"net/http"
	"net/url"
	"strconv"
	"strings"

	"github.com/driver005/manja/internal/store"
)

func (s *Server) companiesIndex(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	search := clean(r.URL.Query().Get("search"))
	sort := r.URL.Query().Get("sort")
	groupBy := clean(r.URL.Query().Get("group_by"))
	industry := clean(r.URL.Query().Get("industry"))
	city := clean(r.URL.Query().Get("city"))
	country := clean(r.URL.Query().Get("country"))
	if sort == "" {
		sort = "name_asc"
	}
	page := s.page(r, "Companies", "companies")
	savedView := s.attachSavedViews(r, &page, "company", "/companies")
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
			if mapped := savedViewHostSort("company", savedView.Sort); mapped != "" {
				sort = mapped
			}
		}
	}
	companies, err := s.store.ListCompanies(r.Context(), ws, store.CompanyFilter{Search: search, Sort: sort, Industry: industry, City: city, Country: country})
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	if savedView != nil {
		var openCompanyIDs map[string]bool
		if filters.HasOpenOpportunities != nil {
			opportunities, err := s.store.ListOpportunities(r.Context(), ws, store.OpportunityFilter{})
			if err != nil {
				s.handleStoreError(w, r, err)
				return
			}
			openCompanyIDs = make(map[string]bool)
			for _, opp := range opportunities {
				if !opp.StageIsWon && !opp.StageIsLost {
					openCompanyIDs[opp.CompanyID] = true
				}
			}
		}
		companies = filterCompaniesBySavedView(companies, filters, openCompanyIDs)
	}
	data := CompaniesPage{
		Page:      page,
		Companies: companies,
		Search:    search,
		Sort:      sort,
		GroupBy:   groupBy,
		Industry:  industry,
		City:      city,
		Country:   country,
		Total:     len(companies),
	}
	if groupBy != "" {
		data.Groups = groupCompanies(companies, groupBy)
	}
	s.render(w, r, http.StatusOK, "companies", data)
}

func companyFormFromInput(in store.CompanyInput) CompanyForm {
	return CompanyForm{
		Name: in.Name, Domain: in.Domain, Industry: in.Industry, Employees: in.Employees,
		City: in.City, Country: in.Country, Description: in.Description,
	}
}

func (s *Server) companyNew(w http.ResponseWriter, r *http.Request) {
	defs, err := s.customFieldDefs(r, "company")
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	data := CompanyFormPage{
		Page:         s.page(r, "New company", "companies"),
		Errors:       map[string]string{},
		ActionURL:    "/companies",
		CancelURL:    "/companies",
		CustomFields: customFieldInputsFromValues(defs, nil),
	}
	s.render(w, r, http.StatusOK, "company_form", data)
}

func parseCompanyForm(r *http.Request) (store.CompanyInput, CompanyForm, map[string]string) {
	form := CompanyForm{
		Name:        clean(r.PostFormValue("name")),
		Domain:      strings.ToLower(clean(r.PostFormValue("domain"))),
		Industry:    clean(r.PostFormValue("industry")),
		City:        clean(r.PostFormValue("city")),
		Country:     clean(r.PostFormValue("country")),
		Description: clean(r.PostFormValue("description")),
	}
	errs := map[string]string{}
	if form.Name == "" {
		errs["name"] = "Company name is required."
	} else if len([]rune(form.Name)) > 160 {
		errs["name"] = "Keep the name under 160 characters."
	}
	if form.Domain != "" {
		form.Domain = strings.TrimPrefix(strings.TrimPrefix(form.Domain, "https://"), "http://")
		form.Domain = strings.TrimSuffix(form.Domain, "/")
		if strings.ContainsAny(form.Domain, " /?#") || len(form.Domain) > 200 {
			errs["domain"] = "Enter a domain like acme.com."
		}
	}
	if len([]rune(form.Industry)) > 100 {
		errs["industry"] = "Keep the industry under 100 characters."
	}
	if raw := clean(r.PostFormValue("employees")); raw != "" {
		value, err := strconv.Atoi(raw)
		if err != nil || value < 0 || value > 10_000_000 {
			errs["employees"] = "Enter a whole number of employees."
		} else {
			form.Employees = value
		}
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

	in := store.CompanyInput{
		Name: form.Name, Domain: form.Domain, Industry: form.Industry, Employees: form.Employees,
		City: form.City, Country: form.Country, Description: form.Description,
	}
	return in, form, errs
}

func (s *Server) companyCreate(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	defs, err := s.customFieldDefs(r, "company")
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	in, form, errs := parseCompanyForm(r)
	in.CustomFields = parseCustomFields(r, defs, errs)
	if len(errs) > 0 {
		data := CompanyFormPage{
			Page:         s.page(r, "New company", "companies"),
			Form:         form,
			Errors:       errs,
			ActionURL:    "/companies",
			CancelURL:    "/companies",
			CustomFields: customFieldInputsFromRequest(r, defs, errs),
		}
		s.render(w, r, http.StatusUnprocessableEntity, "company_form", data)
		return
	}
	id, err := s.store.CreateCompany(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID, in)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/companies/"+id, "Company created.")
}

func (s *Server) companyShow(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	id := r.PathValue("id")
	company, err := s.store.GetCompany(r.Context(), ws, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	people, err := s.store.ListPeople(r.Context(), ws, store.PersonFilter{CompanyID: id})
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	opportunities, err := s.store.ListOpportunities(r.Context(), ws, store.OpportunityFilter{CompanyID: id})
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	notes, err := s.store.ListNotes(r.Context(), ws, "company", id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	activities, err := s.store.ListActivities(r.Context(), ws, "company", id, 20)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	attachments, err := s.store.ListAttachments(r.Context(), ws, "company", id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	interactions, err := s.store.ListInteractions(r.Context(), ws, "company", id, 50)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	defs, err := s.customFieldDefs(r, "company")
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	data := CompanyPage{
		Page:          s.page(r, company.Name, "companies"),
		Company:       company,
		People:        people,
		Opportunities: opportunities,
		Notes:         notes,
		Activities:    activities,
		Attachments:   attachments,
		Interactions:  interactions,
		NoteError:     noteError(r),
		CustomFields:  customFieldViews(defs, company.CustomFields),
	}
	s.render(w, r, http.StatusOK, "company_show", data)
}

func (s *Server) companyEdit(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	company, err := s.store.GetCompany(r.Context(), auth.Identity.Workspace.ID, r.PathValue("id"))
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	defs, err := s.customFieldDefs(r, "company")
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	data := CompanyFormPage{
		Page: s.page(r, "Edit "+company.Name, "companies"),
		Form: companyFormFromInput(store.CompanyInput{
			Name: company.Name, Domain: company.Domain, Industry: company.Industry,
			Employees: company.Employees, City: company.City, Country: company.Country, Description: company.Description,
		}),
		Errors:       map[string]string{},
		IsEdit:       true,
		ActionURL:    "/companies/" + company.ID,
		CancelURL:    "/companies/" + company.ID,
		CustomFields: customFieldInputsFromValues(defs, company.CustomFields),
	}
	s.render(w, r, http.StatusOK, "company_form", data)
}

func (s *Server) companyUpdate(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	id := r.PathValue("id")
	ws := auth.Identity.Workspace.ID
	company, err := s.store.GetCompany(r.Context(), ws, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	defs, err := s.customFieldDefs(r, "company")
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	in, form, errs := parseCompanyForm(r)
	in.CustomFields = parseCustomFields(r, defs, errs)
	if len(errs) > 0 {
		data := CompanyFormPage{
			Page:         s.page(r, "Edit "+company.Name, "companies"),
			Form:         form,
			Errors:       errs,
			IsEdit:       true,
			ActionURL:    "/companies/" + id,
			CancelURL:    "/companies/" + id,
			CustomFields: customFieldInputsFromRequest(r, defs, errs),
		}
		s.render(w, r, http.StatusUnprocessableEntity, "company_form", data)
		return
	}
	if err := s.store.UpdateCompany(r.Context(), ws, auth.Identity.User.ID, id, in); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/companies/"+id, "Company updated.")
}

func (s *Server) companyArchive(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	id := r.PathValue("id")
	if err := s.store.ArchiveCompany(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID, id); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/companies", "Company archived.")
}

func noteError(r *http.Request) string {
	switch r.URL.Query().Get("error") {
	case "note":
		return "Write a note before saving."
	case "note-long":
		return "Keep notes under 5,000 characters."
	default:
		return ""
	}
}

func relationBackURL(relationType, relationID string) string {
	switch relationType {
	case "company":
		return "/companies/" + url.PathEscape(relationID)
	case "person":
		return "/people/" + url.PathEscape(relationID)
	case "opportunity":
		return "/opportunities/" + url.PathEscape(relationID)
	default:
		return "/dashboard"
	}
}

func (s *Server) noteCreate(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	relationType := clean(r.PostFormValue("relation_type"))
	relationID := clean(r.PostFormValue("relation_id"))
	back := relationBackURL(relationType, relationID)

	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	body := clean(r.PostFormValue("body"))
	if body == "" && relationType != "" && relationID != "" {
		http.Redirect(w, r, back+"?error=note", http.StatusSeeOther)
		return
	}
	if len([]rune(body)) > 5000 && relationType != "" && relationID != "" {
		http.Redirect(w, r, back+"?error=note-long", http.StatusSeeOther)
		return
	}
	if body == "" {
		s.renderError(w, r, http.StatusUnprocessableEntity, "Note not saved", "Write a note before saving.")
		return
	}
	if _, err := s.store.CreateNote(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID, relationType, relationID, body); err != nil {
		if errors.Is(err, store.ErrNotFound) {
			s.notFound(w, r)
			return
		}
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, back, "Note added.")
}

func groupCompanies(items []store.Company, by string) []CompanyGroup {
	order := []string{}
	m := map[string][]store.Company{}
	for _, c := range items {
		key := ""
		switch strings.ToLower(by) {
		case "industry":
			key = strings.TrimSpace(c.Industry)
		case "country":
			key = strings.TrimSpace(c.Country)
		case "city":
			key = strings.TrimSpace(c.City)
		default:
			key = strings.TrimSpace(c.Industry)
		}
		if key == "" {
			key = "Unspecified"
		}
		if _, ok := m[key]; !ok {
			order = append(order, key)
		}
		m[key] = append(m[key], c)
	}
	out := make([]CompanyGroup, 0, len(order))
	for _, k := range order {
		out = append(out, CompanyGroup{Label: k, Companies: m[k]})
	}
	return out
}
