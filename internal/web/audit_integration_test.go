package web_test

import (
	"context"
	"fmt"
	"net/http"
	"net/url"
	"strings"
	"testing"
	"time"

	"github.com/driver005/manja/internal/store"
)

func TestAuditHandlers(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	stamp := time.Now().UnixNano()

	client := newHTTPClient(t)
	id := signup(t, server.URL, client, st,
		"Audit User", fmt.Sprintf("audit-%d@manja.test", stamp), "Audit WS", "test-password")

	// create an audit event directly
	_, err := st.CreateAuditEvent(context.Background(), id.Workspace.ID, id.User.ID, "Audit User",
		"company.created", "company", "00000000-0000-0000-0000-000000000001", "Acme",
		nil, map[string]any{"name": "Acme"}, "127.0.0.1", "test-agent")
	if err != nil {
		t.Fatalf("create audit event: %v", err)
	}

	// page renders
	resp, body := getPage(t, client, server.URL+"/audit")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("audit page status %d", resp.StatusCode)
	}
	if !strings.Contains(body, "Audit log") {
		t.Fatalf("audit page missing title")
	}
	if !strings.Contains(body, "company.created") {
		t.Fatalf("audit page missing event action")
	}
	if !strings.Contains(body, "Acme") {
		t.Fatalf("audit page missing entity name")
	}

	// filter by action
	resp, body = getPage(t, client, server.URL+"/audit?action=company.created")
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "company.created") {
		t.Fatalf("filter action failed: status %d", resp.StatusCode)
	}

	// filter by search
	resp, body = getPage(t, client, server.URL+"/audit?search=Acme")
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Acme") {
		t.Fatalf("filter search failed: status %d", resp.StatusCode)
	}

	// CSV export
	resp, body = getPage(t, client, server.URL+"/audit/export.csv")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("csv export status %d", resp.StatusCode)
	}
	if !strings.Contains(body, "company.created") {
		t.Fatalf("csv export missing event")
	}
	if !strings.Contains(resp.Header.Get("Content-Disposition"), "attachment") {
		t.Fatalf("csv export missing attachment header")
	}

	// filtered CSV export
	u := server.URL + "/audit/export.csv?" + url.Values{"action": {"company.created"}}.Encode()
	resp, body = getPage(t, client, u)
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "company.created") {
		t.Fatalf("filtered csv export failed: status %d", resp.StatusCode)
	}
}
