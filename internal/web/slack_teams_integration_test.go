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

func TestSlackTeamsHandlers(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	stamp := time.Now().UnixNano()

	client := newHTTPClient(t)
	id := signup(t, server.URL, client, st,
		"Int User", fmt.Sprintf("int-%d@manja.test", stamp), "Int WS", "test-password")
	_ = id

	resp, body := getPage(t, client, server.URL+"/settings/integrations")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("page status %d", resp.StatusCode)
	}
	csrf := csrfFromBody(t, body)

	resp, cbody := postForm(t, client, server.URL+"/settings/integrations", url.Values{
		"csrf_token":                {csrf},
		"provider_type":             {"slack"},
		"name":                      {"Test Slack"},
		"webhook_url":               {"https://hooks.example/slack"},
		"notify_on_new_company":     {"on"},
		"notify_on_new_person":      {"on"},
		"notify_on_new_opportunity": {"on"},
		"notify_on_stage_change":    {"on"},
		"notify_on_task_due":        {"on"},
		"enabled":                   {"on"},
	})
	if resp.StatusCode != http.StatusOK && resp.StatusCode != http.StatusSeeOther {
		t.Fatalf("create status %d body=%s", resp.StatusCode, cbody)
	}

	configs, err := st.ListSlackTeamsConfigs(context.Background(), id.Workspace.ID)
	if err != nil || len(configs) == 0 {
		t.Fatalf("list configs: %v len=%d", err, len(configs))
	}
	cfg := configs[0]

	// toggle
	resp, _ = postForm(t, client, server.URL+"/settings/integrations/"+cfg.ID+"/toggle", url.Values{
		"csrf_token": {csrfFromBody2(t, client, server.URL+"/settings/integrations")},
	})
	_ = resp

	// delete
	csrf2 := csrfFromBody2(t, client, server.URL+"/settings/integrations")
	resp, _ = postForm(t, client, server.URL+"/settings/integrations/"+cfg.ID+"/delete", url.Values{
		"csrf_token": {csrf2},
	})
	if resp.StatusCode != http.StatusOK && resp.StatusCode != http.StatusSeeOther {
		t.Fatalf("delete status %d", resp.StatusCode)
	}
}

func csrfFromBody2(t *testing.T, client *http.Client, u string) string {
	resp, body := getPage(t, client, u)
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("page status %d", resp.StatusCode)
	}
	return csrfFromBody(t, body)
}

func TestSlackTeamsWebhookNoCSRF(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	client := newHTTPClient(t)
	resp, _ := postForm(t, client, server.URL+"/webhooks/slack", url.Values{"text": {"help"}})
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("slack webhook status %d", resp.StatusCode)
	}
	resp2, _ := postForm(t, client, server.URL+"/webhooks/teams", url.Values{"text": {"hi"}})
	if resp2.StatusCode != http.StatusOK {
		t.Fatalf("teams webhook status %d", resp2.StatusCode)
	}
	_ = strings.Contains
}
