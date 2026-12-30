package web

import (
	"net/http/httptest"
	"net/url"
	"strings"
	"testing"
	"time"

	"github.com/driver005/manja/internal/store"
)

func TestBuildCalendarMonth(t *testing.T) {
	now := time.Date(2026, time.December, 30, 10, 0, 0, 0, time.Local)
	month := time.Date(2026, time.December, 1, 0, 0, 0, 0, time.Local)
	closeDate := time.Date(2026, time.December, 15, 0, 0, 0, 0, time.UTC)
	otherMonth := time.Date(2027, time.January, 2, 0, 0, 0, 0, time.UTC)
	opportunities := []store.Opportunity{
		{ID: "opp-dec", Name: "December deal", CloseDate: &closeDate},
		{ID: "opp-jan", Name: "January deal", CloseDate: &otherMonth},
		{ID: "opp-undated", Name: "No date deal"},
	}

	calendar := buildCalendarMonth(month, opportunities, now)
	if calendar.MonthLabel != "December 2026" {
		t.Fatalf("MonthLabel = %q", calendar.MonthLabel)
	}
	if calendar.PrevMonth != "2026-11" || calendar.NextMonth != "2027-01" || calendar.CurrentMonth != "2026-12" {
		t.Fatalf("month navigation = prev %q next %q current %q", calendar.PrevMonth, calendar.NextMonth, calendar.CurrentMonth)
	}
	if len(calendar.Weeks) != 5 {
		t.Fatalf("weeks = %d, want 5 (December 2026 starts on Tuesday)", len(calendar.Weeks))
	}
	if len(calendar.Weeks[0]) != 7 {
		t.Fatalf("first week has %d days", len(calendar.Weeks[0]))
	}
	// Monday-first grid: Dec 1, 2026 is a Tuesday, so the first cell is Nov 30.
	if calendar.Weeks[0][0].Day != 30 || calendar.Weeks[0][0].InMonth {
		t.Fatalf("first cell = day %d inMonth=%v, want Nov 30 outside month", calendar.Weeks[0][0].Day, calendar.Weeks[0][0].InMonth)
	}
	if calendar.Weeks[0][1].Day != 1 || !calendar.Weeks[0][1].InMonth {
		t.Fatalf("second cell = day %d inMonth=%v, want Dec 1", calendar.Weeks[0][1].Day, calendar.Weeks[0][1].InMonth)
	}

	var decCell, janCell, todayCell *CalendarDay
	for wi := range calendar.Weeks {
		for di := range calendar.Weeks[wi] {
			cell := &calendar.Weeks[wi][di]
			switch {
			case cell.Date.Format("2006-01-02") == "2026-12-15":
				decCell = cell
			case cell.Date.Format("2006-01-02") == "2027-01-02":
				janCell = cell
			case cell.Date.Format("2006-01-02") == "2026-12-30":
				todayCell = cell
			}
		}
	}
	if decCell == nil || len(decCell.Opportunities) != 1 || decCell.Opportunities[0].Name != "December deal" {
		t.Fatalf("December 15 cell missing its opportunity: %+v", decCell)
	}
	if janCell == nil || len(janCell.Opportunities) != 1 || janCell.InMonth {
		t.Fatalf("January 2 cell should be outside the month with its opportunity: %+v", janCell)
	}
	if todayCell == nil || !todayCell.IsToday {
		t.Fatalf("today cell was not marked: %+v", todayCell)
	}
	if len(calendar.Undated) != 1 || calendar.Undated[0].Name != "No date deal" {
		t.Fatalf("undated = %+v", calendar.Undated)
	}
}

func customFieldTestDefs() []store.CustomFieldDefinition {
	return []store.CustomFieldDefinition{
		{Key: "renewal_risk", Label: "Renewal risk", FieldType: "select", Options: []string{"Low", "Medium", "High"}},
		{Key: "seats", Label: "Seats", FieldType: "number"},
		{Key: "review_date", Label: "Review date", FieldType: "date"},
		{Key: "security_reviewed", Label: "Security reviewed", FieldType: "checkbox"},
		{Key: "notes", Label: "Notes", FieldType: "text"},
	}
}

func TestParseCustomFields(t *testing.T) {
	defs := customFieldTestDefs()
	form := url.Values{
		"cf_renewal_risk":      {"High"},
		"cf_seats":             {"1,250"},
		"cf_review_date":       {"2027-02-03"},
		"cf_security_reviewed": {"1"},
		"cf_notes":             {"Procurement wants annual billing."},
	}
	req := httptest.NewRequest("POST", "/opportunities", strings.NewReader(form.Encode()))
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	errs := map[string]string{}
	values := parseCustomFields(req, defs, errs)
	if len(errs) != 0 {
		t.Fatalf("unexpected errors: %v", errs)
	}
	if values["renewal_risk"] != "High" || values["seats"] != float64(1250) || values["review_date"] != "2027-02-03" || values["security_reviewed"] != true {
		t.Fatalf("unexpected values: %#v", values)
	}

	views := customFieldViews(defs, values)
	byKey := map[string]CustomFieldView{}
	for _, view := range views {
		byKey[view.Key] = view
	}
	if byKey["seats"].Value != "1,250" {
		t.Errorf("seats view = %q", byKey["seats"].Value)
	}
	if byKey["review_date"].Value != "Feb 3, 2027" {
		t.Errorf("review date view = %q", byKey["review_date"].Value)
	}
	if !byKey["security_reviewed"].IsBool || !byKey["security_reviewed"].IsTrue || byKey["security_reviewed"].Value != "Yes" {
		t.Errorf("checkbox view = %+v", byKey["security_reviewed"])
	}

	bad := url.Values{
		"cf_renewal_risk": {"Extreme"},
		"cf_seats":        {"many"},
		"cf_review_date":  {"03/02/2027"},
	}
	badReq := httptest.NewRequest("POST", "/opportunities", strings.NewReader(bad.Encode()))
	badReq.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	badErrs := map[string]string{}
	_ = parseCustomFields(badReq, defs, badErrs)
	for _, key := range []string{"cf_renewal_risk", "cf_seats", "cf_review_date"} {
		if badErrs[key] == "" {
			t.Errorf("expected validation error for %s, got %v", key, badErrs)
		}
	}
	inputs := customFieldInputsFromRequest(badReq, defs[:1], badErrs)
	if len(inputs) != 1 || inputs[0].Error == "" || inputs[0].Value != "Extreme" {
		t.Errorf("request inputs should preserve value and error: %+v", inputs)
	}
}

func TestValidateCustomFieldDefinition(t *testing.T) {
	options, message := validateCustomFieldDefinition("opportunity", "Renewal risk", "select", "Low, Medium, High, low")
	if message != "" {
		t.Fatalf("unexpected error: %s", message)
	}
	if len(options) != 3 || options[0] != "Low" || options[2] != "High" {
		t.Fatalf("options = %#v", options)
	}
	bad := []struct{ entity, label, fieldType, options string }{
		{"deal", "Risk", "text", ""},
		{"company", "", "text", ""},
		{"company", "Risk", "formula", ""},
		{"company", "Risk", "select", " , "},
	}
	for _, tc := range bad {
		if _, message := validateCustomFieldDefinition(tc.entity, tc.label, tc.fieldType, tc.options); message == "" {
			t.Errorf("expected validation error for %+v", tc)
		}
	}
	if _, message := validateCustomFieldDefinition("company", "Tier", "text", "ignored options"); message != "" {
		t.Errorf("non-select fields should ignore options: %s", message)
	}
}

func TestCSVHelpers(t *testing.T) {
	if got := normalizeCSVHeader("\ufeffFirst Name"); got != "first_name" {
		t.Errorf("normalizeCSVHeader = %q", got)
	}
	if got := normalizeCSVHeader("  Close-Date "); got != "close_date" {
		t.Errorf("normalizeCSVHeader = %q", got)
	}
	many := make([]string, 0, 20)
	for i := 0; i < 20; i++ {
		many = append(many, "error")
	}
	summary := importErrorSummary(many)
	if len(summary) != maxCSVErrors+1 || !strings.Contains(summary[len(summary)-1], "5 more errors") {
		t.Errorf("unexpected summary length/content: %d %q", len(summary), summary[len(summary)-1])
	}
}
