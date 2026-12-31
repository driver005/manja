package savedviews

import (
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"sort"
	"strconv"
	"strings"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

const (
	maxFilterText = 200
	maxFilterID   = 100
)

// Filters holds structured, entity-specific saved-view filters.
type Filters struct {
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

func ParseFilters(raw []byte) (Filters, error) {
	trimmed := strings.TrimSpace(string(raw))
	if trimmed == "" || trimmed == "null" {
		return Filters{}, nil
	}
	var filters Filters
	if err := json.Unmarshal([]byte(trimmed), &filters); err != nil {
		return Filters{}, fmt.Errorf("invalid saved view filters: %w", err)
	}
	return filters, nil
}

func (f Filters) JSON() (string, error) {
	raw, err := json.Marshal(f)
	if err != nil {
		return "", err
	}
	if string(raw) == "null" {
		return "{}", nil
	}
	return string(raw), nil
}

func (f Filters) MinEmployeesValue() string {
	if f.MinEmployees == nil {
		return ""
	}
	return strconv.Itoa(*f.MinEmployees)
}

func (f Filters) MaxEmployeesValue() string {
	if f.MaxEmployees == nil {
		return ""
	}
	return strconv.Itoa(*f.MaxEmployees)
}

func (f Filters) MinAmountValue() string {
	if f.MinAmount == nil {
		return ""
	}
	return strconv.FormatFloat(*f.MinAmount, 'f', -1, 64)
}

func (f Filters) MaxAmountValue() string {
	if f.MaxAmount == nil {
		return ""
	}
	return strconv.FormatFloat(*f.MaxAmount, 'f', -1, 64)
}

func (f Filters) HasOpenOpportunitiesValue() string {
	if f.HasOpenOpportunities == nil {
		return ""
	}
	if *f.HasOpenOpportunities {
		return "yes"
	}
	return "no"
}

func validateFilters(entityType string, filters Filters) error {
	if err := validateFilterLengths(filters); err != nil {
		return err
	}
	if filters.MinEmployees != nil && *filters.MinEmployees < 0 {
		return errors.New("Minimum employees must be zero or more.")
	}
	if filters.MaxEmployees != nil && *filters.MaxEmployees < 0 {
		return errors.New("Maximum employees must be zero or more.")
	}
	if filters.MinEmployees != nil && filters.MaxEmployees != nil && *filters.MinEmployees > *filters.MaxEmployees {
		return errors.New("Minimum employees must not exceed maximum employees.")
	}
	if filters.MinAmount != nil && (math.IsNaN(*filters.MinAmount) || math.IsInf(*filters.MinAmount, 0) || *filters.MinAmount < 0) {
		return errors.New("Minimum amount must be zero or more.")
	}
	if filters.MaxAmount != nil && (math.IsNaN(*filters.MaxAmount) || math.IsInf(*filters.MaxAmount, 0) || *filters.MaxAmount < 0) {
		return errors.New("Maximum amount must be zero or more.")
	}
	if filters.MinAmount != nil && filters.MaxAmount != nil && *filters.MinAmount > *filters.MaxAmount {
		return errors.New("Minimum amount must not exceed maximum amount.")
	}
	for _, date := range []struct {
		label string
		value string
	}{
		{"Close date from", filters.CloseDateFrom},
		{"Close date to", filters.CloseDateTo},
	} {
		if date.value == "" {
			continue
		}
		if _, err := time.Parse("2006-01-02", date.value); err != nil {
			return fmt.Errorf("%s must use YYYY-MM-DD.", date.label)
		}
	}
	if filters.CloseDateFrom != "" && filters.CloseDateTo != "" && filters.CloseDateFrom > filters.CloseDateTo {
		return errors.New("Close date from must not be after close date to.")
	}
	if filters.Status != "" {
		switch filters.Status {
		case "open", "won", "lost":
		default:
			return errors.New("Choose a valid opportunity status.")
		}
	}
	return validateFiltersForEntity(entityType, filters)
}

func validateFilterLengths(filters Filters) error {
	values := []struct {
		label string
		value string
	}{
		{"Industry", filters.Industry},
		{"City", filters.City},
		{"Country", filters.Country},
		{"Company", filters.CompanyID},
		{"Job title", filters.JobTitle},
		{"Stage", filters.StageID},
		{"Stage name", filters.StageName},
		{"Owner", filters.OwnerID},
	}
	for _, item := range values {
		limit := maxFilterText
		if item.label == "Company" || item.label == "Stage" || item.label == "Owner" {
			limit = maxFilterID
		}
		if len([]rune(item.value)) > limit {
			return fmt.Errorf("%s filter must be %d characters or fewer.", item.label, limit)
		}
	}
	return nil
}

func validateFiltersForEntity(entityType string, filters Filters) error {
	switch entityType {
	case "company":
		if filters.CompanyID != "" || filters.JobTitle != "" || filters.StageID != "" ||
			filters.StageName != "" || filters.OwnerID != "" || filters.CloseDateFrom != "" ||
			filters.CloseDateTo != "" || filters.MinAmount != nil || filters.MaxAmount != nil || filters.Status != "" {
			return errors.New("Some filters are not valid for companies.")
		}
	case "person":
		if filters.Industry != "" || filters.MinEmployees != nil || filters.MaxEmployees != nil ||
			filters.HasOpenOpportunities != nil || filters.StageID != "" ||
			filters.StageName != "" || filters.OwnerID != "" || filters.CloseDateFrom != "" ||
			filters.CloseDateTo != "" || filters.MinAmount != nil || filters.MaxAmount != nil || filters.Status != "" {
			return errors.New("Some filters are not valid for people.")
		}
	case "opportunity":
		if filters.Industry != "" || filters.City != "" || filters.Country != "" ||
			filters.MinEmployees != nil || filters.MaxEmployees != nil || filters.HasOpenOpportunities != nil ||
			filters.JobTitle != "" {
			return errors.New("Some filters are not valid for opportunities.")
		}
	default:
		return errors.New("Choose a valid record type.")
	}
	return nil
}

func matchesFilters(entityType string, record extension.Record, filters Filters, openCompanyIDs map[string]bool) bool {
	fields := record.Fields
	if fields == nil {
		fields = map[string]any{}
	}
	switch entityType {
	case "company":
		if !matchesEqualFold(fieldString(fields, "industry"), filters.Industry) {
			return false
		}
		if !matchesEqualFold(fieldString(fields, "city"), filters.City) {
			return false
		}
		if !matchesEqualFold(fieldString(fields, "country"), filters.Country) {
			return false
		}
		employees, hasEmployees := fieldNumber(fields, "employees")
		if filters.MinEmployees != nil && (!hasEmployees || employees < float64(*filters.MinEmployees)) {
			return false
		}
		if filters.MaxEmployees != nil && (!hasEmployees || employees > float64(*filters.MaxEmployees)) {
			return false
		}
		if filters.HasOpenOpportunities != nil {
			hasOpen := openCompanyIDs[record.ID]
			if hasOpen != *filters.HasOpenOpportunities {
				return false
			}
		}
	case "person":
		if filters.CompanyID != "" && fieldString(fields, "company_id") != filters.CompanyID {
			return false
		}
		if !matchesEqualFold(fieldString(fields, "city"), filters.City) {
			return false
		}
		if !matchesEqualFold(fieldString(fields, "country"), filters.Country) {
			return false
		}
		if !matchesEqualFold(fieldString(fields, "job_title"), filters.JobTitle) {
			return false
		}
	case "opportunity":
		if filters.StageID != "" && fieldString(fields, "stage_id") != filters.StageID {
			return false
		}
		if !matchesEqualFold(fieldString(fields, "stage_name"), filters.StageName) {
			return false
		}
		if filters.OwnerID != "" && fieldString(fields, "owner_id") != filters.OwnerID {
			return false
		}
		if filters.CompanyID != "" && fieldString(fields, "company_id") != filters.CompanyID {
			return false
		}
		if filters.CloseDateFrom != "" || filters.CloseDateTo != "" {
			closeDate := fieldString(fields, "close_date")
			if closeDate == "" {
				return false
			}
			if filters.CloseDateFrom != "" && closeDate < filters.CloseDateFrom {
				return false
			}
			if filters.CloseDateTo != "" && closeDate > filters.CloseDateTo {
				return false
			}
		}
		amount, hasAmount := fieldNumber(fields, "amount")
		if filters.MinAmount != nil && (!hasAmount || amount < *filters.MinAmount) {
			return false
		}
		if filters.MaxAmount != nil && (!hasAmount || amount > *filters.MaxAmount) {
			return false
		}
		if filters.Status != "" && !matchesStatus(fields, filters.Status) {
			return false
		}
	}
	return true
}

func matchesStatus(fields map[string]any, status string) bool {
	won := fieldBool(fields, "stage_is_won")
	lost := fieldBool(fields, "stage_is_lost")
	switch status {
	case "open":
		return !won && !lost
	case "won":
		return won
	case "lost":
		return lost
	default:
		return true
	}
}

func matchesEqualFold(actual, expected string) bool {
	if strings.TrimSpace(expected) == "" {
		return true
	}
	return strings.EqualFold(strings.TrimSpace(actual), strings.TrimSpace(expected))
}

func fieldString(fields map[string]any, key string) string {
	value, ok := fields[key]
	if !ok || value == nil {
		return ""
	}
	switch typed := value.(type) {
	case string:
		return typed
	case fmt.Stringer:
		return typed.String()
	default:
		return fmt.Sprint(value)
	}
}

func fieldBool(fields map[string]any, key string) bool {
	value, ok := fields[key]
	if !ok || value == nil {
		return false
	}
	switch typed := value.(type) {
	case bool:
		return typed
	case string:
		parsed, err := strconv.ParseBool(strings.TrimSpace(typed))
		return err == nil && parsed
	default:
		return false
	}
}

func fieldNumber(fields map[string]any, key string) (float64, bool) {
	value, ok := fields[key]
	if !ok || value == nil {
		return 0, false
	}
	switch typed := value.(type) {
	case float64:
		return typed, true
	case float32:
		return float64(typed), true
	case int:
		return float64(typed), true
	case int32:
		return float64(typed), true
	case int64:
		return float64(typed), true
	case json.Number:
		parsed, err := typed.Float64()
		return parsed, err == nil
	case string:
		parsed, err := strconv.ParseFloat(strings.TrimSpace(typed), 64)
		return parsed, err == nil
	default:
		return 0, false
	}
}

func needsPluginSort(entityType, sortValue string) bool {
	if entityType == "opportunity" {
		return sortValue != ""
	}
	return false
}

func sortRecords(entityType, sortValue string, records []extension.Record) {
	if entityType != "opportunity" || sortValue == "" {
		return
	}
	sort.SliceStable(records, func(i, j int) bool {
		left, right := records[i], records[j]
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
			return strings.ToLower(left.Title) < strings.ToLower(right.Title)
		case "amount_desc", "amount_asc":
			leftAmount, _ := fieldNumber(left.Fields, "amount")
			rightAmount, _ := fieldNumber(right.Fields, "amount")
			if leftAmount != rightAmount {
				if sortValue == "amount_desc" {
					return leftAmount > rightAmount
				}
				return leftAmount < rightAmount
			}
		case "close_date_asc", "close_date_desc":
			leftDate := fieldString(left.Fields, "close_date")
			rightDate := fieldString(right.Fields, "close_date")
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
			leftStage := strings.ToLower(fieldString(left.Fields, "stage_name"))
			rightStage := strings.ToLower(fieldString(right.Fields, "stage_name"))
			if leftStage != rightStage {
				return leftStage < rightStage
			}
		}
		return left.Title < right.Title
	})
}

func filterLabels(entityType string, filters Filters) []string {
	labels := make([]string, 0)
	addText := func(label, value string) {
		if strings.TrimSpace(value) != "" {
			labels = append(labels, fmt.Sprintf("%s: %s", label, value))
		}
	}
	switch entityType {
	case "company":
		addText("Industry", filters.Industry)
		addText("City", filters.City)
		addText("Country", filters.Country)
		if filters.MinEmployees != nil {
			labels = append(labels, fmt.Sprintf("Min employees: %d", *filters.MinEmployees))
		}
		if filters.MaxEmployees != nil {
			labels = append(labels, fmt.Sprintf("Max employees: %d", *filters.MaxEmployees))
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
			labels = append(labels, fmt.Sprintf("Min amount: %s", strconv.FormatFloat(*filters.MinAmount, 'f', -1, 64)))
		}
		if filters.MaxAmount != nil {
			labels = append(labels, fmt.Sprintf("Max amount: %s", strconv.FormatFloat(*filters.MaxAmount, 'f', -1, 64)))
		}
		if filters.Status != "" {
			labels = append(labels, "Status: "+filters.Status)
		}
	}
	return labels
}
