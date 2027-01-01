package web

import (
	"bytes"
	"context"
	"encoding/csv"
	"fmt"
	"io"
	"math"
	"net/http"
	"strconv"
	"strings"
	"time"

	"github.com/driver005/manja/internal/store"
)

const maxCSVBytes = 1 << 20 // 1 MB
const maxCSVErrors = 15
const maxCSVRows = 2000

type ImportColumn struct {
	Name     string
	Required bool
	Note     string
}

type csvEntityDef struct {
	Entity  string
	Label   string
	Plural  string
	Route   string
	Active  string
	Columns []ImportColumn
}

func csvDefinition(entity string) (csvEntityDef, bool) {
	switch entity {
	case "company":
		return csvEntityDef{
			Entity: "company", Label: "company", Plural: "companies", Route: "/companies", Active: "companies",
			Columns: []ImportColumn{
				{Name: "name", Required: true, Note: "Company name."},
				{Name: "domain", Note: "Website domain, for example acme.com."},
				{Name: "industry", Note: "Industry or sector."},
				{Name: "employees", Note: "Whole number of employees."},
				{Name: "city", Note: "City."},
				{Name: "country", Note: "Country."},
				{Name: "description", Note: "Free-text context."},
			},
		}, true
	case "person":
		return csvEntityDef{
			Entity: "person", Label: "person", Plural: "people", Route: "/people", Active: "people",
			Columns: []ImportColumn{
				{Name: "first_name", Required: true, Note: "First name."},
				{Name: "last_name", Note: "Last name."},
				{Name: "email", Note: "Valid email address."},
				{Name: "phone", Note: "Phone number."},
				{Name: "job_title", Note: "Role or job title."},
				{Name: "company", Note: "Existing company name or domain. Must already exist in this workspace."},
				{Name: "city", Note: "City."},
				{Name: "country", Note: "Country."},
				{Name: "description", Note: "Free-text context."},
			},
		}, true
	case "opportunity":
		return csvEntityDef{
			Entity: "opportunity", Label: "opportunity", Plural: "opportunities", Route: "/opportunities", Active: "opportunities",
			Columns: []ImportColumn{
				{Name: "name", Required: true, Note: "Opportunity name."},
				{Name: "company", Note: "Existing company name or domain."},
				{Name: "contact", Note: "Existing person's full name or email."},
				{Name: "stage", Note: "Existing pipeline stage name. Defaults to the first open stage."},
				{Name: "amount", Note: "Deal value, for example 185000 or 42,500.50."},
				{Name: "currency", Note: "Three-letter code. Defaults to USD."},
				{Name: "close_date", Note: "Expected close date as YYYY-MM-DD."},
				{Name: "description", Note: "Free-text context."},
			},
		}, true
	default:
		return csvEntityDef{}, false
	}
}

func csvDefinitionHeaders(def csvEntityDef) []string {
	headers := make([]string, 0, len(def.Columns))
	for _, column := range def.Columns {
		headers = append(headers, column.Name)
	}
	return headers
}

func writeCSV(w http.ResponseWriter, filename string, header []string, rows [][]string) {
	w.Header().Set("Content-Type", "text/csv; charset=utf-8")
	w.Header().Set("Content-Disposition", `attachment; filename="`+filename+`"`)
	w.Header().Set("Cache-Control", "no-store")
	writer := csv.NewWriter(w)
	_ = writer.Write(header)
	for _, row := range rows {
		_ = writer.Write(row)
	}
	writer.Flush()
}

// exportCSV returns a handler for one entity's active records.
func (s *Server) exportCSV(entity string) http.HandlerFunc {
	return s.requireAuth(func(w http.ResponseWriter, r *http.Request) {
		auth, _ := authFrom(r)
		ws := auth.Identity.Workspace.ID
		search := clean(r.URL.Query().Get("search"))
		dateSuffix := time.Now().Format("2006-01-02")

		switch entity {
		case "company":
			companies, err := s.store.ListCompanies(r.Context(), ws, store.CompanyFilter{Search: search})
			if err != nil {
				s.handleStoreError(w, r, err)
				return
			}
			rows := make([][]string, 0, len(companies))
			for _, c := range companies {
				employees := ""
				if c.Employees > 0 {
					employees = strconv.Itoa(c.Employees)
				}
				rows = append(rows, []string{c.Name, c.Domain, c.Industry, employees, c.City, c.Country, c.Description})
			}
			writeCSV(w, "companies-"+dateSuffix+".csv", csvDefinitionHeaders(mustCSVDef("company")), rows)
		case "person":
			people, err := s.store.ListPeople(r.Context(), ws, store.PersonFilter{Search: search})
			if err != nil {
				s.handleStoreError(w, r, err)
				return
			}
			rows := make([][]string, 0, len(people))
			for _, p := range people {
				rows = append(rows, []string{p.FirstName, p.LastName, p.Email, p.Phone, p.JobTitle, p.CompanyName, p.City, p.Country, p.Description})
			}
			writeCSV(w, "people-"+dateSuffix+".csv", csvDefinitionHeaders(mustCSVDef("person")), rows)
		case "opportunity":
			opportunities, err := s.store.ListOpportunities(r.Context(), ws, store.OpportunityFilter{Search: search})
			if err != nil {
				s.handleStoreError(w, r, err)
				return
			}
			rows := make([][]string, 0, len(opportunities))
			for _, o := range opportunities {
				closeDate := ""
				if o.CloseDate != nil {
					closeDate = o.CloseDate.Format("2006-01-02")
				}
				rows = append(rows, []string{o.Name, o.CompanyName, o.ContactName, o.StageName, strconv.FormatFloat(o.Amount, 'f', 2, 64), o.Currency, closeDate, o.Description})
			}
			writeCSV(w, "opportunities-"+dateSuffix+".csv", csvDefinitionHeaders(mustCSVDef("opportunity")), rows)
		default:
			s.notFound(w, r)
		}
	})
}

func mustCSVDef(entity string) csvEntityDef {
	def, _ := csvDefinition(entity)
	return def
}

func (s *Server) sampleCSV(entity string) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		def, ok := csvDefinition(entity)
		if !ok {
			http.NotFound(w, r)
			return
		}
		var row []string
		switch entity {
		case "company":
			row = []string{"Acme Robotics", "acmerobotics.io", "Robotics", "240", "San Francisco", "United States", "Autonomous warehouse robotics."}
		case "person":
			row = []string{"Maya", "Chen", "maya.chen@acmerobotics.io", "+1 415 555 0142", "VP, Operations", "Acme Robotics", "San Francisco", "United States", "Owns warehouse automation rollout."}
		case "opportunity":
			row = []string{"Acme fleet expansion", "Acme Robotics", "Maya Chen", "Qualified", "185000", "USD", time.Now().AddDate(0, 0, 30).Format("2006-01-02"), "Expansion to eleven distribution centres."}
		}
		writeCSV(w, def.Entity+"-import-sample.csv", csvDefinitionHeaders(def), [][]string{row})
	}
}

func (s *Server) importPage(entity string) http.HandlerFunc {
	def, ok := csvDefinition(entity)
	return s.requireAuth(func(w http.ResponseWriter, r *http.Request) {
		if !ok {
			s.notFound(w, r)
			return
		}
		s.renderImport(w, r, http.StatusOK, def, nil)
	})
}

func (s *Server) importHistory(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	entityType := clean(r.URL.Query().Get("type"))
	limit := 100
	if v := clean(r.URL.Query().Get("limit")); v != "" {
		if n, err := strconv.Atoi(v); err == nil && n > 0 && n <= 500 { limit = n }
	}
	items, _ := s.store.ListRecentImportActivitiesByType(r.Context(), auth.Identity.Workspace.ID, entityType, limit)
	s.render(w, r, http.StatusOK, "import-history", ImportHistoryPage{
		Page:  s.page(r, "Import history", "settings"),
		Items: items,
		FilterType: entityType,
	})
}

func (s *Server) importHistoryCSV(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	entityType := clean(r.URL.Query().Get("type"))
	items, _ := s.store.ListRecentImportActivitiesByType(r.Context(), auth.Identity.Workspace.ID, entityType, 500)
	rows := make([][]string, 0, len(items))
	for _, it := range items {
		rows = append(rows, []string{it.CreatedAt.Format("2006-01-02 15:04:05"), it.ActorName, it.Type, it.Summary})
	}
	writeCSV(w, "import-history.csv", []string{"created_at","actor","type","summary"}, rows)
}

func (s *Server) renderImport(w http.ResponseWriter, r *http.Request, status int, def csvEntityDef, errors []string) {
	auth, _ := authFrom(r)
	history, _ := s.store.ListRecentImportActivities(r.Context(), auth.Identity.Workspace.ID, 8)
	data := ImportPage{
		Page:      s.page(r, "Import "+def.Plural, def.Active),
		Entity:    def.Entity,
		Plural:    def.Plural,
		Columns:   def.Columns,
		Errors:    errors,
		ActionURL: def.Route + "/import",
		SampleURL: def.Route + "/import/sample.csv",
		BackURL:   def.Route,
		History:   history,
	}
	s.render(w, r, status, "import", data)
}

func (s *Server) importCSV(entity string) http.HandlerFunc {
	def, ok := csvDefinition(entity)
	return s.requireAuth(func(w http.ResponseWriter, r *http.Request) {
		if !ok {
			s.notFound(w, r)
			return
		}
		if !s.validCSRF(w, r) {
			s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
			return
		}
		if r.MultipartForm != nil {
			defer func() { _ = r.MultipartForm.RemoveAll() }()
		}
		file, header, err := r.FormFile("file")
		if err != nil {
			s.renderImport(w, r, http.StatusUnprocessableEntity, def, []string{"Choose a CSV file to import."})
			return
		}
		defer file.Close()
		data, err := io.ReadAll(io.LimitReader(file, maxCSVBytes+1))
		if err != nil {
			s.renderImport(w, r, http.StatusUnprocessableEntity, def, []string{"The uploaded file could not be read."})
			return
		}
		if len(data) > maxCSVBytes {
			s.renderImport(w, r, http.StatusUnprocessableEntity, def, []string{"The CSV is larger than 1 MB. Split it into smaller files."})
			return
		}

		auth, _ := authFrom(r)
		mode := strings.ToLower(strings.TrimSpace(r.FormValue("mode")))
		if mode != "upsert" && mode != "update" { mode = "create" }
		count, rowErrors, err := s.importCSVData(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID, def, header.Filename, data, mode)
		if err != nil {
			s.handleStoreError(w, r, err)
			return
		}
		if len(rowErrors) > 0 {
			s.renderImport(w, r, http.StatusUnprocessableEntity, def, rowErrors)
			return
		}
		noun := def.Plural
		if count == 1 { noun = def.Label }
		verb := "Imported"
		if mode == "upsert" { verb = "Upserted" }
		if mode == "update" { verb = "Updated" }
		redirectFlash(w, r, def.Route, fmt.Sprintf("%s %d %s.", verb, count, noun))
	})
}

func normalizeCSVHeader(value string) string {
	value = strings.TrimPrefix(value, "\ufeff")
	value = strings.ToLower(strings.TrimSpace(value))
	value = strings.NewReplacer(" ", "_", "-", "_").Replace(value)
	return value
}

func importErrorSummary(errors []string) []string {
	if len(errors) <= maxCSVErrors {
		return errors
	}
	remaining := len(errors) - maxCSVErrors
	out := append([]string{}, errors[:maxCSVErrors]...)
	return append(out, fmt.Sprintf("…and %d more errors. Fix these rows and upload again.", remaining))
}

func (s *Server) importCSVData(ctx context.Context, workspaceID, actorID string, def csvEntityDef, filename string, data []byte, mode string) (int, []string, error) {
	reader := csv.NewReader(bytes.NewReader(data))
	reader.FieldsPerRecord = -1
	reader.TrimLeadingSpace = true
	records, err := reader.ReadAll()
	if err != nil {
		return 0, []string{"Could not read the CSV. Check for unclosed quotes and try again."}, nil
	}
	// Drop fully blank rows.
	rows := make([][]string, 0, len(records))
	for _, record := range records {
		blank := true
		for _, field := range record {
			if strings.TrimSpace(field) != "" {
				blank = false
				break
			}
		}
		if !blank {
			rows = append(rows, record)
		}
	}
	if len(rows) == 0 {
		return 0, []string{"The file is empty. Download the sample CSV to see the expected columns."}, nil
	}
	headerIndex := make(map[string]int, len(rows[0]))
	for i, rawHeader := range rows[0] {
		header := normalizeCSVHeader(rawHeader)
		if header == "" {
			continue
		}
		if _, exists := headerIndex[header]; exists {
			return 0, []string{fmt.Sprintf("The header column %q appears more than once.", header)}, nil
		}
		headerIndex[header] = i
	}
	for _, column := range def.Columns {
		if column.Required {
			if _, exists := headerIndex[column.Name]; !exists {
				return 0, []string{fmt.Sprintf("The required column %q is missing from the header row.", column.Name)}, nil
			}
		}
	}
	dataRows := rows[1:]
	if len(dataRows) == 0 {
		return 0, []string{"The file has a header row but no data rows."}, nil
	}
	if len(dataRows) > maxCSVRows {
		return 0, []string{fmt.Sprintf("This file has %d rows. Import at most %d rows at a time.", len(dataRows), maxCSVRows)}, nil
	}

	cell := func(row []string, name string) string {
		index, ok := headerIndex[name]
		if !ok || index >= len(row) {
			return ""
		}
		return strings.TrimSpace(row[index])
	}
	rowErrors := make([]string, 0)
	addError := func(rowNumber int, message string) {
		rowErrors = append(rowErrors, fmt.Sprintf("Row %d: %s", rowNumber, message))
	}

	switch def.Entity {
	case "company":
		inputs := make([]store.CompanyInput, 0, len(dataRows))
		for i, row := range dataRows {
			rowNumber := i + 2
			in := store.CompanyInput{
				Name: clean(cell(row, "name")), Domain: strings.ToLower(clean(cell(row, "domain"))),
				Industry: clean(cell(row, "industry")), City: clean(cell(row, "city")),
				Country: clean(cell(row, "country")), Description: clean(cell(row, "description")),
			}
			if in.Name == "" {
				addError(rowNumber, "name is required.")
			} else if len([]rune(in.Name)) > 160 {
				addError(rowNumber, "keep name under 160 characters.")
			}
			if in.Domain != "" {
				in.Domain = strings.TrimPrefix(strings.TrimPrefix(in.Domain, "https://"), "http://")
				in.Domain = strings.TrimSuffix(in.Domain, "/")
				if strings.ContainsAny(in.Domain, " /?#") || len(in.Domain) > 200 {
					addError(rowNumber, "domain is not valid.")
				}
			}
			if len([]rune(in.Industry)) > 100 {
				addError(rowNumber, "keep industry under 100 characters.")
			}
			if raw := cell(row, "employees"); raw != "" {
				value, err := strconv.Atoi(raw)
				if err != nil || value < 0 || value > 10_000_000 {
					addError(rowNumber, "employees must be a whole number.")
				} else {
					in.Employees = value
				}
			}
			if len([]rune(in.City)) > 100 || len([]rune(in.Country)) > 100 {
				addError(rowNumber, "keep city and country under 100 characters.")
			}
			if len([]rune(in.Description)) > 5000 {
				addError(rowNumber, "keep description under 5,000 characters.")
			}
			inputs = append(inputs, in)
		}
		if len(rowErrors) > 0 {
			return 0, importErrorSummary(rowErrors), nil
		}
		if mode == "upsert" {
			count, err := s.store.UpsertCompanies(ctx, workspaceID, actorID, filename, inputs)
			return count, nil, err
		}
		if mode == "update" {
			count, err := s.store.UpdateCompanies(ctx, workspaceID, actorID, filename, inputs)
			return count, nil, err
		}
		count, err := s.store.ImportCompanies(ctx, workspaceID, actorID, filename, inputs)
		return count, nil, err

	case "person":
		companies, err := s.store.ListCompanies(ctx, workspaceID, store.CompanyFilter{})
		if err != nil {
			return 0, nil, err
		}
		companyByKey := make(map[string]string, len(companies)*2)
		for _, c := range companies {
			companyByKey[strings.ToLower(c.Name)] = c.ID
			if c.Domain != "" {
				companyByKey[strings.ToLower(c.Domain)] = c.ID
			}
		}
		inputs := make([]store.PersonInput, 0, len(dataRows))
		for i, row := range dataRows {
			rowNumber := i + 2
			in := store.PersonInput{
				FirstName: clean(cell(row, "first_name")), LastName: clean(cell(row, "last_name")),
				Email: strings.ToLower(clean(cell(row, "email"))), Phone: clean(cell(row, "phone")),
				JobTitle: clean(cell(row, "job_title")), City: clean(cell(row, "city")),
				Country: clean(cell(row, "country")), Description: clean(cell(row, "description")),
			}
			if in.FirstName == "" {
				addError(rowNumber, "first_name is required.")
			} else if len([]rune(in.FirstName)) > 100 || len([]rune(in.LastName)) > 100 {
				addError(rowNumber, "keep names under 100 characters.")
			}
			if in.Email != "" && !validEmail(in.Email) {
				addError(rowNumber, "email is not valid.")
			}
			if len([]rune(in.Phone)) > 60 || len([]rune(in.JobTitle)) > 150 {
				addError(rowNumber, "keep phone under 60 and job_title under 150 characters.")
			}
			if len([]rune(in.City)) > 100 || len([]rune(in.Country)) > 100 {
				addError(rowNumber, "keep city and country under 100 characters.")
			}
			if len([]rune(in.Description)) > 5000 {
				addError(rowNumber, "keep description under 5,000 characters.")
			}
			if companyName := cell(row, "company"); companyName != "" {
				companyID, ok := companyByKey[strings.ToLower(companyName)]
				if !ok {
					addError(rowNumber, fmt.Sprintf("company %q was not found in this workspace.", companyName))
				} else {
					in.CompanyID = companyID
				}
			}
			inputs = append(inputs, in)
		}
		if len(rowErrors) > 0 {
			return 0, importErrorSummary(rowErrors), nil
		}
		if mode == "upsert" {
			count, err := s.store.UpsertPeople(ctx, workspaceID, actorID, filename, inputs)
			return count, nil, err
		}
		if mode == "update" {
			count, err := s.store.UpdatePeople(ctx, workspaceID, actorID, filename, inputs)
			return count, nil, err
		}
		count, err := s.store.ImportPeople(ctx, workspaceID, actorID, filename, inputs)
		return count, nil, err

	case "opportunity":
		companies, err := s.store.ListCompanies(ctx, workspaceID, store.CompanyFilter{})
		if err != nil {
			return 0, nil, err
		}
		companyByKey := make(map[string]string, len(companies)*2)
		for _, c := range companies {
			companyByKey[strings.ToLower(c.Name)] = c.ID
			if c.Domain != "" {
				companyByKey[strings.ToLower(c.Domain)] = c.ID
			}
		}
		people, err := s.store.ListPeople(ctx, workspaceID, store.PersonFilter{})
		if err != nil {
			return 0, nil, err
		}
		personByKey := make(map[string]string, len(people)*2)
		for _, p := range people {
			personByKey[strings.ToLower(p.FullName())] = p.ID
			if p.Email != "" {
				personByKey[strings.ToLower(p.Email)] = p.ID
			}
		}
		stages, err := s.store.ListStages(ctx, workspaceID)
		if err != nil {
			return 0, nil, err
		}
		stageByName := make(map[string]store.Stage, len(stages))
		defaultStageID := ""
		for _, stage := range stages {
			stageByName[strings.ToLower(stage.Name)] = stage
			if defaultStageID == "" && !stage.IsWon && !stage.IsLost {
				defaultStageID = stage.ID
			}
		}
		inputs := make([]store.OpportunityInput, 0, len(dataRows))
		for i, row := range dataRows {
			rowNumber := i + 2
			in := store.OpportunityInput{
				Name: clean(cell(row, "name")), Description: clean(cell(row, "description")),
				Currency: strings.ToUpper(clean(cell(row, "currency"))), StageID: defaultStageID,
			}
			if in.Name == "" {
				addError(rowNumber, "name is required.")
			} else if len([]rune(in.Name)) > 180 {
				addError(rowNumber, "keep name under 180 characters.")
			}
			if companyName := cell(row, "company"); companyName != "" {
				companyID, ok := companyByKey[strings.ToLower(companyName)]
				if !ok {
					addError(rowNumber, fmt.Sprintf("company %q was not found in this workspace.", companyName))
				} else {
					in.CompanyID = companyID
				}
			}
			if contact := cell(row, "contact"); contact != "" {
				personID, ok := personByKey[strings.ToLower(contact)]
				if !ok {
					addError(rowNumber, fmt.Sprintf("contact %q was not found in this workspace.", contact))
				} else {
					in.ContactID = personID
				}
			}
			if stageName := cell(row, "stage"); stageName != "" {
				stage, ok := stageByName[strings.ToLower(stageName)]
				if !ok {
					addError(rowNumber, fmt.Sprintf("stage %q was not found in this pipeline.", stageName))
				} else {
					in.StageID = stage.ID
				}
			}
			if in.StageID == "" {
				addError(rowNumber, "no open pipeline stage is available.")
			}
			if rawAmount := cell(row, "amount"); rawAmount != "" {
				cleaned := strings.NewReplacer(",", "", "$", "", "€", "", "£", "", " ", "").Replace(rawAmount)
				amount, err := strconv.ParseFloat(cleaned, 64)
				if err != nil || math.IsNaN(amount) || math.IsInf(amount, 0) || amount < 0 || amount > 1_000_000_000_000 {
					addError(rowNumber, "amount is not a valid non-negative number.")
				} else {
					in.Amount = math.Round(amount*100) / 100
				}
			}
			if in.Currency == "" {
				in.Currency = "USD"
			}
			if len(in.Currency) != 3 || strings.IndexFunc(in.Currency, func(r rune) bool { return r < 'A' || r > 'Z' }) != -1 {
				addError(rowNumber, "currency must be a three-letter code.")
			}
			if rawDate := cell(row, "close_date"); rawDate != "" {
				parsed, err := time.Parse("2006-01-02", rawDate)
				if err != nil {
					addError(rowNumber, "close_date must use YYYY-MM-DD.")
				} else {
					date := time.Date(parsed.Year(), parsed.Month(), parsed.Day(), 0, 0, 0, 0, time.UTC)
					in.CloseDate = &date
				}
			}
			if len([]rune(in.Description)) > 5000 {
				addError(rowNumber, "keep description under 5,000 characters.")
			}
			inputs = append(inputs, in)
		}
		if len(rowErrors) > 0 {
			return 0, importErrorSummary(rowErrors), nil
		}
		if mode == "upsert" {
			count, err := s.store.UpsertOpportunities(ctx, workspaceID, actorID, filename, inputs)
			return count, nil, err
		}
		if mode == "update" {
			count, err := s.store.UpdateOpportunities(ctx, workspaceID, actorID, filename, inputs)
			return count, nil, err
		}
		count, err := s.store.ImportOpportunities(ctx, workspaceID, actorID, filename, inputs)
		return count, nil, err
	}
	return 0, []string{"Unsupported import type."}, nil
}
