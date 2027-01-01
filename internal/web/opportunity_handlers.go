package web

import (
	"encoding/json"
	"errors"
	"io"
	"math"
	"net/http"
	"strconv"
	"strings"
	"time"

	"github.com/driver005/manja/internal/store"
)

var supportedCurrencies = []string{"USD", "EUR", "GBP", "CAD", "AUD", "JPY", "SEK", "NOK", "DKK"}

func (s *Server) opportunityDeps(r *http.Request) ([]store.Stage, []store.Option, []store.Option, error) {
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	stages, err := s.store.ListStages(r.Context(), ws)
	if err != nil {
		return nil, nil, nil, err
	}
	companies, err := s.store.ListCompanyOptions(r.Context(), ws)
	if err != nil {
		return nil, nil, nil, err
	}
	people, err := s.store.ListPersonOptions(r.Context(), ws)
	if err != nil {
		return nil, nil, nil, err
	}
	return stages, companies, people, nil
}

func (s *Server) opportunitiesIndex(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	search := clean(r.URL.Query().Get("search"))
	groupBy := clean(r.URL.Query().Get("group_by"))
	status := clean(r.URL.Query().Get("status"))
	view := r.URL.Query().Get("view")
	switch view {
	case "table", "calendar":
	default:
		view = "board"
	}
	now := time.Now()
	month := time.Date(now.Year(), now.Month(), 1, 0, 0, 0, 0, time.Local)
	if rawMonth := r.URL.Query().Get("month"); rawMonth != "" {
		if parsed, err := time.Parse("2006-01", rawMonth); err == nil {
			month = parsed
		}
	}
	page := s.page(r, "Opportunities", "opportunities")
	savedView := s.attachSavedViews(r, &page, "opportunity", "/opportunities")
	var filters savedViewFilters
	if savedView != nil {
		filters = parseSavedViewFilters(savedView.Filters)
		if search == "" {
			search = savedView.Search
		}
		if groupBy == "" {
			groupBy = filters.GroupBy
		}
	}
	stages, err := s.store.ListStages(r.Context(), ws)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	opportunities, err := s.store.ListOpportunities(r.Context(), ws, store.OpportunityFilter{Search: search, Status: status})
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	if savedView != nil {
		opportunities = filterOpportunitiesBySavedView(opportunities, filters)
		sortOpportunitiesBySavedView(opportunities, savedView.Sort)
	}

	var totalValue float64
	byStage := make(map[string][]store.Opportunity, len(stages))
	for _, o := range opportunities {
		byStage[o.StageID] = append(byStage[o.StageID], o)
		if !o.StageIsWon && !o.StageIsLost {
			totalValue += o.Amount
		}
	}
	columns := make([]BoardColumn, 0, len(stages))
	for _, stage := range stages {
		columns = append(columns, BoardColumn{Stage: stage, Opportunities: byStage[stage.ID]})
	}

	data := OpportunitiesPage{
		Page:          page,
		Opportunities: opportunities,
		Columns:       columns,
		Stages:        stages,
		Search:        search,
		View:          view,
		GroupBy:       groupBy,
		Status:        status,
		Total:         len(opportunities),
		TotalValue:    totalValue,
		Calendar:      buildCalendarMonth(month, opportunities, now),
	}
	if groupBy != "" {
		data.Groups = groupOpportunities(opportunities, groupBy)
	}
	s.render(w, r, http.StatusOK, "opportunities", data)
}

func groupOpportunities(items []store.Opportunity, by string) []OpportunityGroup {
	order := []string{}
	m := map[string][]store.Opportunity{}
	for _, o := range items {
		key := ""
		switch strings.ToLower(strings.TrimSpace(by)) {
		case "stage", "stage_name":
			key = strings.TrimSpace(o.StageName)
		case "company", "company_name":
			key = strings.TrimSpace(o.CompanyName)
		case "owner", "owner_name":
			key = strings.TrimSpace(o.OwnerName)
		case "currency":
			key = strings.TrimSpace(o.Currency)
		case "contact", "contact_name":
			key = strings.TrimSpace(o.ContactName)
		default:
			key = strings.TrimSpace(o.StageName)
		}
		if key == "" {
			key = "Unspecified"
		}
		if _, ok := m[key]; !ok {
			order = append(order, key)
		}
		m[key] = append(m[key], o)
	}
	out := make([]OpportunityGroup, 0, len(order))
	for _, k := range order {
		out = append(out, OpportunityGroup{Label: k, Opportunities: m[k]})
	}
	return out
}

func (s *Server) opportunityNew(w http.ResponseWriter, r *http.Request) {
	stages, companies, people, err := s.opportunityDeps(r)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	defs, err := s.customFieldDefs(r, "opportunity")
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	stageID := clean(r.URL.Query().Get("stage_id"))
	validStage := false
	defaultStage := ""
	for _, stage := range stages {
		if !stage.IsWon && !stage.IsLost && defaultStage == "" {
			defaultStage = stage.ID
		}
		if stage.ID == stageID {
			validStage = true
		}
	}
	if !validStage {
		stageID = defaultStage
	}
	data := OpportunityFormPage{
		Page: s.page(r, "New opportunity", "opportunities"),
		Form: OpportunityForm{
			CompanyID: clean(r.URL.Query().Get("company_id")),
			ContactID: clean(r.URL.Query().Get("contact_id")),
			StageID:   stageID,
			Currency:  "USD",
		},
		Errors:       map[string]string{},
		ActionURL:    "/opportunities",
		CancelURL:    "/opportunities",
		Stages:       stages,
		Companies:    companies,
		People:       people,
		Currencies:   supportedCurrencies,
		CustomFields: customFieldInputsFromValues(defs, nil),
	}
	s.render(w, r, http.StatusOK, "opportunity_form", data)
}

func parseOpportunityForm(r *http.Request, stages []store.Stage) (store.OpportunityInput, OpportunityForm, map[string]string) {
	form := OpportunityForm{
		Name:        clean(r.PostFormValue("name")),
		CompanyID:   clean(r.PostFormValue("company_id")),
		ContactID:   clean(r.PostFormValue("contact_id")),
		StageID:     clean(r.PostFormValue("stage_id")),
		Amount:      clean(r.PostFormValue("amount")),
		Currency:    strings.ToUpper(clean(r.PostFormValue("currency"))),
		CloseDate:   clean(r.PostFormValue("close_date")),
		Description: clean(r.PostFormValue("description")),
	}
	errs := map[string]string{}
	if form.Name == "" {
		errs["name"] = "Opportunity name is required."
	} else if len([]rune(form.Name)) > 180 {
		errs["name"] = "Keep the name under 180 characters."
	}

	stageOK := false
	for _, stage := range stages {
		if stage.ID == form.StageID {
			stageOK = true
			break
		}
	}
	if !stageOK {
		errs["stage_id"] = "Choose a pipeline stage."
	}

	var amount float64
	if raw := strings.ReplaceAll(form.Amount, ",", ""); raw != "" {
		value, err := strconv.ParseFloat(raw, 64)
		if err != nil || math.IsNaN(value) || math.IsInf(value, 0) || value < 0 || value > 1_000_000_000_000 {
			errs["amount"] = "Enter a valid amount of zero or more."
		} else {
			amount = math.Round(value*100) / 100
		}
	}
	if form.Currency == "" {
		form.Currency = "USD"
	}
	if len(form.Currency) != 3 || strings.IndexFunc(form.Currency, func(r rune) bool { return r < 'A' || r > 'Z' }) != -1 {
		errs["currency"] = "Use a three-letter currency code."
	}

	var closeDate *time.Time
	if form.CloseDate != "" {
		parsed, err := time.Parse("2006-01-02", form.CloseDate)
		if err != nil {
			errs["close_date"] = "Enter a valid close date."
		} else {
			date := time.Date(parsed.Year(), parsed.Month(), parsed.Day(), 0, 0, 0, 0, time.UTC)
			closeDate = &date
		}
	}
	if len([]rune(form.Description)) > 5000 {
		errs["description"] = "Keep the description under 5,000 characters."
	}

	in := store.OpportunityInput{
		Name: form.Name, CompanyID: form.CompanyID, ContactID: form.ContactID, StageID: form.StageID,
		Amount: amount, Currency: form.Currency, CloseDate: closeDate, Description: form.Description,
	}
	return in, form, errs
}

func (s *Server) opportunityCreate(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	stages, companies, people, err := s.opportunityDeps(r)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	defs, err := s.customFieldDefs(r, "opportunity")
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	in, form, errs := parseOpportunityForm(r, stages)
	in.CustomFields = parseCustomFields(r, defs, errs)
	renderInvalid := func() {
		data := OpportunityFormPage{
			Page: s.page(r, "New opportunity", "opportunities"), Form: form, Errors: errs,
			ActionURL: "/opportunities", CancelURL: "/opportunities", Stages: stages,
			Companies: companies, People: people, Currencies: supportedCurrencies,
			CustomFields: customFieldInputsFromRequest(r, defs, errs),
		}
		s.render(w, r, http.StatusUnprocessableEntity, "opportunity_form", data)
	}
	if len(errs) > 0 {
		renderInvalid()
		return
	}
	id, err := s.store.CreateOpportunity(r.Context(), ws, auth.Identity.User.ID, in)
	if errors.Is(err, store.ErrNotFound) {
		errs["form"] = "A selected company, contact, or stage is no longer available. Refresh and try again."
		renderInvalid()
		return
	}
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/opportunities/"+id, "Opportunity created.")
}

func (s *Server) opportunityShow(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	id := r.PathValue("id")
	opportunity, err := s.store.GetOpportunity(r.Context(), ws, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	stages, err := s.store.ListStages(r.Context(), ws)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	notes, err := s.store.ListNotes(r.Context(), ws, "opportunity", id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	activities, err := s.store.ListActivities(r.Context(), ws, "opportunity", id, 20)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	attachments, err := s.store.ListAttachments(r.Context(), ws, "opportunity", id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	interactions, err := s.store.ListInteractions(r.Context(), ws, "opportunity", id, 50)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	defs, err := s.customFieldDefs(r, "opportunity")
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	stageError := ""
	if r.URL.Query().Get("error") == "stage" {
		stageError = "Choose a valid stage before moving the opportunity."
	}
	data := OpportunityPage{
		Page:         s.page(r, opportunity.Name, "opportunities"),
		Opportunity:  opportunity,
		Stages:       stages,
		Notes:        notes,
		Activities:   activities,
		Attachments:  attachments,
		Interactions: interactions,
		NoteError:    noteError(r),
		StageError:   stageError,
		CustomFields: customFieldViews(defs, opportunity.CustomFields),
	}
	s.render(w, r, http.StatusOK, "opportunity_show", data)
}

func opportunityFormFromModel(o store.Opportunity) OpportunityForm {
	form := OpportunityForm{
		Name: o.Name, CompanyID: o.CompanyID, ContactID: o.ContactID, StageID: o.StageID,
		Amount: strconv.FormatFloat(o.Amount, 'f', -1, 64), Currency: o.Currency, Description: o.Description,
	}
	if o.CloseDate != nil {
		form.CloseDate = o.CloseDate.Format("2006-01-02")
	}
	return form
}

func (s *Server) opportunityEdit(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	opportunity, err := s.store.GetOpportunity(r.Context(), ws, r.PathValue("id"))
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	stages, companies, people, err := s.opportunityDeps(r)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	defs, err := s.customFieldDefs(r, "opportunity")
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	data := OpportunityFormPage{
		Page: s.page(r, "Edit "+opportunity.Name, "opportunities"),
		Form: opportunityFormFromModel(opportunity), Errors: map[string]string{}, IsEdit: true,
		ActionURL: "/opportunities/" + opportunity.ID, CancelURL: "/opportunities/" + opportunity.ID,
		Stages: stages, Companies: companies, People: people, Currencies: supportedCurrencies,
		CustomFields: customFieldInputsFromValues(defs, opportunity.CustomFields),
	}
	s.render(w, r, http.StatusOK, "opportunity_form", data)
}

func (s *Server) opportunityUpdate(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	ws := auth.Identity.Workspace.ID
	id := r.PathValue("id")
	opportunity, err := s.store.GetOpportunity(r.Context(), ws, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	stages, companies, people, err := s.opportunityDeps(r)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	defs, err := s.customFieldDefs(r, "opportunity")
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	in, form, errs := parseOpportunityForm(r, stages)
	in.CustomFields = parseCustomFields(r, defs, errs)
	renderInvalid := func() {
		data := OpportunityFormPage{
			Page: s.page(r, "Edit "+opportunity.Name, "opportunities"), Form: form, Errors: errs, IsEdit: true,
			ActionURL: "/opportunities/" + id, CancelURL: "/opportunities/" + id, Stages: stages,
			Companies: companies, People: people, Currencies: supportedCurrencies,
			CustomFields: customFieldInputsFromRequest(r, defs, errs),
		}
		s.render(w, r, http.StatusUnprocessableEntity, "opportunity_form", data)
	}
	if len(errs) > 0 {
		renderInvalid()
		return
	}
	if err := s.store.UpdateOpportunity(r.Context(), ws, auth.Identity.User.ID, id, in); err != nil {
		if errors.Is(err, store.ErrNotFound) {
			errs["form"] = "A selected company, contact, or stage is no longer available. Refresh and try again."
			renderInvalid()
			return
		}
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/opportunities/"+id, "Opportunity updated.")
}

func (s *Server) opportunityArchive(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	if err := s.store.ArchiveOpportunity(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID, r.PathValue("id")); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/opportunities", "Opportunity archived.")
}

func (s *Server) opportunityStage(w http.ResponseWriter, r *http.Request) {
	isJSON := strings.HasPrefix(r.Header.Get("Content-Type"), "application/json")
	if !s.validCSRF(w, r) {
		if isJSON {
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(http.StatusForbidden)
			_, _ = w.Write([]byte(`{"ok":false,"error":"Request expired. Refresh the page."}`))
			return
		}
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	stageID := clean(r.PostFormValue("stage_id"))
	if isJSON {
		var payload struct {
			StageID string `json:"stageId"`
		}
		if err := json.NewDecoder(io.LimitReader(r.Body, 4096)).Decode(&payload); err == nil {
			stageID = clean(payload.StageID)
		}
	}
	auth, _ := authFrom(r)
	id := r.PathValue("id")
	if stageID == "" {
		if isJSON {
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(http.StatusUnprocessableEntity)
			_, _ = w.Write([]byte(`{"ok":false,"error":"Choose a stage."}`))
			return
		}
		http.Redirect(w, r, "/opportunities/"+id+"?error=stage", http.StatusSeeOther)
		return
	}
	err := s.store.MoveOpportunity(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID, id, stageID)
	if err != nil {
		if errors.Is(err, store.ErrNotFound) {
			if isJSON {
				w.Header().Set("Content-Type", "application/json")
				w.WriteHeader(http.StatusNotFound)
				_, _ = w.Write([]byte(`{"ok":false,"error":"Opportunity or stage not found."}`))
				return
			}
			if stageID != "" {
				if _, stageErr := s.store.GetOpportunity(r.Context(), auth.Identity.Workspace.ID, id); stageErr == nil {
					http.Redirect(w, r, "/opportunities/"+id+"?error=stage", http.StatusSeeOther)
					return
				}
			}
			s.notFound(w, r)
			return
		}
		if isJSON {
			s.logger.Error("move opportunity", "error", err)
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(http.StatusInternalServerError)
			_, _ = w.Write([]byte(`{"ok":false,"error":"Could not move the opportunity."}`))
			return
		}
		s.handleStoreError(w, r, err)
		return
	}
	if isJSON {
		w.Header().Set("Content-Type", "application/json")
		_, _ = w.Write([]byte(`{"ok":true}`))
		return
	}
	redirectFlash(w, r, "/opportunities/"+id, "Stage updated.")
}
