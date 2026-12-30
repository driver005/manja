package web_test

import (
	"context"
	"fmt"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"net/url"
	"strings"
	"testing"
	"time"

	"github.com/driver005/manja/extensions/staledeals"
	"github.com/driver005/manja/extensions/wonkickoff"
	"github.com/driver005/manja/internal/extensionhost"
	"github.com/driver005/manja/internal/store"
	webapp "github.com/driver005/manja/internal/web"
	"github.com/driver005/manja/pkg/extension"
)

func TestHTTPExtensionsAndOutbox(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	host := extensionhost.NewHost(st)
	registry, err := extension.NewRegistry([]extension.Extension{staledeals.New(), wonkickoff.New()}, host.Deps())
	if err != nil {
		t.Fatalf("build extension registry: %v", err)
	}
	handler, err := webapp.New(st, webapp.Options{Extensions: registry})
	if err != nil {
		t.Fatalf("build web server: %v", err)
	}
	server := httptest.NewServer(handler.Handler())
	defer server.Close()

	client := newHTTPClient(t)
	identity := signup(t, server.URL, client, st, "Extension Owner",
		fmt.Sprintf("extensions-%d@manja.test", time.Now().UnixNano()), "Extension Co", "test-password")
	workspaceID := identity.Workspace.ID
	_, dashboard := getPage(t, client, server.URL+"/dashboard")
	csrf := csrfFromBody(t, dashboard)

	// Default-enabled stale-deals widget renders on the dashboard.
	if !strings.Contains(dashboard, "Stale deals") || !strings.Contains(dashboard, "extension-widget") {
		t.Fatalf("stale-deals widget was not rendered by default")
	}

	// Settings lists compiled extensions with daisyUI toggle controls.
	_, settingsBody := getPage(t, client, server.URL+"/settings")
	for _, want := range []string{`id="extensions"`, "Stale deals", "Won kickoff note", "toggle toggle-primary"} {
		if !strings.Contains(settingsBody, want) {
			t.Errorf("settings page missing %q", want)
		}
	}

	// Toggling requires CSRF; missing token is rejected before any change.
	resp, _ := postForm(t, client, server.URL+"/settings/extensions/stale-deals", url.Values{})
	if resp.StatusCode != http.StatusBadRequest {
		t.Fatalf("extension toggle without CSRF returned %d, want 400", resp.StatusCode)
	}
	resp, _ = postForm(t, client, server.URL+"/settings/extensions/does-not-exist", url.Values{"csrf_token": {csrf}})
	if resp.StatusCode != http.StatusNotFound {
		t.Fatalf("unknown extension toggle returned %d, want 404", resp.StatusCode)
	}

	// Disable stale-deals for this workspace: widget disappears.
	resp, body := postForm(t, client, server.URL+"/settings/extensions/stale-deals", url.Values{"csrf_token": {csrf}})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Extension disabled.") {
		t.Fatalf("disable extension failed: status=%d", resp.StatusCode)
	}
	_, dashboard = getPage(t, client, server.URL+"/dashboard")
	if strings.Contains(dashboard, "Stale deals") || strings.Contains(dashboard, "extension-widget") {
		t.Fatalf("disabled stale-deals widget still renders")
	}

	// Re-enable stale-deals and enable won-kickoff.
	resp, body = postForm(t, client, server.URL+"/settings/extensions/stale-deals", url.Values{"csrf_token": {csrf}})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Extension enabled.") {
		t.Fatalf("re-enable stale-deals failed: status=%d", resp.StatusCode)
	}
	_, dashboard = getPage(t, client, server.URL+"/dashboard")
	if !strings.Contains(dashboard, "Stale deals") {
		t.Fatalf("re-enabled stale-deals widget missing")
	}
	resp, body = postForm(t, client, server.URL+"/settings/extensions/won-kickoff", url.Values{"csrf_token": {csrf}})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Extension enabled.") {
		t.Fatalf("enable won-kickoff failed: status=%d", resp.StatusCode)
	}

	// Create an opportunity and move it into Closed Won: event is written in the same transaction.
	qualified := stageID(t, st, workspaceID, "Qualified")
	resp, body = postForm(t, client, server.URL+"/opportunities", url.Values{
		"csrf_token": {csrf}, "name": {"Kickoff Deal"}, "stage_id": {qualified},
		"amount": {"12000"}, "currency": {"USD"},
	})
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("create opportunity failed: status=%d", resp.StatusCode)
	}
	match := recordPath.FindStringSubmatch(resp.Request.URL.Path)
	if len(match) != 3 {
		t.Fatalf("unexpected opportunity URL %q", resp.Request.URL.Path)
	}
	opportunityID := match[2]
	won := stageID(t, st, workspaceID, "Closed Won")
	resp, body = postForm(t, client, server.URL+"/opportunities/"+opportunityID+"/stage", url.Values{
		"csrf_token": {csrf}, "stage_id": {won},
	})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Stage updated.") {
		t.Fatalf("move opportunity to won failed: status=%d", resp.StatusCode)
	}
	if strings.Contains(body, "Kickoff checklist:") {
		t.Fatalf("extension note should appear only after the outbox dispatcher runs")
	}
	var pending int
	if err := pool.QueryRow(context.Background(), `
		SELECT COUNT(*) FROM domain_events
		WHERE workspace_id = $1 AND name = 'opportunity.stage_changed' AND processed_at IS NULL`, workspaceID).Scan(&pending); err != nil {
		t.Fatalf("count pending events: %v", err)
	}
	if pending != 1 {
		t.Fatalf("pending stage_changed events = %d, want 1", pending)
	}

	// Dispatcher delivers events; RunOnce drains all currently due batches.
	dispatcher := extensionhost.NewDispatcher(st, registry, slog.New(slog.NewTextHandler(io.Discard, nil)))
	processed, err := dispatcher.RunOnce(context.Background())
	if err != nil {
		t.Fatalf("dispatch events: %v", err)
	}
	if processed < 2 {
		t.Fatalf("dispatcher processed %d events, expected at least stage_changed and note.added", processed)
	}
	_, pageBody := getPage(t, client, server.URL+"/opportunities/"+opportunityID)
	if !strings.Contains(pageBody, "Kickoff checklist:") {
		t.Fatalf("won-kickoff extension did not add its note to the opportunity")
	}
	var kickoffNotes int
	if err := pool.QueryRow(context.Background(), `
		SELECT COUNT(*) FROM notes
		WHERE workspace_id = $1 AND idempotency_key LIKE 'won-kickoff:%'`, workspaceID).Scan(&kickoffNotes); err != nil {
		t.Fatalf("count kickoff notes: %v", err)
	}
	if kickoffNotes != 1 {
		t.Fatalf("kickoff notes = %d, want 1", kickoffNotes)
	}

	// Running the dispatcher again finds nothing and does not duplicate the note.
	processed, err = dispatcher.RunOnce(context.Background())
	if err != nil || processed != 0 {
		t.Fatalf("second dispatcher pass = %d, %v; want 0, nil", processed, err)
	}
	if err := pool.QueryRow(context.Background(), `
		SELECT COUNT(*) FROM notes
		WHERE workspace_id = $1 AND idempotency_key LIKE 'won-kickoff:%'`, workspaceID).Scan(&kickoffNotes); err != nil {
		t.Fatalf("count kickoff notes: %v", err)
	}
	if kickoffNotes != 1 {
		t.Fatalf("kickoff notes after second pass = %d, want 1", kickoffNotes)
	}

	// The idempotent note writer guarantees at-most-once for the same key.
	for i := 0; i < 2; i++ {
		if err := host.AddOnce(context.Background(), workspaceID, identity.User.ID, opportunityID, "Extension retry note", "test-idempotency-key"); err != nil {
			t.Fatalf("AddOnce call %d: %v", i+1, err)
		}
	}
	var onceNotes int
	if err := pool.QueryRow(context.Background(), `
		SELECT COUNT(*) FROM notes WHERE workspace_id = $1 AND idempotency_key = 'test-idempotency-key'`, workspaceID).Scan(&onceNotes); err != nil {
		t.Fatalf("count idempotent notes: %v", err)
	}
	if onceNotes != 1 {
		t.Fatalf("idempotent note count = %d, want 1", onceNotes)
	}
}
