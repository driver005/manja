package web_test

import (
	"context"
	"errors"
	"fmt"
	"html/template"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/driver005/manja/extensions/customobjects"
	"github.com/driver005/manja/internal/extensionhost"
	"github.com/driver005/manja/internal/store"
	webapp "github.com/driver005/manja/internal/web"
	"github.com/driver005/manja/pkg/extension"
)

type platformDemoExtension struct{}

func (platformDemoExtension) Descriptor() extension.Descriptor {
	return extension.Descriptor{
		ID: "platform-demo", Name: "Platform demo", Description: "Exercises extension platform v2.",
		Version: "1.0.0", DefaultEnabled: true,
	}
}

func (platformDemoExtension) Register(reg *extension.Registrar, deps extension.Deps) error {
	if err := reg.AddMigration("001_items", `CREATE TABLE items (id bigserial PRIMARY KEY, workspace_id uuid NOT NULL, value text NOT NULL)`); err != nil {
		return err
	}
	if err := reg.AddNavItem(extension.NavItem{ID: "home", Label: "Platform demo", Href: "/ext/platform-demo/page", Icon: "sparkle"}); err != nil {
		return err
	}
	if err := reg.AddRoute(extension.Route{Method: http.MethodGet, Path: "/page", Handler: func(w http.ResponseWriter, r *http.Request) {
		if err := extension.RenderPage(w, r, extension.Page{Title: "Platform demo", Subtitle: "Rendered inside the Manja shell", Body: template.HTML(`<section class="card bg-base-100 shadow-sm"><div class="card-body" id="platform-body">Plugin page body</div></section>`)}); err != nil {
			http.Error(w, err.Error(), http.StatusInternalServerError)
		}
	}}); err != nil {
		return err
	}
	if err := reg.AddPublicRoute(extension.PublicRoute{Method: http.MethodGet, Path: "/hook", Handler: func(w http.ResponseWriter, r *http.Request) {
		_, _ = io.WriteString(w, "public-hook")
	}}); err != nil {
		return err
	}
	if err := reg.AddJob("echo", func(ctx context.Context, job extension.Job) error {
		return deps.Settings.SetSetting(ctx, job.WorkspaceID, "platform-demo", "job-ran", "yes")
	}); err != nil {
		return err
	}
	if err := reg.AddJob("fail", func(ctx context.Context, job extension.Job) error {
		return errors.New("intentional job failure")
	}); err != nil {
		return err
	}
	if err := reg.AddJob("mark", func(ctx context.Context, job extension.Job) error {
		return deps.Settings.SetSetting(ctx, job.WorkspaceID, "platform-demo", "should-not-run", "yes")
	}); err != nil {
		return err
	}
	if err := reg.HandleEvent("note.added", func(ctx context.Context, event extension.Event) error {
		return nil
	}); err != nil {
		return err
	}
	return nil
}

func TestExtensionPlatformV2(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	host := extensionhost.NewHost(st)
	host.SetSecretKey("platform-test-key")
	registry, err := extension.NewRegistry([]extension.Extension{platformDemoExtension{}, customobjects.New()}, host.Deps())
	if err != nil {
		t.Fatalf("build registry: %v", err)
	}
	if err := extensionhost.Migrate(context.Background(), pool, registry); err != nil {
		t.Fatalf("migrate extensions: %v", err)
	}
	// Migrations are idempotent.
	if err := extensionhost.Migrate(context.Background(), pool, registry); err != nil {
		t.Fatalf("repeat extension migration: %v", err)
	}

	handler, err := webapp.New(st, webapp.Options{Extensions: registry})
	if err != nil {
		t.Fatalf("build web server: %v", err)
	}
	server := httptest.NewServer(handler.Handler())
	defer server.Close()

	client := newHTTPClient(t)
	identity := signup(t, server.URL, client, st, "Platform Owner",
		fmt.Sprintf("platform-%d@manja.test", time.Now().UnixNano()), "Platform Co", "test-password")

	// Extension page renders inside the authenticated host shell.
	resp, body := getPage(t, client, server.URL+"/ext/platform-demo/page")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("extension page status = %d", resp.StatusCode)
	}
	for _, want := range []string{"Platform demo", "Rendered inside the Manja shell", `id="platform-body"`, "Platform Co"} {
		if !strings.Contains(body, want) {
			t.Fatalf("extension page missing %q", want)
		}
	}
	// Public route is reachable without a session or CSRF token.
	anonymous := newHTTPClient(t)
	resp, body = getPage(t, anonymous, server.URL+"/ext/platform-demo/hook")
	if resp.StatusCode != http.StatusOK || body != "public-hook" {
		t.Fatalf("public route = %d %q", resp.StatusCode, body)
	}
	// Host did not redirect the anonymous callback to login.
	if resp.Request.URL.Path != "/ext/platform-demo/hook" {
		t.Fatalf("public route redirected to %s", resp.Request.URL.Path)
	}

	// Isolated schema is usable through storage and is workspace-scoped by caller.
	ctx := context.Background()
	if _, err := host.Exec(ctx, `INSERT INTO ext_platform_demo.items (workspace_id, value) VALUES ($1, $2)`, identity.Workspace.ID, "item one"); err != nil {
		t.Fatalf("insert extension row: %v", err)
	}
	var count int
	if err := host.QueryRow(ctx, `SELECT count(*) FROM ext_platform_demo.items WHERE workspace_id = $1`, identity.Workspace.ID).Scan(&count); err != nil || count != 1 {
		t.Fatalf("extension row count = %d, err=%v", count, err)
	}

	// JSON settings are workspace-scoped and overwrite cleanly.
	if err := host.SetSetting(ctx, identity.Workspace.ID, "platform-demo", "config", map[string]any{"enabled": true}); err != nil {
		t.Fatalf("set setting: %v", err)
	}
	raw, found, err := host.GetSetting(ctx, identity.Workspace.ID, "platform-demo", "config")
	if err != nil || !found || !strings.Contains(string(raw), `"enabled"`) || !strings.Contains(string(raw), "true") {
		t.Fatalf("get setting = %s found=%v err=%v", raw, found, err)
	}

	// Secrets round-trip encrypted; plaintext never appears in the database.
	secret := []byte("super-secret-token")
	if err := host.PutSecret(ctx, identity.Workspace.ID, "platform-demo", "api-key", secret); err != nil {
		t.Fatalf("put secret: %v", err)
	}
	plain, found, err := host.GetSecret(ctx, identity.Workspace.ID, "platform-demo", "api-key")
	if err != nil || !found || string(plain) != string(secret) {
		t.Fatalf("get secret = %q found=%v err=%v", plain, found, err)
	}
	var stored string
	if err := pool.QueryRow(ctx, `SELECT encode(ciphertext, 'escape') FROM extension_secrets WHERE workspace_id = $1 AND extension_id = 'platform-demo' AND key = 'api-key'`, identity.Workspace.ID).Scan(&stored); err != nil {
		t.Fatalf("read stored secret: %v", err)
	}
	if strings.Contains(stored, "super-secret-token") {
		t.Fatalf("secret stored in plaintext")
	}
	noKeyHost := extensionhost.NewHost(st)
	if _, _, err := noKeyHost.GetSecret(ctx, identity.Workspace.ID, "platform-demo", "api-key"); !errors.Is(err, extensionhost.ErrSecretStoreUnavailable) {
		t.Fatalf("secret without key err = %v", err)
	}

	// Durable job is enqueued, deduplicated by idempotency key, claimed, and
	// its handler writes a setting.
	jobRequest := extension.JobRequest{
		WorkspaceID: identity.Workspace.ID, ExtensionID: "platform-demo", Name: "echo",
		Payload: map[string]any{"n": 1}, IdempotencyKey: "echo-once",
	}
	if err := host.Enqueue(ctx, jobRequest); err != nil {
		t.Fatalf("enqueue job: %v", err)
	}
	if err := host.Enqueue(ctx, jobRequest); err != nil {
		t.Fatalf("enqueue duplicate job: %v", err)
	}
	dispatcher := extensionhost.NewJobDispatcher(st, registry, slog.New(slog.NewTextHandler(io.Discard, nil)))
	if processed, err := dispatcher.RunOnce(ctx); err != nil || processed != 1 {
		t.Fatalf("job run processed=%d err=%v", processed, err)
	}
	raw, found, err = host.GetSetting(ctx, identity.Workspace.ID, "platform-demo", "job-ran")
	if err != nil || !found || string(raw) != `"yes"` {
		t.Fatalf("job result = %s found=%v err=%v", raw, found, err)
	}

	// Record services are workspace-scoped and idempotent.
	companyID, err := st.CreateCompany(ctx, identity.Workspace.ID, identity.User.ID, store.CompanyInput{
		Name: "Isolation Labs", Domain: "isolation.test",
	})
	if err != nil {
		t.Fatalf("create company: %v", err)
	}
	record, err := host.GetRecord(ctx, identity.Workspace.ID, extension.RecordCompany, companyID)
	if err != nil || record.Title != "Isolation Labs" || record.Fields["domain"] != "isolation.test" {
		t.Fatalf("get record = %+v err=%v", record, err)
	}
	records, err := host.ListRecords(ctx, identity.Workspace.ID, extension.RecordCompany, extension.RecordFilter{Search: "Isolation"})
	if err != nil || len(records) != 1 || records[0].ID != companyID {
		t.Fatalf("list records = %+v err=%v", records, err)
	}
	if err := host.AddRecordNoteOnce(ctx, identity.Workspace.ID, identity.User.ID, extension.RecordCompany, companyID, "first note", "platform-note-1"); err != nil {
		t.Fatalf("add record note: %v", err)
	}
	if err := host.AddRecordNoteOnce(ctx, identity.Workspace.ID, identity.User.ID, extension.RecordCompany, companyID, "duplicate note", "platform-note-1"); err != nil {
		t.Fatalf("repeat record note: %v", err)
	}
	if err := host.AddRecordNoteOnce(ctx, identity.Workspace.ID, identity.User.ID, extension.RecordCompany, companyID, "no key", ""); err != nil {
		t.Fatalf("add keyless note: %v", err)
	}
	if err := host.AddRecordNoteOnce(ctx, identity.Workspace.ID, identity.User.ID, extension.RecordCompany, companyID, "another keyless note", ""); err != nil {
		t.Fatalf("add second keyless note: %v", err)
	}
	notes, err := st.ListNotes(ctx, identity.Workspace.ID, "company", companyID)
	if err != nil || len(notes) != 3 {
		t.Fatalf("record notes = %d err=%v", len(notes), err)
	}
	if _, err := host.CreateTask(ctx, identity.Workspace.ID, identity.User.ID, extension.TaskInput{Title: "Unlinked follow-up"}); err != nil {
		t.Fatalf("create unlinked task: %v", err)
	}
	if _, err := host.CreateTask(ctx, identity.Workspace.ID, identity.User.ID, extension.TaskInput{
		Title: "Linked follow-up", RelatedType: "company", RelatedID: companyID,
	}); err != nil {
		t.Fatalf("create linked task: %v", err)
	}

	// RecordWriter updates core records partially, validates fields and relations,
	// and archives records using workspace-scoped core semantics.
	updatedRecord, err := host.UpdateRecord(ctx, identity.Workspace.ID, identity.User.ID, extension.RecordCompany, companyID, map[string]any{
		"name": "Isolation Labs HQ", "industry": "Research", "employees": float64(42),
		"custom_fields": map[string]any{"tier": "gold"},
	})
	if err != nil {
		t.Fatalf("update company record: %v", err)
	}
	if updatedRecord.Title != "Isolation Labs HQ" || updatedRecord.Fields["domain"] != "isolation.test" ||
		updatedRecord.Fields["employees"] != 42 || updatedRecord.Fields["industry"] != "Research" {
		t.Fatalf("updated company record = %+v", updatedRecord)
	}
	if custom, ok := updatedRecord.Fields["custom_fields"].(map[string]any); !ok || custom["tier"] != "gold" {
		t.Fatalf("updated company custom fields = %#v", updatedRecord.Fields["custom_fields"])
	}
	if _, err := host.UpdateRecord(ctx, identity.Workspace.ID, identity.User.ID, extension.RecordCompany, companyID, map[string]any{"bogus": true}); !errors.Is(err, extension.ErrInvalidInput) {
		t.Fatalf("invalid company field err = %v, want invalid input", err)
	}
	if _, err := host.UpdateRecord(ctx, identity.Workspace.ID, identity.User.ID, extension.RecordCompany, "not-a-uuid", map[string]any{"name": "Missing"}); !errors.Is(err, extension.ErrNotFound) {
		t.Fatalf("invalid company id err = %v, want not found", err)
	}
	personID, err := st.CreatePerson(ctx, identity.Workspace.ID, identity.User.ID, store.PersonInput{
		FirstName: "Ada", LastName: "Lovelace", Email: "ada@isolation.test", CompanyID: companyID,
	})
	if err != nil {
		t.Fatalf("create person: %v", err)
	}
	updatedPerson, err := host.UpdateRecord(ctx, identity.Workspace.ID, identity.User.ID, extension.RecordPerson, personID, map[string]any{
		"job_title": "CTO",
	})
	if err != nil {
		t.Fatalf("update person record: %v", err)
	}
	if updatedPerson.Fields["job_title"] != "CTO" || updatedPerson.Fields["first_name"] != "Ada" ||
		updatedPerson.Fields["company_id"] != companyID {
		t.Fatalf("updated person record = %+v", updatedPerson)
	}
	stages, err := st.ListStages(ctx, identity.Workspace.ID)
	if err != nil || len(stages) == 0 {
		t.Fatalf("list stages = %d err=%v", len(stages), err)
	}
	opportunityID, err := st.CreateOpportunity(ctx, identity.Workspace.ID, identity.User.ID, store.OpportunityInput{
		Name: "Expansion", CompanyID: companyID, ContactID: personID, StageID: stages[0].ID, Amount: 500, Currency: "USD",
	})
	if err != nil {
		t.Fatalf("create opportunity: %v", err)
	}
	updatedOpportunity, err := host.UpdateRecord(ctx, identity.Workspace.ID, identity.User.ID, extension.RecordOpportunity, opportunityID, map[string]any{
		"amount": 1250.5, "close_date": "2026-12-31", "owner_id": identity.User.ID,
	})
	if err != nil {
		t.Fatalf("update opportunity record: %v", err)
	}
	if updatedOpportunity.Fields["amount"] != 1250.5 || updatedOpportunity.Fields["close_date"] != "2026-12-31" ||
		updatedOpportunity.Fields["owner_id"] != identity.User.ID || updatedOpportunity.Fields["name"] != "Expansion" {
		t.Fatalf("updated opportunity record = %+v", updatedOpportunity)
	}
	if _, err := host.UpdateRecord(ctx, identity.Workspace.ID, identity.User.ID, extension.RecordOpportunity, opportunityID, map[string]any{"stage_id": "00000000-0000-0000-0000-000000000000"}); !errors.Is(err, extension.ErrInvalidInput) {
		t.Fatalf("invalid stage err = %v, want invalid input", err)
	}

	// A second workspace cannot reach the first workspace's records, settings,
	// secrets, or public enablement overrides.
	otherClient := newHTTPClient(t)
	other := signup(t, server.URL, otherClient, st, "Other Owner",
		fmt.Sprintf("platform-other-%d@manja.test", time.Now().UnixNano()), "Other Co", "test-password")
	if _, err := host.GetRecord(ctx, other.Workspace.ID, extension.RecordCompany, companyID); err == nil {
		t.Fatal("cross-workspace record read succeeded")
	}
	if err := host.AddRecordNoteOnce(ctx, other.Workspace.ID, other.User.ID, extension.RecordCompany, companyID, "intrusion", "cross-note"); err == nil {
		t.Fatal("cross-workspace note write succeeded")
	}
	if _, found, err := host.GetSetting(ctx, other.Workspace.ID, "platform-demo", "config"); err != nil || found {
		t.Fatalf("other workspace setting found=%v err=%v", found, err)
	}
	if _, found, err := host.GetSecret(ctx, other.Workspace.ID, "platform-demo", "api-key"); err != nil || found {
		t.Fatalf("other workspace secret found=%v err=%v", found, err)
	}

	if _, err := host.UpdateRecord(ctx, other.Workspace.ID, other.User.ID, extension.RecordCompany, companyID, map[string]any{"name": "Intrusion"}); !errors.Is(err, extension.ErrNotFound) {
		t.Fatalf("cross-workspace update err = %v, want not found", err)
	}
	if err := host.DeleteRecord(ctx, other.Workspace.ID, other.User.ID, extension.RecordCompany, companyID); !errors.Is(err, extension.ErrNotFound) {
		t.Fatalf("cross-workspace delete err = %v, want not found", err)
	}
	if err := host.DeleteRecord(ctx, identity.Workspace.ID, identity.User.ID, extension.RecordPerson, personID); err != nil {
		t.Fatalf("delete person record: %v", err)
	}
	if _, err := host.GetRecord(ctx, identity.Workspace.ID, extension.RecordPerson, personID); err == nil {
		t.Fatal("archived person still readable")
	}
	if err := host.DeleteRecord(ctx, identity.Workspace.ID, identity.User.ID, extension.RecordOpportunity, opportunityID); err != nil {
		t.Fatalf("delete opportunity record: %v", err)
	}
	if _, err := host.GetRecord(ctx, identity.Workspace.ID, extension.RecordOpportunity, opportunityID); err == nil {
		t.Fatal("archived opportunity still readable")
	}
	tempCompanyID, err := st.CreateCompany(ctx, identity.Workspace.ID, identity.User.ID, store.CompanyInput{Name: "Temp Co"})
	if err != nil {
		t.Fatalf("create temp company: %v", err)
	}
	if err := host.DeleteRecord(ctx, identity.Workspace.ID, identity.User.ID, extension.RecordCompany, tempCompanyID); err != nil {
		t.Fatalf("delete company record: %v", err)
	}
	if _, err := host.GetRecord(ctx, identity.Workspace.ID, extension.RecordCompany, tempCompanyID); err == nil {
		t.Fatal("archived company still readable")
	}
	if err := host.DeleteRecord(ctx, identity.Workspace.ID, identity.User.ID, extension.RecordCompany, tempCompanyID); !errors.Is(err, extension.ErrNotFound) {
		t.Fatalf("repeat delete err = %v, want not found", err)
	}

	// Custom objects service reads metadata and validates records against field
	// definitions, scoping objects and records by workspace.
	var objectID string
	if err := pool.QueryRow(ctx, `
		INSERT INTO ext_custom_objects.objects (workspace_id, name, slug)
		VALUES ($1, 'Service tickets', 'service-tickets') RETURNING id::text`, identity.Workspace.ID).Scan(&objectID); err != nil {
		t.Fatalf("insert custom object: %v", err)
	}
	if _, err := pool.Exec(ctx, `
		INSERT INTO ext_custom_objects.fields (workspace_id, object_id, name, field_key, field_type, options, required, position)
		VALUES
		  ($1, $2, 'Status', 'status', 'select', '["Open","Done"]'::jsonb, true, 0),
		  ($1, $2, 'Summary', 'summary', 'text', '[]'::jsonb, true, 1),
		  ($1, $2, 'Cost', 'cost', 'number', '[]'::jsonb, false, 2),
		  ($1, $2, 'Urgent', 'urgent', 'checkbox', '[]'::jsonb, false, 3),
		  ($1, $2, 'Due', 'due', 'date', '[]'::jsonb, false, 4)`,
		identity.Workspace.ID, objectID); err != nil {
		t.Fatalf("insert custom fields: %v", err)
	}
	customObjects, err := host.ListCustomObjects(ctx, identity.Workspace.ID)
	if err != nil || len(customObjects) != 1 || customObjects[0].Slug != "service-tickets" || len(customObjects[0].Fields) != 5 {
		t.Fatalf("ListCustomObjects = %+v err=%v", customObjects, err)
	}
	if otherObjects, err := host.ListCustomObjects(ctx, other.Workspace.ID); err != nil || len(otherObjects) != 0 {
		t.Fatalf("other workspace ListCustomObjects = %+v err=%v", otherObjects, err)
	}
	customRecord, err := host.CreateCustomObjectRecord(ctx, identity.Workspace.ID, "service-tickets", map[string]any{
		"status": "Open", "summary": "Printer jam", "cost": "12.5", "urgent": true, "due": "2026-01-15",
	})
	if err != nil {
		t.Fatalf("CreateCustomObjectRecord: %v", err)
	}
	if customRecord.Data["status"] != "Open" || customRecord.Data["summary"] != "Printer jam" ||
		customRecord.Data["cost"] != 12.5 || customRecord.Data["urgent"] != true || customRecord.Data["due"] != "2026-01-15" {
		t.Fatalf("custom record = %+v", customRecord)
	}
	for _, invalid := range []map[string]any{
		{"summary": "Missing status"},
		{"status": "Invalid", "summary": "Bad select"},
		{"status": "Open", "summary": "Bad extra", "extra": "x"},
		{"status": "Open", "summary": "Bad date", "due": "01/15/2026"},
		{"status": "Open", "summary": "Bad cost", "cost": "lots"},
	} {
		if _, err := host.CreateCustomObjectRecord(ctx, identity.Workspace.ID, objectID, invalid); !errors.Is(err, extension.ErrInvalidInput) {
			t.Fatalf("invalid custom record %+v err = %v, want invalid input", invalid, err)
		}
	}
	customRecord, err = host.UpdateCustomObjectRecord(ctx, identity.Workspace.ID, "service-tickets", customRecord.ID, map[string]any{
		"status": "Done",
	})
	if err != nil {
		t.Fatalf("UpdateCustomObjectRecord: %v", err)
	}
	if customRecord.Data["status"] != "Done" || customRecord.Data["summary"] != "Printer jam" {
		t.Fatalf("updated custom record = %+v", customRecord)
	}
	customRecords, err := host.ListCustomObjectRecords(ctx, identity.Workspace.ID, "service-tickets", 1)
	if err != nil || len(customRecords) != 1 || customRecords[0].ID != customRecord.ID {
		t.Fatalf("ListCustomObjectRecords = %+v err=%v", customRecords, err)
	}
	if _, err := host.GetCustomObjectRecord(ctx, other.Workspace.ID, "service-tickets", customRecord.ID); !errors.Is(err, extension.ErrNotFound) {
		t.Fatalf("cross-workspace custom record err = %v, want not found", err)
	}
	if _, err := host.CreateCustomObjectRecord(ctx, other.Workspace.ID, "service-tickets", map[string]any{}); !errors.Is(err, extension.ErrNotFound) {
		t.Fatalf("cross-workspace custom object create err = %v, want not found", err)
	}
	if err := host.DeleteCustomObjectRecord(ctx, identity.Workspace.ID, "service-tickets", customRecord.ID); err != nil {
		t.Fatalf("DeleteCustomObjectRecord: %v", err)
	}
	if err := host.DeleteCustomObjectRecord(ctx, identity.Workspace.ID, "service-tickets", customRecord.ID); !errors.Is(err, extension.ErrNotFound) {
		t.Fatalf("repeat DeleteCustomObjectRecord err = %v, want not found", err)
	}

	// Enablement can be checked without a session (used by public API routes).
	enabled, err := host.ExtensionEnabled(ctx, identity.Workspace.ID, "platform-demo", true)
	if err != nil || !enabled {
		t.Fatalf("default enablement = %v err=%v", enabled, err)
	}
	if err := st.SetExtensionEnabled(ctx, identity.Workspace.ID, "platform-demo", false); err != nil {
		t.Fatalf("disable extension: %v", err)
	}
	enabled, err = host.ExtensionEnabled(ctx, identity.Workspace.ID, "platform-demo", true)
	if err != nil || enabled {
		t.Fatalf("overridden enablement = %v err=%v", enabled, err)
	}
	if err := st.SetExtensionEnabled(ctx, identity.Workspace.ID, "platform-demo", true); err != nil {
		t.Fatalf("re-enable extension: %v", err)
	}

	// Failed jobs record the error and stop after the configured attempt limit.
	if err := host.Enqueue(ctx, extension.JobRequest{
		WorkspaceID: identity.Workspace.ID, ExtensionID: "platform-demo", Name: "fail", IdempotencyKey: "fail-once",
	}); err != nil {
		t.Fatalf("enqueue failing job: %v", err)
	}
	failing := extensionhost.NewJobDispatcher(st, registry, slog.New(slog.NewTextHandler(io.Discard, nil)))
	failing.MaxAttempts = 1
	if processed, err := failing.RunOnce(ctx); err != nil || processed != 1 {
		t.Fatalf("failing job run processed=%d err=%v", processed, err)
	}
	var failed bool
	var lastError string
	if err := pool.QueryRow(ctx, `
		SELECT failed_at IS NOT NULL, last_error FROM extension_jobs
		WHERE workspace_id = $1 AND extension_id = 'platform-demo' AND name = 'fail'`,
		identity.Workspace.ID).Scan(&failed, &lastError); err != nil {
		t.Fatalf("read failed job: %v", err)
	}
	if !failed || !strings.Contains(lastError, "intentional job failure") {
		t.Fatalf("failed job state failed=%v error=%q", failed, lastError)
	}
	if processed, err := failing.RunOnce(ctx); err != nil || processed != 0 {
		t.Fatalf("failed job retried processed=%d err=%v", processed, err)
	}

	// Jobs for a disabled extension are consumed without invoking handlers.
	if err := st.SetExtensionEnabled(ctx, identity.Workspace.ID, "platform-demo", false); err != nil {
		t.Fatalf("disable extension for job: %v", err)
	}
	if err := host.Enqueue(ctx, extension.JobRequest{
		WorkspaceID: identity.Workspace.ID, ExtensionID: "platform-demo", Name: "mark", IdempotencyKey: "mark-disabled",
	}); err != nil {
		t.Fatalf("enqueue disabled job: %v", err)
	}
	if processed, err := failing.RunOnce(ctx); err != nil || processed != 1 {
		t.Fatalf("disabled job run processed=%d err=%v", processed, err)
	}
	if _, found, err := host.GetSetting(ctx, identity.Workspace.ID, "platform-demo", "should-not-run"); err != nil || found {
		t.Fatalf("disabled job ran setting found=%v err=%v", found, err)
	}
}
