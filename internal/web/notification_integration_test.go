package web_test

import (
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"net/url"
	"strings"
	"testing"
	"time"

	"github.com/driver005/manja/internal/store"
)

func TestNotificationsHandlers(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	stamp := time.Now().UnixNano()

	client := newHTTPClient(t)
	id := signup(t, server.URL, client, st,
		"Notify User", fmt.Sprintf("notif-%d@manja.test", stamp), "Notify WS", "test-password")

	// create notification directly
	nid, err := st.CreateNotification(context.Background(), id.Workspace.ID, id.User.ID, "system", "Hello", "body", "/x")
	if err != nil {
		t.Fatalf("create notif: %v", err)
	}
	_ = nid

	// unread count JSON
	resp, body := getPage(t, client, server.URL+"/notifications/unread-count")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("unread count status %d", resp.StatusCode)
	}
	var uc struct {
		Count int `json:"count"`
	}
	if err := json.Unmarshal([]byte(body), &uc); err != nil || uc.Count != 1 {
		t.Fatalf("unread count = %d (%v)", uc.Count, err)
	}

	// list page
	resp, body = getPage(t, client, server.URL+"/notifications")
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Hello") {
		t.Fatalf("notifications page status %d", resp.StatusCode)
	}
	// unread filter
	resp, body = getPage(t, client, server.URL+"/notifications?unread=1")
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Hello") {
		t.Fatalf("unread filter status %d", resp.StatusCode)
	}

	// csrf from page
	csrf := csrfFromBody(t, body)

	// mark read
	resp, _ = postForm(t, client, server.URL+"/notifications/"+nid+"/read", url.Values{"csrf_token": {csrf}})
	if resp.StatusCode != http.StatusOK && resp.StatusCode != http.StatusSeeOther {
		t.Fatalf("mark read status %d", resp.StatusCode)
	}

	// unread count now 0
	resp, body = getPage(t, client, server.URL+"/notifications/unread-count")
	var uc2 struct {
		Count int `json:"count"`
	}
	json.Unmarshal([]byte(body), &uc2)
	if uc2.Count != 0 {
		t.Fatalf("expected 0 unread, got %d", uc2.Count)
	}

	// delete
	// get csrf again
	_, body = getPage(t, client, server.URL+"/notifications")
	csrf = csrfFromBody(t, body)
	resp, _ = postForm(t, client, server.URL+"/notifications/"+nid+"/delete", url.Values{"csrf_token": {csrf}})
	if resp.StatusCode != http.StatusOK && resp.StatusCode != http.StatusSeeOther {
		t.Fatalf("delete status %d", resp.StatusCode)
	}
}
