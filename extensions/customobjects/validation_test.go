package customobjects

import (
	"net/url"
	"strings"
	"testing"
)

func TestValidateObjectInput(t *testing.T) {
	valid := []struct {
		name, slug, wantName, wantSlug string
	}{
		{"Service Tickets", "", "Service Tickets", "service-tickets"},
		{"  Vendor List  ", "vendors", "Vendor List", "vendors"},
		{"Q1 Renewals 2026", "", "Q1 Renewals 2026", "q1-renewals-2026"},
	}
	for _, tc := range valid {
		name, slug, errMsg := validateObjectInput(tc.name, tc.slug)
		if errMsg != "" {
			t.Errorf("validateObjectInput(%q, %q) error = %q", tc.name, tc.slug, errMsg)
			continue
		}
		if name != tc.wantName || slug != tc.wantSlug {
			t.Errorf("validateObjectInput(%q, %q) = (%q, %q), want (%q, %q)",
				tc.name, tc.slug, name, slug, tc.wantName, tc.wantSlug)
		}
	}

	invalid := []struct{ name, slug string }{
		{"", "valid"},
		{"   ", "valid"},
		{"Valid", "Bad Slug"},
		{"Valid", "-"},
		{"!!!", ""},
		{strings.Repeat("a", maxNameLength+1), "valid"},
		{"Valid", strings.Repeat("a", maxSlugLength+1)},
		{"Valid", "UPPER"},
	}
	for _, tc := range invalid {
		if _, _, errMsg := validateObjectInput(tc.name, tc.slug); errMsg == "" {
			t.Errorf("validateObjectInput(%q, %q) accepted invalid input", tc.name, tc.slug)
		}
	}
}

func TestDeriveFieldKey(t *testing.T) {
	cases := map[string]string{
		"First Name":       "first_name",
		"  E-mail Address": "e_mail_address",
		"Status":           "status",
		"123":              "field_123",
		"!!!":              "",
		strings.Repeat("a", maxFieldKeyLength+10): strings.Repeat("a", maxFieldKeyLength),
		strings.Repeat("ab", maxFieldKeyLength):   strings.Repeat("ab", maxFieldKeyLength/2),
	}
	for input, want := range cases {
		if got := deriveFieldKey(input); got != want {
			t.Errorf("deriveFieldKey(%q) = %q, want %q", input, got, want)
		}
	}
}

func TestValidateFieldInput(t *testing.T) {
	input, errMsg := validateFieldInput("Priority", "select", "Low, High, low, Low", true)
	if errMsg != "" {
		t.Fatalf("unexpected error: %s", errMsg)
	}
	if input.FieldKey != "priority" || input.Type != "select" || !input.Required {
		t.Fatalf("unexpected field input: %+v", input)
	}
	if got, want := strings.Join(input.Options, "|"), "Low|High|low"; got != want {
		t.Fatalf("options = %q, want %q", got, want)
	}

	text, errMsg := validateFieldInput("Notes", "text", "ignored, options", false)
	if errMsg != "" {
		t.Fatalf("text field error: %s", errMsg)
	}
	if len(text.Options) != 0 {
		t.Fatalf("text field kept options: %v", text.Options)
	}

	invalid := []struct {
		name, typ, options string
	}{
		{"", "text", ""},
		{"Notes", "rating", ""},
		{"Priority", "select", ""},
		{"Priority", "select", " , , "},
		{"CSRF Token", "text", ""},
		{"!!!", "text", ""},
		{strings.Repeat("a", maxNameLength+1), "text", ""},
		{"Tags", "select", strings.Repeat("a", maxOptionLength+1)},
	}
	for _, tc := range invalid {
		if _, errMsg := validateFieldInput(tc.name, tc.typ, tc.options, false); errMsg == "" {
			t.Errorf("validateFieldInput(%q, %q, %q) accepted invalid input", tc.name, tc.typ, tc.options)
		}
	}
}

func TestValidateRecord(t *testing.T) {
	fields := []Field{
		{FieldKey: "title", Name: "Title", FieldType: "text", Required: true},
		{FieldKey: "amount", Name: "Amount", FieldType: "number", Required: true},
		{FieldKey: "due_date", Name: "Due date", FieldType: "date", Required: false},
		{FieldKey: "approved", Name: "Approved", FieldType: "checkbox", Required: true},
		{FieldKey: "status", Name: "Status", FieldType: "select", Options: []string{"Open", "Done"}, Required: true},
	}
	values := url.Values{
		"title":    {"  Printer broken  "},
		"amount":   {"12.50"},
		"due_date": {"2026-12-31"},
		"approved": {"0", "1"},
		"status":   {"In Progress-ignored"},
	}
	// Fix select value to a valid option while keeping combined checkbox values.
	values.Set("status", "Open")
	data, errs, retained := validateRecord(fields, values)
	if len(errs) != 0 {
		t.Fatalf("unexpected errors: %v", errs)
	}
	if data["title"] != "Printer broken" || data["amount"] != 12.5 || data["due_date"] != "2026-12-31" {
		t.Fatalf("unexpected data: %+v", data)
	}
	if data["approved"] != true || data["status"] != "Open" {
		t.Fatalf("unexpected bool/select data: %+v", data)
	}
	if retained["title"] != "Printer broken" || retained["approved"] != "1" {
		t.Fatalf("unexpected retained values: %+v", retained)
	}

	badValues := url.Values{
		"title":    {""},
		"amount":   {"not-a-number"},
		"due_date": {"2026-02-30"},
		"approved": {"0"},
		"status":   {"Closed"},
	}
	_, badErrs, badRetained := validateRecord(fields, badValues)
	for _, key := range []string{"title", "amount", "due_date", "approved", "status"} {
		if badErrs[key] == "" {
			t.Errorf("expected error for %s, got %v", key, badErrs)
		}
	}
	if badRetained["amount"] != "not-a-number" || badRetained["status"] != "Closed" {
		t.Fatalf("unexpected retained invalid values: %+v", badRetained)
	}

	longValues := url.Values{
		"title":    {strings.Repeat("x", maxTextLength+1)},
		"amount":   {"1"},
		"due_date": {""},
		"approved": {"1"},
		"status":   {"Done"},
	}
	_, longErrs, _ := validateRecord(fields, longValues)
	if longErrs["title"] == "" {
		t.Fatalf("expected text length error, got %v", longErrs)
	}

	optionalNumber := url.Values{
		"title":    {"ok"},
		"amount":   {"1"},
		"due_date": {""},
		"approved": {"1"},
		"status":   {"Done"},
	}
	optionalData, optionalErrs, _ := validateRecord([]Field{
		{FieldKey: "note", FieldType: "number"},
		{FieldKey: "flag", FieldType: "checkbox"},
	}, optionalNumber)
	if len(optionalErrs) != 0 {
		t.Fatalf("optional blank values produced errors: %v", optionalErrs)
	}
	if optionalData["note"] != nil || optionalData["flag"] != false {
		t.Fatalf("unexpected optional data: %+v", optionalData)
	}

	invalidCheckbox := url.Values{"approved": {"yes"}}
	_, checkboxErrs, _ := validateRecord([]Field{{FieldKey: "approved", FieldType: "checkbox"}}, invalidCheckbox)
	if checkboxErrs["approved"] == "" {
		t.Fatalf("expected checkbox value error")
	}
}

func TestFormatRecordValue(t *testing.T) {
	cases := []struct {
		field Field
		value any
		want  string
	}{
		{Field{FieldType: "checkbox"}, true, "Yes"},
		{Field{FieldType: "checkbox"}, false, "No"},
		{Field{FieldType: "checkbox"}, nil, ""},
		{Field{FieldType: "number"}, float64(12.5), "12.5"},
		{Field{FieldType: "number"}, float64(120), "120"},
		{Field{FieldType: "text"}, "hello", "hello"},
		{Field{FieldType: "text"}, nil, ""},
	}
	for _, tc := range cases {
		if got := formatRecordValue(tc.field, tc.value); got != tc.want {
			t.Errorf("formatRecordValue(%v, %v) = %q, want %q", tc.field.FieldType, tc.value, got, tc.want)
		}
	}
}
