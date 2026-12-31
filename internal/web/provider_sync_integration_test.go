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

func TestProviderSyncHandlers(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	stamp := time.Now().UnixNano()

	client := newHTTPClient(t)
	id := signup(t, server.URL, client, st,
		"Sync User", fmt.Sprintf("sync-%d@manja.test", stamp), "Sync WS", "test-password")
	_ = id

	// status JSON empty
	resp, body := getPage(t, client, server.URL+"/settings/sync/status")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("status code %d", resp.StatusCode)
	}
	if !strings.Contains(body, "[") {
		t.Fatalf("expected json array, got %s", body)
	}

	// page render
	resp, body = getPage(t, client, server.URL+"/settings/sync")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("page status %d", resp.StatusCode)
	}

	csrf := csrfFromBody(t, body)

	// create provider
	resp, cbody := postForm(t, client, server.URL+"/settings/sync", url.Values{
		"csrf_token":            {csrf},
		"provider_type":         {"imap"},
		"name":                  {"Test IMAP"},
		"host":                  {"imap.example.com"},
		"port":                  {"993"},
		"username":              {"user@example.com"},
		"password":              {"secret"},
		"use_tls":               {"on"},
		"sync_interval_minutes": {"15"},
	})
	if resp.StatusCode != http.StatusOK && resp.StatusCode != http.StatusSeeOther {
		t.Fatalf("create status %d body=%s", resp.StatusCode, cbody)
	}

	// list via store
	providers, err := st.ListSyncProviders(context.Background(), id.Workspace.ID)
	if err != nil || len(providers) != 1 {
		t.Fatalf("list providers: %v len=%d", err, len(providers))
	}
	pid := providers[0].ID

	// toggle
	_, body = getPage(t, client, server.URL+"/settings/sync")
	csrf = csrfFromBody(t, body)
	resp, _ = postForm(t, client, server.URL+"/settings/sync/"+pid+"/toggle", url.Values{"csrf_token": {csrf}})
	if resp.StatusCode != http.StatusOK && resp.StatusCode != http.StatusSeeOther {
		t.Fatalf("toggle status %d", resp.StatusCode)
	}

	// sync-now
	_, body = getPage(t, client, server.URL+"/settings/sync")
	csrf = csrfFromBody(t, body)
	resp, _ = postForm(t, client, server.URL+"/settings/sync/"+pid+"/sync-now", url.Values{"csrf_token": {csrf}})
	if resp.StatusCode != http.StatusOK && resp.StatusCode != http.StatusSeeOther {
		t.Fatalf("sync-now status %d", resp.StatusCode)
	}

	// update
	_, body = getPage(t, client, server.URL+"/settings/sync")
	csrf = csrfFromBody(t, body)
	resp, _ = postForm(t, client, server.URL+"/settings/sync/"+pid+"/update", url.Values{
		"csrf_token": {csrf},
		"host":       {"imap2.example.com"},
	})
	if resp.StatusCode != http.StatusOK && resp.StatusCode != http.StatusSeeOther {
		t.Fatalf("update status %d", resp.StatusCode)
	}

	// delete
	_, body = getPage(t, client, server.URL+"/settings/sync")
	csrf = csrfFromBody(t, body)
	resp, _ = postForm(t, client, server.URL+"/settings/sync/"+pid+"/delete", url.Values{"csrf_token": {csrf}})
	if resp.StatusCode != http.StatusOK && resp.StatusCode != http.StatusSeeOther {
		t.Fatalf("delete status %d", resp.StatusCode)
	}
}
