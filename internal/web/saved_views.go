package web

import (
	"encoding/json"
	"math"
	"net/http"
	"sort"
	"strconv"
	"strings"

	"github.com/driver005/manja/internal/store"
)

// savedViewFilters mirrors the structured filter shape stored by the
// saved-views extension so core list pages can apply saved views directly.
type savedViewFilters struct {
	Industry             string   `json:"industry,omitempty"`
	City                 string   `json:"city,omitempty"`
	Country              string   `json:"country,omitempty"`
	MinEmployees         *int     `json:"min_employees,omitempty"`
	MaxEmployees         *int     `json:"max_employees,omitempty"`
	HasOpenOpportunities *bool    `json:"has_open_opportunities,omitempty"`
	CompanyID            string   `json:"company_id,omitempty"`
	JobTitle             string   `json:"job_title,omitempty"`
	StageID              string   `json:"stage_id,omitempty"`
	StageName            string   `json:"stage_name,omitempty"`
	OwnerID              string   `json:"owner_id,omitempty"`
	CloseDateFrom        string   `json:"close_date_from,omitempty"`
	CloseDateTo          string   `json:"close_date_to,omitempty"`
	MinAmount            *float64 `json:"min_amount,omitempty"`
	MaxAmount            *float64 `json:"max_amount,omitempty"`
	Status               string   `json:"status,omitempty"`
	GroupBy              string   `json:"group_by,omitempty"`
}

func parseSavedViewFilters(raw []byte) savedViewFilters {
	var filters savedViewFilters
	trimmed := strings.TrimSpace(string(raw))
	if trimmed == "" || trimmed == "null" {
		return filters
	}
	_ = json.Unmarshal([]byte(trimmed), &filters)
	return filters
}

// attachSavedViews loads visible saved views for the current user and, when
// ?saved_view=<id> is present, returns the matching view for list filtering.
func (s *Server) attachSavedViews(r *http.Request, page *Page, entityType, path string) *store.SavedView {
	page.SavedViewPath = path
	auth, ok := authFrom(r)
	if !ok {
		return nil
	}
	ws := auth.Identity.Workspace.ID
	userID := auth.Identity.User.ID
	links, err := s.store.ListSavedViewsForEntity(r.Context(), ws, userID, entityType)
	if err != nil {
		s.logger.Error("load saved views", "error", err)
	} else {
		page.SavedViews = links
	}
	id := clean(r.URL.Query().Get("saved_view"))
	if id == "" {
		return nil
	}
	view, err := s.store.GetSavedViewForUser(r.Context(), ws, userID, id)
	if err != nil {
		s.logger.Error("load saved view", "error", err)
		return nil
	}
	if view == nil || view.EntityType != entityType {
		return nil
	}
	page.SavedViewID = view.ID
	page.SavedViewName = view.Name
	filters := parseSavedViewFilters(view.Filters)
	page.SavedViewFilters = savedViewFilterLabels(entityType, filters)
	return view
}

func savedViewFilterLabels(entityType string, filters savedViewFilters) []string {
	labels := make([]string, 0)
	addText := func(label, value string) {
		if strings.TrimSpace(value) != "" {
			labels = append(labels, label+": "+value)
		}
	}
	switch entityType {
	case "company":
		addText("Industry", filters.Industry)
		addText("City", filters.City)
		addText("Country", filters.Country)
		if filters.MinEmployees != nil {
			labels = append(labels, "Min employees: "+strconv.Itoa(*filters.MinEmployees))
		}
		if filters.MaxEmployees != nil {
			labels = append(labels, "Max employees: "+strconv.Itoa(*filters.MaxEmployees))
		}
		if filters.HasOpenOpportunities != nil {
			if *filters.HasOpenOpportunities {
				labels = append(labels, "Has open opportunities: Yes")
			} else {
				labels = append(labels, "Has open opportunities: No")
			}
		}
	case "person":
		addText("Company ID", filters.CompanyID)
		addText("City", filters.City)
		addText("Country", filters.Country)
		addText("Job title", filters.JobTitle)
	case "opportunity":
		addText("Stage ID", filters.StageID)
		addText("Stage name", filters.StageName)
		addText("Owner ID", filters.OwnerID)
		addText("Company ID", filters.CompanyID)
		addText("Close date from", filters.CloseDateFrom)
		addText("Close date to", filters.CloseDateTo)
		if filters.MinAmount != nil {
			labels = append(labels, "Min amount: "+strconv.FormatFloat(*filters.MinAmount, 'f', -1, 64))
		}
		if filters.MaxAmount != nil {
			labels = append(labels, "Max amount: "+strconv.FormatFloat(*filters.MaxAmount, 'f', -1, 64))
		}
		addText("Status", filters.Status)
	}
	return labels
}

func savedViewHostSort(entityType, sortValue string) string {
	switch entityType {
	case "company":
		switch sortValue {
		case "name_asc", "name_desc", "newest", "pipeline_desc":
			return sortValue
		}
	case "person":
		switch sortValue {
		case "newest", "company":
			return sortValue
		case "name_asc", "name":
			return "name"
		}
	}
	return ""
}

func matchesEqualFoldText(actual, expected string) bool {
	if strings.TrimSpace(expected) == "" {
		return true
	}
	return strings.EqualFold(strings.TrimSpace(actual), strings.TrimSpace(expected))
}

func filterCompaniesBySavedView(companies []store.Company, filters savedViewFilters, openCompanyIDs map[string]bool) []store.Company {
	filtered := make([]store.Company, 0, len(companies))
	for _, company := range companies {
		if !matchesEqualFoldText(company.Industry, filters.Industry) ||
			!matchesEqualFoldText(company.City, filters.City) ||
			!matchesEqualFoldText(company.Country, filters.Country) {
			continue
		}
		if filters.MinEmployees != nil && company.Employees < *filters.MinEmployees {
			continue
		}
		if filters.MaxEmployees != nil && company.Employees > *filters.MaxEmployees {
			continue
		}
		if filters.HasOpenOpportunities != nil && openCompanyIDs[company.ID] != *filters.HasOpenOpportunities {
			continue
		}
		filtered = append(filtered, company)
	}
	return filtered
}

func filterPeopleBySavedView(people []store.Person, filters savedViewFilters) []store.Person {
	filtered := make([]store.Person, 0, len(people))
	for _, person := range people {
		if filters.CompanyID != "" && person.CompanyID != filters.CompanyID {
			continue
		}
		if !matchesEqualFoldText(person.City, filters.City) ||
			!matchesEqualFoldText(person.Country, filters.Country) ||
			!matchesEqualFoldText(person.JobTitle, filters.JobTitle) {
			continue
		}
		filtered = append(filtered, person)
	}
	return filtered
}

func filterOpportunitiesBySavedView(opportunities []store.Opportunity, filters savedViewFilters) []store.Opportunity {
	filtered := make([]store.Opportunity, 0, len(opportunities))
	for _, opp := range opportunities {
		if filters.StageID != "" && opp.StageID != filters.StageID {
			continue
		}
		if !matchesEqualFoldText(opp.StageName, filters.StageName) ||
			!matchesEqualFoldText(opp.CompanyID, filters.CompanyID) {
			continue
		}
		if filters.OwnerID != "" && opp.OwnerID != filters.OwnerID {
			continue
		}
		if filters.CloseDateFrom != "" || filters.CloseDateTo != "" {
			if opp.CloseDate == nil {
				continue
			}
			closeDate := opp.CloseDate.Format("2006-01-02")
			if filters.CloseDateFrom != "" && closeDate < filters.CloseDateFrom {
				continue
			}
			if filters.CloseDateTo != "" && closeDate > filters.CloseDateTo {
				continue
			}
		}
		if filters.MinAmount != nil && opp.Amount < *filters.MinAmount {
			continue
		}
		if filters.MaxAmount != nil && opp.Amount > *filters.MaxAmount {
			continue
		}
		if filters.Status != "" {
			switch filters.Status {
			case "open":
				if opp.StageIsWon || opp.StageIsLost {
					continue
				}
			case "won":
				if !opp.StageIsWon {
					continue
				}
			case "lost":
				if !opp.StageIsLost {
					continue
				}
			default:
				continue
			}
		}
		filtered = append(filtered, opp)
	}
	return filtered
}

func sortOpportunitiesBySavedView(opportunities []store.Opportunity, sortValue string) {
	if sortValue == "" {
		return
	}
	amountValue := func(v float64) float64 {
		if math.IsNaN(v) || math.IsInf(v, 0) {
			return 0
		}
		return v
	}
	sort.SliceStable(opportunities, func(i, j int) bool {
		left, right := opportunities[i], opportunities[j]
		switch sortValue {
		case "newest":
			if !left.CreatedAt.Equal(right.CreatedAt) {
				return left.CreatedAt.After(right.CreatedAt)
			}
		case "oldest":
			if !left.CreatedAt.Equal(right.CreatedAt) {
				return left.CreatedAt.Before(right.CreatedAt)
			}
		case "name":
			return strings.ToLower(left.Name) < strings.ToLower(right.Name)
		case "amount_desc", "amount_asc":
			l, r := amountValue(left.Amount), amountValue(right.Amount)
			if l != r {
				if sortValue == "amount_desc" {
					return l > r
				}
				return l < r
			}
		case "close_date_asc", "close_date_desc":
			leftDate, rightDate := "", ""
			if left.CloseDate != nil {
				leftDate = left.CloseDate.Format("2006-01-02")
			}
			if right.CloseDate != nil {
				rightDate = right.CloseDate.Format("2006-01-02")
			}
			if leftDate == "" && rightDate != "" {
				return false
			}
			if rightDate == "" && leftDate != "" {
				return true
			}
			if leftDate != rightDate {
				if sortValue == "close_date_asc" {
					return leftDate < rightDate
				}
				return leftDate > rightDate
			}
		case "stage":
			ls, rs := strings.ToLower(left.StageName), strings.ToLower(right.StageName)
			if ls != rs {
				return ls < rs
			}
		}
		return strings.ToLower(left.Name) < strings.ToLower(right.Name)
	})
}
