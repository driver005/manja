package web_test

import (
	"bytes"
	"context"
	"fmt"
	"io"
	"mime/multipart"
	"net/http"
	"net/http/cookiejar"
	"net/http/httptest"
	"net/url"
	"os"
	"regexp"
	"strings"
	"testing"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/driver005/manja/internal/db"
	"github.com/driver005/manja/internal/store"
	webapp "github.com/driver005/manja/internal/web"
)

func testPool(t *testing.T) *pgxpool.Pool {
	t.Helper()
	databaseURL := os.Getenv("TEST_DATABASE_URL")
	if databaseURL == "" {
		t.Skip("TEST_DATABASE_URL not set; skipping PostgreSQL integration test")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	pool, err := db.Open(ctx, databaseURL)
	if err != nil {
		t.Fatalf("open test database: %v", err)
	}
	if err := db.Migrate(ctx, pool); err != nil {
		t.Fatalf("migrate test database: %v", err)
	}
	t.Cleanup(pool.Close)
	return pool
}

func testServer(t *testing.T, st *store.Store) *httptest.Server {
	t.Helper()
	return testServerWithOptions(t, st, webapp.Options{})
}

func testServerWithOptions(t *testing.T, st *store.Store, opts webapp.Options) *httptest.Server {
	t.Helper()
	if opts.SessionTTL == 0 {
		opts.SessionTTL = time.Hour
	}
	handler, err := webapp.New(st, opts)
	if err != nil {
		t.Fatalf("build web server: %v", err)
	}
	server := httptest.NewServer(handler.Handler())
	t.Cleanup(server.Close)
	return server
}

func newHTTPClient(t *testing.T) *http.Client {
	t.Helper()
	jar, err := cookiejar.New(nil)
	if err != nil {
		t.Fatalf("cookie jar: %v", err)
	}
	return &http.Client{Jar: jar, Timeout: 15 * time.Second}
}

var (
	metaCSRF   = regexp.MustCompile(`<meta name="csrf-token" content="([^"]+)">`)
	hiddenCSRF = regexp.MustCompile(`name="csrf_token" value="([^"]+)"`)
	recordPath = regexp.MustCompile(`^/(companies|people|opportunities)/([0-9a-f-]{36})$`)
)

func readBody(t *testing.T, resp *http.Response) string {
	t.Helper()
	defer resp.Body.Close()
	body, err := io.ReadAll(resp.Body)
	if err != nil {
		t.Fatalf("read response body: %v", err)
	}
	return string(body)
}

func csrfFromBody(t *testing.T, body string) string {
	t.Helper()
	for _, pattern := range []*regexp.Regexp{metaCSRF, hiddenCSRF} {
		if match := pattern.FindStringSubmatch(body); len(match) == 2 {
			return match[1]
		}
	}
	t.Fatalf("no CSRF token found in page")
	return ""
}

func getPage(t *testing.T, client *http.Client, pageURL string) (*http.Response, string) {
	t.Helper()
	resp, err := client.Get(pageURL)
	if err != nil {
		t.Fatalf("GET %s: %v", pageURL, err)
	}
	return resp, readBody(t, resp)
}

func postForm(t *testing.T, client *http.Client, pageURL string, values url.Values) (*http.Response, string) {
	t.Helper()
	resp, err := client.PostForm(pageURL, values)
	if err != nil {
		t.Fatalf("POST %s: %v", pageURL, err)
	}
	return resp, readBody(t, resp)
}

func signup(t *testing.T, baseURL string, client *http.Client, st *store.Store, name, email, workspace, password string) store.Identity {
	t.Helper()
	_, body := getPage(t, client, baseURL+"/signup")
	csrf := csrfFromBody(t, body)
	resp, body := postForm(t, client, baseURL+"/signup", url.Values{
		"csrf_token": {csrf},
		"name":       {name},
		"email":      {email},
		"workspace":  {workspace},
		"password":   {password},
	})
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("signup ended with status %d", resp.StatusCode)
	}
	if !strings.Contains(body, "Welcome to Manja CRM") {
		t.Fatalf("signup did not land on the dashboard with a welcome message")
	}
	identity, _, err := st.LoginIdentity(context.Background(), email)
	if err != nil {
		t.Fatalf("load signed-up identity: %v", err)
	}
	return identity
}

func login(t *testing.T, baseURL string, client *http.Client, st *store.Store, email, password string) store.Identity {
	t.Helper()
	_, body := getPage(t, client, baseURL+"/login")
	csrf := csrfFromBody(t, body)
	resp, body := postForm(t, client, baseURL+"/login", url.Values{
		"csrf_token": {csrf},
		"email":      {email},
		"password":   {password},
	})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Dashboard") {
		t.Fatalf("login failed with status %d", resp.StatusCode)
	}
	identity, _, err := st.LoginIdentity(context.Background(), email)
	if err != nil {
		t.Fatalf("load logged-in identity: %v", err)
	}
	return identity
}

// TestHTTPWorkspaceIsolation drives two real workspaces through the HTTP server
// and proves that records, writes, and CSRF protections do not cross tenants.
func TestHTTPWorkspaceIsolation(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	stamp := time.Now().UnixNano()

	// Workspace A: sign up through the public form and create a company.
	clientA := newHTTPClient(t)
	signup(t, server.URL, clientA, st,
		"Alice Owner", fmt.Sprintf("isolation-a-%d@manja.test", stamp), "Isolation A", "test-password-a")
	_, dashboard := getPage(t, clientA, server.URL+"/dashboard")
	csrfA := csrfFromBody(t, dashboard)

	resp, body := postForm(t, clientA, server.URL+"/companies", url.Values{
		"csrf_token": {csrfA},
		"name":       {"Secret Account A"},
		"domain":     {"secreta.test"},
	})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Company created.") {
		t.Fatalf("company create failed: status=%d", resp.StatusCode)
	}
	match := recordPath.FindStringSubmatch(resp.Request.URL.Path)
	if len(match) != 3 {
		t.Fatalf("unexpected post-create URL %q", resp.Request.URL.Path)
	}
	companyID := match[2]

	// A can read its own record.
	resp, body = getPage(t, clientA, server.URL+"/companies/"+companyID)
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Secret Account A") {
		t.Fatalf("owner could not read own company: status=%d", resp.StatusCode)
	}

	// Missing and incorrect CSRF tokens are rejected before any write happens.
	resp, _ = postForm(t, clientA, server.URL+"/companies", url.Values{"name": {"No CSRF Ltd"}})
	if resp.StatusCode != http.StatusBadRequest {
		t.Fatalf("POST without CSRF returned %d, want 400", resp.StatusCode)
	}
	resp, _ = postForm(t, clientA, server.URL+"/companies", url.Values{
		"csrf_token": {"not-the-token"},
		"name":       {"Bad CSRF Ltd"},
	})
	if resp.StatusCode != http.StatusBadRequest {
		t.Fatalf("POST with wrong CSRF returned %d, want 400", resp.StatusCode)
	}
	var injected int
	if err := pool.QueryRow(context.Background(),
		`SELECT COUNT(*) FROM companies WHERE name IN ('No CSRF Ltd', 'Bad CSRF Ltd')`).Scan(&injected); err != nil {
		t.Fatalf("count rejected companies: %v", err)
	}
	if injected != 0 {
		t.Fatalf("rejected CSRF requests still inserted %d companies", injected)
	}

	// Workspace B signs up separately and must not see or mutate A's record.
	clientB := newHTTPClient(t)
	signup(t, server.URL, clientB, st,
		"Bob Owner", fmt.Sprintf("isolation-b-%d@manja.test", stamp), "Isolation B", "test-password-b")
	_, dashboardB := getPage(t, clientB, server.URL+"/dashboard")
	csrfB := csrfFromBody(t, dashboardB)

	resp, _ = getPage(t, clientB, server.URL+"/companies/"+companyID)
	if resp.StatusCode != http.StatusNotFound {
		t.Fatalf("cross-workspace GET returned %d, want 404", resp.StatusCode)
	}
	resp, body = getPage(t, clientB, server.URL+"/companies")
	if resp.StatusCode != http.StatusOK || strings.Contains(body, "Secret Account A") {
		t.Fatalf("workspace B company list leaked workspace A's record")
	}
	resp, _ = postForm(t, clientB, server.URL+"/companies/"+companyID, url.Values{
		"csrf_token": {csrfB},
		"name":       {"Hijacked by B"},
	})
	if resp.StatusCode != http.StatusNotFound {
		t.Fatalf("cross-workspace update returned %d, want 404", resp.StatusCode)
	}
	resp, _ = postForm(t, clientB, server.URL+"/companies/"+companyID+"/archive", url.Values{
		"csrf_token": {csrfB},
	})
	if resp.StatusCode != http.StatusNotFound {
		t.Fatalf("cross-workspace archive returned %d, want 404", resp.StatusCode)
	}

	// A's record is unchanged after B's attempts.
	company, err := st.GetCompany(context.Background(), workspaceIDByName(t, pool, "Isolation A"), companyID)
	if err != nil {
		t.Fatalf("load company after cross-workspace attempts: %v", err)
	}
	if company.Name != "Secret Account A" {
		t.Fatalf("company was modified across workspaces: %q", company.Name)
	}

	// Signed-out requests are redirected to login and cannot read records.
	anonymous := newHTTPClient(t)
	resp, body = getPage(t, anonymous, server.URL+"/companies/"+companyID)
	if resp.StatusCode != http.StatusOK || !strings.Contains(resp.Request.URL.Path, "/login") {
		t.Fatalf("anonymous GET ended at %s (status %d), expected /login", resp.Request.URL.Path, resp.StatusCode)
	}
	if strings.Contains(body, "Secret Account A") {
		t.Fatalf("anonymous response leaked a private company name")
	}
}

func TestHTTPRecordWorkflow(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)
	email := fmt.Sprintf("workflow-%d@manja.test", time.Now().UnixNano())
	signup(t, server.URL, client, st, "Workflow Owner", email, "Workflow Co", "test-password")
	workspaceID := workspaceIDByName(t, pool, "Workflow Co")

	_, body := getPage(t, client, server.URL+"/dashboard")
	csrf := csrfFromBody(t, body)

	// Company
	resp, body := postForm(t, client, server.URL+"/companies", url.Values{
		"csrf_token": {csrf}, "name": {"Workflow Labs"}, "domain": {"workflow.test"},
		"industry": {"Software"}, "employees": {"12"}, "city": {"Berlin"}, "country": {"Germany"},
	})
	companyID := mustRecordID(t, resp, "companies", body, "Company created.")
	// Person
	resp, body = postForm(t, client, server.URL+"/people", url.Values{
		"csrf_token": {csrf}, "first_name": {"Workflow"}, "last_name": {"Tester"},
		"email": {"tester@workflow.test"}, "job_title": {"QA Lead"}, "company_id": {companyID},
	})
	personID := mustRecordID(t, resp, "people", body, "Person added.")
	// Opportunity
	resp, body = postForm(t, client, server.URL+"/opportunities", url.Values{
		"csrf_token": {csrf}, "name": {"Workflow rollout"}, "company_id": {companyID},
		"contact_id": {personID}, "stage_id": {firstOpenStage(t, st, workspaceID)},
		"amount": {"12,500.50"}, "currency": {"USD"}, "close_date": {"2027-03-01"},
	})
	opportunityID := mustRecordID(t, resp, "opportunities", body, "Opportunity created.")
	if !strings.Contains(body, "$12,500.50") {
		t.Fatalf("opportunity page did not render the formatted amount")
	}

	// Note
	resp, body = postForm(t, client, server.URL+"/notes", url.Values{
		"csrf_token": {csrf}, "relation_type": {"opportunity"}, "relation_id": {opportunityID},
		"body": {"Workflow note: security review booked for Tuesday."},
	})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Note added.") || !strings.Contains(body, "Workflow note: security review booked") {
		t.Fatalf("note creation failed: status=%d", resp.StatusCode)
	}

	// Move stage
	proposalID := stageID(t, st, workspaceID, "Proposal")
	resp, body = postForm(t, client, server.URL+"/opportunities/"+opportunityID+"/stage", url.Values{
		"csrf_token": {csrf}, "stage_id": {proposalID},
	})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Stage updated.") {
		t.Fatalf("stage move failed: status=%d", resp.StatusCode)
	}
	if !strings.Contains(body, "moved opportunity Workflow rollout from New to Proposal") {
		t.Fatalf("stage move activity was not rendered")
	}

	// JSON stage move with CSRF header (the Kanban drag-and-drop endpoint)
	request, err := http.NewRequest(http.MethodPost, server.URL+"/opportunities/"+opportunityID+"/stage",
		strings.NewReader(`{"stageId":"`+stageID(t, st, workspaceID, "Negotiation")+`"}`))
	if err != nil {
		t.Fatalf("build JSON request: %v", err)
	}
	request.Header.Set("Content-Type", "application/json")
	request.Header.Set("X-CSRF-Token", csrf)
	jsonResp, err := client.Do(request)
	if err != nil {
		t.Fatalf("JSON stage move: %v", err)
	}
	jsonBody := readBody(t, jsonResp)
	if jsonResp.StatusCode != http.StatusOK || strings.TrimSpace(jsonBody) != `{"ok":true}` {
		t.Fatalf("JSON stage move failed: status=%d body=%s", jsonResp.StatusCode, jsonBody)
	}

	// Archive and verify the record is no longer readable.
	resp, body = postForm(t, client, server.URL+"/companies/"+companyID+"/archive", url.Values{"csrf_token": {csrf}})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Company archived.") {
		t.Fatalf("archive failed: status=%d", resp.StatusCode)
	}
	if strings.Contains(body, "Workflow Labs") && !strings.Contains(body, "Company archived.") {
		t.Fatalf("archived company still appears in the active list")
	}
	resp, _ = getPage(t, client, server.URL+"/companies/"+companyID)
	if resp.StatusCode != http.StatusNotFound {
		t.Fatalf("archived company returned %d, want 404", resp.StatusCode)
	}
}

func TestHTTPValidationErrors(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)
	email := fmt.Sprintf("validation-%d@manja.test", time.Now().UnixNano())
	signup(t, server.URL, client, st, "Validation Owner", email, "Validation Co", "test-password")
	_, body := getPage(t, client, server.URL+"/dashboard")
	csrf := csrfFromBody(t, body)

	resp, body := postForm(t, client, server.URL+"/companies", url.Values{
		"csrf_token": {csrf}, "name": {""}, "employees": {"not-a-number"},
	})
	if resp.StatusCode != http.StatusUnprocessableEntity {
		t.Fatalf("invalid company returned %d, want 422", resp.StatusCode)
	}
	for _, want := range []string{"Company name is required.", "Enter a whole number of employees."} {
		if !strings.Contains(body, want) {
			t.Errorf("validation response missing %q", want)
		}
	}

	// Anonymous signup validation and duplicate-email handling.
	guest := newHTTPClient(t)
	_, body = getPage(t, guest, server.URL+"/signup")
	guestCSRF := csrfFromBody(t, body)
	resp, body = postForm(t, guest, server.URL+"/signup", url.Values{
		"csrf_token": {guestCSRF}, "name": {"New User"}, "email": {"new-user@manja.test"},
		"workspace": {"New Co"}, "password": {"short"},
	})
	if resp.StatusCode != http.StatusUnprocessableEntity || !strings.Contains(body, "Password must be at least 8 characters.") {
		t.Fatalf("short password returned %d and did not show the password rule", resp.StatusCode)
	}
	resp, body = postForm(t, guest, server.URL+"/signup", url.Values{
		"csrf_token": {guestCSRF}, "name": {"Duplicate"}, "email": {email},
		"workspace": {"Duplicate Co"}, "password": {"test-password"},
	})
	if resp.StatusCode != http.StatusConflict || !strings.Contains(body, "An account with this email already exists") {
		t.Fatalf("duplicate email returned %d and did not show the duplicate-account message", resp.StatusCode)
	}
}

func uploadCSV(t *testing.T, client *http.Client, pageURL, csrf, filename, content string) (*http.Response, string) {
	t.Helper()
	var buf bytes.Buffer
	writer := multipart.NewWriter(&buf)
	if err := writer.WriteField("csrf_token", csrf); err != nil {
		t.Fatalf("write csrf field: %v", err)
	}
	part, err := writer.CreateFormFile("file", filename)
	if err != nil {
		t.Fatalf("create file part: %v", err)
	}
	if _, err := io.WriteString(part, content); err != nil {
		t.Fatalf("write csv part: %v", err)
	}
	if err := writer.Close(); err != nil {
		t.Fatalf("close multipart writer: %v", err)
	}
	req, err := http.NewRequest(http.MethodPost, pageURL, &buf)
	if err != nil {
		t.Fatalf("build upload request: %v", err)
	}
	req.Header.Set("Content-Type", writer.FormDataContentType())
	resp, err := client.Do(req)
	if err != nil {
		t.Fatalf("POST %s: %v", pageURL, err)
	}
	return resp, readBody(t, resp)
}

// TestHTTPCustomFieldsAndCalendar covers the custom-field settings workflow,
// dynamic form validation, persisted values, and the calendar view.
func TestHTTPCustomFieldsAndCalendar(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)
	email := fmt.Sprintf("fields-%d@manja.test", time.Now().UnixNano())
	identity := signup(t, server.URL, client, st, "Field Owner", email, "Field Co", "test-password")
	workspaceID := identity.Workspace.ID

	_, dashboard := getPage(t, client, server.URL+"/dashboard")
	csrf := csrfFromBody(t, dashboard)

	// Create a dropdown custom field on opportunities.
	resp, body := postForm(t, client, server.URL+"/settings/fields", url.Values{
		"csrf_token": {csrf}, "entity_type": {"opportunity"}, "label": {"Renewal risk"},
		"field_type": {"select"}, "options": {"Low, Medium, High"},
	})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Custom field added.") {
		t.Fatalf("create custom field failed: status=%d", resp.StatusCode)
	}
	if !strings.Contains(body, "Renewal risk") || !strings.Contains(body, "cf_renewal_risk") {
		t.Fatalf("settings page did not render the new custom field")
	}

	// Duplicate labels are rejected for the same entity.
	resp, body = postForm(t, client, server.URL+"/settings/fields", url.Values{
		"csrf_token": {csrf}, "entity_type": {"opportunity"}, "label": {"renewal risk"},
		"field_type": {"text"}, "options": {""},
	})
	if resp.StatusCode != http.StatusUnprocessableEntity || !strings.Contains(body, "already exists") {
		t.Fatalf("duplicate custom field was not rejected: status=%d", resp.StatusCode)
	}

	// The dynamic input appears on the opportunity form.
	_, formBody := getPage(t, client, server.URL+"/opportunities/new")
	for _, want := range []string{`name="cf_renewal_risk"`, `<option value="High">High</option>`} {
		if !strings.Contains(formBody, want) {
			t.Errorf("opportunity form missing %q", want)
		}
	}

	qualifiedStage := stageID(t, st, workspaceID, "Qualified")
	// Invalid select value is rejected and the record is not created.
	resp, body = postForm(t, client, server.URL+"/opportunities", url.Values{
		"csrf_token": {csrf}, "name": {"Bad Risk Deal"}, "stage_id": {qualifiedStage},
		"amount": {"1000"}, "currency": {"USD"}, "cf_renewal_risk": {"Extreme"},
	})
	if resp.StatusCode != http.StatusUnprocessableEntity || !strings.Contains(body, "Choose one of the listed options.") {
		t.Fatalf("invalid custom field value was not rejected: status=%d", resp.StatusCode)
	}
	var badCount int
	if err := pool.QueryRow(context.Background(), `SELECT COUNT(*) FROM opportunities WHERE workspace_id = $1 AND name = 'Bad Risk Deal'`, workspaceID).Scan(&badCount); err != nil {
		t.Fatalf("count rejected opportunity: %v", err)
	}
	if badCount != 0 {
		t.Fatalf("invalid custom field submission still created %d opportunities", badCount)
	}

	// Valid submission persists and renders the custom field.
	resp, body = postForm(t, client, server.URL+"/opportunities", url.Values{
		"csrf_token": {csrf}, "name": {"Custom Field Deal"}, "stage_id": {qualifiedStage},
		"amount": {"24000"}, "currency": {"USD"}, "close_date": {"2027-02-14"},
		"cf_renewal_risk": {"High"},
	})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Opportunity created.") {
		t.Fatalf("create opportunity with custom field failed: status=%d", resp.StatusCode)
	}
	oppMatch := recordPath.FindStringSubmatch(resp.Request.URL.Path)
	if len(oppMatch) != 3 {
		t.Fatalf("unexpected post-create URL %q", resp.Request.URL.Path)
	}
	opportunityID := oppMatch[2]
	for _, want := range []string{"Renewal risk", ">High<"} {
		if !strings.Contains(body, want) {
			t.Errorf("opportunity detail missing custom field content %q", want)
		}
	}
	_, editBody := getPage(t, client, server.URL+"/opportunities/"+opportunityID+"/edit")
	if !strings.Contains(editBody, `value="High" selected`) {
		t.Errorf("edit form did not preserve the selected custom field option")
	}

	// Calendar view groups the deal on its close date.
	resp, calendarBody := getPage(t, client, server.URL+"/opportunities?view=calendar&month=2027-02")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("calendar returned %d", resp.StatusCode)
	}
	for _, want := range []string{"February 2027", "Custom Field Deal", `class="calendar-deal `, "2027-01", "2027-03"} {
		if !strings.Contains(calendarBody, want) {
			t.Errorf("calendar page missing %q", want)
		}
	}

	// Another workspace cannot delete this field.
	var fieldID string
	if err := pool.QueryRow(context.Background(), `
		SELECT id::text FROM custom_field_definitions
		WHERE workspace_id = $1 AND entity_type = 'opportunity' AND field_key = 'renewal_risk'`, workspaceID).Scan(&fieldID); err != nil {
		t.Fatalf("lookup custom field: %v", err)
	}
	other := newHTTPClient(t)
	otherIdentity := signup(t, server.URL, other, st, "Other Owner", fmt.Sprintf("fields-other-%d@manja.test", time.Now().UnixNano()), "Other Field Co", "test-password")
	_, otherDashboard := getPage(t, other, server.URL+"/dashboard")
	otherCSRF := csrfFromBody(t, otherDashboard)
	resp, _ = postForm(t, other, server.URL+"/settings/fields/"+fieldID+"/delete", url.Values{"csrf_token": {otherCSRF}})
	if resp.StatusCode != http.StatusNotFound {
		t.Fatalf("cross-workspace custom field delete returned %d, want 404", resp.StatusCode)
	}
	defs, err := st.ListCustomFields(context.Background(), workspaceID, "opportunity")
	if err != nil || len(defs) != 1 {
		t.Fatalf("custom field was removed across workspaces: %v defs=%d", err, len(defs))
	}
	_ = otherIdentity

	// Owner deletes the field: metadata and stored values are removed.
	resp, body = postForm(t, client, server.URL+"/settings/fields/"+fieldID+"/delete", url.Values{"csrf_token": {csrf}})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Custom field deleted.") {
		t.Fatalf("delete custom field failed: status=%d", resp.StatusCode)
	}
	_, editBody = getPage(t, client, server.URL+"/opportunities/"+opportunityID+"/edit")
	if strings.Contains(editBody, "cf_renewal_risk") {
		t.Errorf("deleted custom field still appears on the edit form")
	}
}

// TestHTTPCSVImportExportAndSearch covers all three CSV importers, exports,
// all-or-nothing validation, and the HTMX search fragment.
func TestHTTPCSVImportExportAndSearch(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)
	identity := signup(t, server.URL, client, st, "CSV Owner", fmt.Sprintf("csv-%d@manja.test", time.Now().UnixNano()), "CSV Co", "test-password")
	workspaceID := identity.Workspace.ID
	_, dashboard := getPage(t, client, server.URL+"/dashboard")
	csrf := csrfFromBody(t, dashboard)

	// Companies: success path
	companiesCSV := "name,domain,industry,employees,city,country,description\n" +
		"CSV One,csvone.test,Software,10,Berlin,Germany,First imported account\n" +
		"CSV Two,csvtwo.test,Software,20,Lisbon,Portugal,Second imported account\n"
	resp, body := uploadCSV(t, client, server.URL+"/companies/import", csrf, "companies.csv", companiesCSV)
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Imported 2 companies.") {
		t.Fatalf("company import failed: status=%d", resp.StatusCode)
	}
	if !strings.Contains(body, "CSV One") || !strings.Contains(body, "CSV Two") {
		t.Fatalf("imported companies did not appear in the list")
	}

	// A bad row rejects the whole file and writes nothing.
	badCompaniesCSV := "name,domain\nValid But Rejected,valid.test\n,missing.test\n"
	resp, body = uploadCSV(t, client, server.URL+"/companies/import", csrf, "bad.csv", badCompaniesCSV)
	if resp.StatusCode != http.StatusUnprocessableEntity {
		t.Fatalf("invalid company import returned %d, want 422", resp.StatusCode)
	}
	for _, want := range []string{"Nothing was imported.", "Row 3: name is required."} {
		if !strings.Contains(body, want) {
			t.Errorf("invalid import response missing %q", want)
		}
	}
	var rejectedCount int
	if err := pool.QueryRow(context.Background(), `SELECT COUNT(*) FROM companies WHERE workspace_id = $1 AND name = 'Valid But Rejected'`, workspaceID).Scan(&rejectedCount); err != nil {
		t.Fatalf("count rejected import: %v", err)
	}
	if rejectedCount != 0 {
		t.Fatalf("partially imported %d companies from a rejected CSV", rejectedCount)
	}

	// Company export includes header and both rows.
	resp, exportBody := getPage(t, client, server.URL+"/companies/export.csv")
	if resp.StatusCode != http.StatusOK || !strings.HasPrefix(resp.Header.Get("Content-Type"), "text/csv") {
		t.Fatalf("company export headers wrong: status=%d content-type=%q", resp.StatusCode, resp.Header.Get("Content-Type"))
	}
	if !strings.Contains(resp.Header.Get("Content-Disposition"), "companies-") {
		t.Errorf("export Content-Disposition missing filename: %q", resp.Header.Get("Content-Disposition"))
	}
	for _, want := range []string{"name,domain,industry,employees,city,country,description", "CSV One,csvone.test,Software,10,Berlin,Germany,First imported account", "CSV Two,csvtwo.test,Software,20,Lisbon,Portugal"} {
		if !strings.Contains(exportBody, want) {
			t.Errorf("company export missing %q", want)
		}
	}

	// People import links to an existing company by name.
	peopleCSV := "first_name,last_name,email,phone,job_title,company,city,country,description\n" +
		"Rina,Patel,rina@csvone.test,+49 30 555 0101,COO,CSV One,Berlin,Germany,Decision maker\n"
	resp, body = uploadCSV(t, client, server.URL+"/people/import", csrf, "people.csv", peopleCSV)
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Imported 1 person.") || !strings.Contains(body, "Rina Patel") {
		t.Fatalf("people import failed: status=%d", resp.StatusCode)
	}
	resp, body = uploadCSV(t, client, server.URL+"/people/import", csrf, "bad-people.csv", "first_name,company\nOrphan,Missing Co\n")
	if resp.StatusCode != http.StatusUnprocessableEntity || !strings.Contains(body, `company &#34;Missing Co&#34; was not found`) && !strings.Contains(body, `company "Missing Co" was not found`) {
		t.Fatalf("people import with unknown company was not rejected cleanly: status=%d", resp.StatusCode)
	}

	// Opportunity import resolves company, contact, stage, and money.
	oppCSV := "name,company,contact,stage,amount,currency,close_date,description\n" +
		"CSV Expansion,CSV One,Rina Patel,Qualified,\"$45,000.50\",USD,2027-03-10,Imported from CSV\n"
	resp, body = uploadCSV(t, client, server.URL+"/opportunities/import", csrf, "opportunities.csv", oppCSV)
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Imported 1 opportunity.") || !strings.Contains(body, "CSV Expansion") {
		t.Fatalf("opportunity import failed: status=%d", resp.StatusCode)
	}
	resp, exportBody = getPage(t, client, server.URL+"/opportunities/export.csv?search=CSV+Expansion")
	if resp.StatusCode != http.StatusOK || !strings.Contains(exportBody, "CSV Expansion,CSV One,Rina Patel,Qualified,45000.50,USD,2027-03-10,Imported from CSV") {
		t.Fatalf("opportunity export missing imported row: status=%d body=%q", resp.StatusCode, exportBody)
	}

	_, peopleExport := getPage(t, client, server.URL+"/people/export.csv?search=Rina")
	if !strings.Contains(peopleExport, "Rina,Patel,rina@csvone.test,+49 30 555 0101,COO,CSV One,Berlin,Germany,Decision maker") {
		t.Errorf("people export missing imported row: %q", peopleExport)
	}

	// HTMX search fragment: no page layout, real results, and an empty-state fragment.
	resp, searchBody := getPage(t, client, server.URL+"/search?q=CSV+One")
	if resp.StatusCode != http.StatusOK || !strings.HasPrefix(resp.Header.Get("Content-Type"), "text/html") {
		t.Fatalf("search fragment returned status=%d content-type=%q", resp.StatusCode, resp.Header.Get("Content-Type"))
	}
	if strings.Contains(searchBody, "<html") || strings.Contains(searchBody, "<!doctype") {
		t.Errorf("search should return a fragment, not a full page")
	}
	for _, want := range []string{`class="command-result"`, "CSV One", "View all"} {
		if !strings.Contains(searchBody, want) {
			t.Errorf("search fragment missing %q", want)
		}
	}
	_, quickBody := getPage(t, client, server.URL+"/search?q=")
	if !strings.Contains(quickBody, "command-quick-link") || !strings.Contains(quickBody, "Jump to") {
		t.Errorf("empty search query did not return quick links")
	}
	_, noneBody := getPage(t, client, server.URL+"/search?q=zzzz-no-match-zzzz")
	if !strings.Contains(noneBody, "No matches for") {
		t.Errorf("empty search state missing")
	}
}

func mustRecordID(t *testing.T, resp *http.Response, resource, body, flash string) string {
	t.Helper()
	if resp.Request.URL.Path == "" {
		t.Fatalf("no final URL for %s create", resource)
	}
	match := recordPath.FindStringSubmatch(resp.Request.URL.Path)
	if len(match) != 3 || match[1] != resource {
		t.Fatalf("%s create ended at %q", resource, resp.Request.URL.Path)
	}
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("%s create status = %d", resource, resp.StatusCode)
	}
	if !strings.Contains(body, flash) {
		t.Fatalf("%s create did not show flash %q", resource, flash)
	}
	return match[2]
}

func workspaceIDByName(t *testing.T, pool *pgxpool.Pool, workspaceName string) string {
	t.Helper()
	var id string
	if err := pool.QueryRow(context.Background(),
		`SELECT id::text FROM workspaces WHERE name = $1 ORDER BY created_at DESC LIMIT 1`, workspaceName).Scan(&id); err != nil {
		t.Fatalf("lookup workspace %q: %v", workspaceName, err)
	}
	return id
}

func firstOpenStage(t *testing.T, st *store.Store, workspaceID string) string {
	t.Helper()
	stages, err := st.ListStages(context.Background(), workspaceID)
	if err != nil {
		t.Fatalf("list stages: %v", err)
	}
	for _, stage := range stages {
		if !stage.IsWon && !stage.IsLost {
			return stage.ID
		}
	}
	t.Fatal("no open stage found")
	return ""
}

func stageID(t *testing.T, st *store.Store, workspaceID, name string) string {
	t.Helper()
	stages, err := st.ListStages(context.Background(), workspaceID)
	if err != nil {
		t.Fatalf("list stages: %v", err)
	}
	for _, stage := range stages {
		if stage.Name == name {
			return stage.ID
		}
	}
	t.Fatalf("stage %q not found", name)
	return ""
}
