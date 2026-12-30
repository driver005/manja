package web

import (
	"net/http/httptest"
	"net/url"
	"strings"
	"testing"
	"time"

	"github.com/driver005/manja/internal/store"
)

func TestTemplatesParse(t *testing.T) {
	if _, err := New(nil, Options{}); err != nil {
		t.Fatalf("New should parse every template: %v", err)
	}
}

func TestValidEmail(t *testing.T) {
	valid := []string{"demo@manja.app", "maya.chen@acme-robotics.io", "a+b@example.co.uk"}
	for _, email := range valid {
		if !validEmail(email) {
			t.Errorf("validEmail(%q) = false, want true", email)
		}
	}
	invalid := []string{"", "demo", "demo@", "@manja.app", "demo@localhost", "Maya <maya@acme.io>", "two words@acme.io"}
	for _, email := range invalid {
		if validEmail(email) {
			t.Errorf("validEmail(%q) = true, want false", email)
		}
	}
}

func TestFormatMoney(t *testing.T) {
	cases := []struct {
		value    float64
		currency string
		want     string
	}{
		{185000, "USD", "$185,000"},
		{1234.5, "USD", "$1,234.50"},
		{0, "EUR", "€0"},
		{24000, "EUR", "€24,000"},
		{999, "GBP", "£999"},
		{-50, "USD", "-$50"},
		{1200, "SEK", "SEK 1,200"},
	}
	for _, tc := range cases {
		if got := formatMoney(tc.value, tc.currency); got != tc.want {
			t.Errorf("formatMoney(%v, %q) = %q, want %q", tc.value, tc.currency, got, tc.want)
		}
	}
}

func TestFirstName(t *testing.T) {
	cases := map[string]string{
		"Jordan Lee":       "Jordan",
		"  Nadia  Hassan ": "Nadia",
		"maya":             "maya",
		"":                 "",
	}
	for input, want := range cases {
		if got := firstName(input); got != want {
			t.Errorf("firstName(%q) = %q, want %q", input, got, want)
		}
	}
}

func TestInitials(t *testing.T) {
	cases := map[string]string{
		"Jordan Lee":      "JL",
		"maya":            "M",
		"  Ada  Lovelace": "AL",
		"":                "?",
	}
	for input, want := range cases {
		if got := initials(input); got != want {
			t.Errorf("initials(%q) = %q, want %q", input, got, want)
		}
	}
}

func TestParseCompanyForm(t *testing.T) {
	req := httptest.NewRequest("POST", "/companies", strings.NewReader(url.Values{
		"name":      {"  Acme Robotics "},
		"domain":    {"https://Acme.io/"},
		"industry":  {"Robotics"},
		"employees": {"240"},
		"city":      {"San Francisco"},
		"country":   {"United States"},
	}.Encode()))
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded")

	in, _, errs := parseCompanyForm(req)
	if len(errs) != 0 {
		t.Fatalf("unexpected errors: %v", errs)
	}
	if in.Name != "Acme Robotics" || in.Domain != "acme.io" || in.Employees != 240 {
		t.Fatalf("unexpected parsed input: %+v", in)
	}

	bad := httptest.NewRequest("POST", "/companies", strings.NewReader("name=&employees=abc"))
	bad.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	_, _, errs = parseCompanyForm(bad)
	if errs["name"] == "" || errs["employees"] == "" {
		t.Fatalf("expected name and employee errors, got %v", errs)
	}
}

func TestParsePersonForm(t *testing.T) {
	req := httptest.NewRequest("POST", "/people", strings.NewReader(url.Values{
		"first_name": {" Maya "},
		"last_name":  {"Chen"},
		"email":      {"MAYA@Acme.io"},
	}.Encode()))
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	in, _, errs := parsePersonForm(req)
	if len(errs) != 0 {
		t.Fatalf("unexpected errors: %v", errs)
	}
	if in.FirstName != "Maya" || in.Email != "maya@acme.io" {
		t.Fatalf("unexpected parsed input: %+v", in)
	}

	bad := httptest.NewRequest("POST", "/people", strings.NewReader("first_name=&email=not-an-email"))
	bad.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	_, _, errs = parsePersonForm(bad)
	if errs["first_name"] == "" || errs["email"] == "" {
		t.Fatalf("expected first_name and email errors, got %v", errs)
	}
}

func TestParseOpportunityForm(t *testing.T) {
	stages := []store.Stage{{ID: "stage-1", Name: "Qualified"}, {ID: "stage-won", Name: "Closed Won", IsWon: true}}
	req := httptest.NewRequest("POST", "/opportunities", strings.NewReader(url.Values{
		"name":       {"Acme fleet expansion"},
		"stage_id":   {"stage-1"},
		"amount":     {"185,000.50"},
		"currency":   {"usd"},
		"close_date": {"2027-02-14"},
	}.Encode()))
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	in, _, errs := parseOpportunityForm(req, stages)
	if len(errs) != 0 {
		t.Fatalf("unexpected errors: %v", errs)
	}
	if in.Amount != 185000.50 || in.Currency != "USD" || in.StageID != "stage-1" {
		t.Fatalf("unexpected parsed input: %+v", in)
	}
	if in.CloseDate == nil || in.CloseDate.Format("2006-01-02") != "2027-02-14" {
		t.Fatalf("unexpected close date: %v", in.CloseDate)
	}

	bad := httptest.NewRequest("POST", "/opportunities", strings.NewReader(url.Values{
		"name":       {""},
		"stage_id":   {"not-a-stage"},
		"amount":     {"-5"},
		"currency":   {"dollars"},
		"close_date": {"tomorrow"},
	}.Encode()))
	bad.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	_, _, errs = parseOpportunityForm(bad, stages)
	for _, field := range []string{"name", "stage_id", "amount", "currency", "close_date"} {
		if errs[field] == "" {
			t.Errorf("expected an error for %s, got %v", field, errs)
		}
	}
}

func TestParseTaskForm(t *testing.T) {
	req := httptest.NewRequest("POST", "/tasks", strings.NewReader(url.Values{
		"title":      {"Send proposal"},
		"due_date":   {"2027-01-05"},
		"related_to": {"opportunity:abc-123"},
	}.Encode()))
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	in, _, errs := parseTaskForm(req)
	if len(errs) != 0 {
		t.Fatalf("unexpected errors: %v", errs)
	}
	if in.RelatedType != "opportunity" || in.RelatedID != "abc-123" || in.DueDate == nil {
		t.Fatalf("unexpected parsed input: %+v", in)
	}

	bad := httptest.NewRequest("POST", "/tasks", strings.NewReader("title=&related_to=unknown:1&due_date=nope"))
	bad.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	_, _, errs = parseTaskForm(bad)
	for _, field := range []string{"title", "related_to", "due_date"} {
		if errs[field] == "" {
			t.Errorf("expected an error for %s, got %v", field, errs)
		}
	}
}

func TestDueLabelAndClass(t *testing.T) {
	now := time.Now()
	today := time.Date(now.Year(), now.Month(), now.Day(), 0, 0, 0, 0, time.UTC)
	tomorrow := today.AddDate(0, 0, 1)
	yesterday := today.AddDate(0, 0, -1)

	if got := dueLabel(&today, false); got != "Today" {
		t.Errorf("today label = %q", got)
	}
	if got := dueLabel(&tomorrow, false); got != "Tomorrow" {
		t.Errorf("tomorrow label = %q", got)
	}
	if got := dueLabel(&yesterday, false); got != "Yesterday" {
		t.Errorf("yesterday label = %q", got)
	}
	if got := dueClass(&yesterday, false); got != "due-overdue" {
		t.Errorf("yesterday class = %q", got)
	}
	if got := dueClass(&yesterday, true); got != "due-neutral" {
		t.Errorf("completed task class = %q", got)
	}
	if got := dueLabel(nil, false); got != "No due date" {
		t.Errorf("nil due label = %q", got)
	}
}

func TestAnonymousCSRF(t *testing.T) {
	server, err := New(nil, Options{})
	if err != nil {
		t.Fatalf("New: %v", err)
	}
	rec := httptest.NewRecorder()
	get := httptest.NewRequest("GET", "/login", nil)
	token := server.csrfToken(rec, get)
	if token == "" {
		t.Fatal("expected a CSRF token")
	}
	cookies := rec.Result().Cookies()
	if len(cookies) != 1 || cookies[0].Name != anonCSRFCookie || !cookies[0].HttpOnly {
		t.Fatalf("expected one HttpOnly CSRF cookie, got %+v", cookies)
	}

	post := httptest.NewRequest("POST", "/login", strings.NewReader(url.Values{"csrf_token": {token}}.Encode()))
	post.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	post.AddCookie(cookies[0])
	if !server.validCSRF(httptest.NewRecorder(), post) {
		t.Fatal("matching CSRF token was rejected")
	}

	bad := httptest.NewRequest("POST", "/login", strings.NewReader(url.Values{"csrf_token": {"wrong"}}.Encode()))
	bad.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	bad.AddCookie(cookies[0])
	if server.validCSRF(httptest.NewRecorder(), bad) {
		t.Fatal("wrong CSRF token was accepted")
	}
}
