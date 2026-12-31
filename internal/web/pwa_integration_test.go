package web_test

import (
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	webapp "github.com/driver005/manja/internal/web"
)

func newPWAServer(t *testing.T) *httptest.Server {
	t.Helper()
	srv, err := webapp.New(nil, webapp.Options{SessionTTL: 0})
	if err != nil {
		t.Fatalf("build server: %v", err)
	}
	ts := httptest.NewServer(srv.Handler())
	t.Cleanup(ts.Close)
	return ts
}

func TestManifestServed(t *testing.T) {
	ts := newPWAServer(t)
	resp, err := http.Get(ts.URL + "/manifest.json")
	if err != nil {
		t.Fatal(err)
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("status = %d, want 200", resp.StatusCode)
	}
	if ct := resp.Header.Get("Content-Type"); ct != "application/manifest+json" {
		t.Fatalf("content-type = %q, want application/manifest+json", ct)
	}
	body, _ := io.ReadAll(resp.Body)
	if !strings.Contains(string(body), "Manja CRM") {
		t.Fatalf("manifest missing name")
	}
	if !strings.Contains(string(body), "\"start_url\": \"/dashboard\"") {
		t.Fatalf("manifest missing start_url")
	}
}

func TestServiceWorkerServed(t *testing.T) {
	ts := newPWAServer(t)
	resp, err := http.Get(ts.URL + "/sw.js")
	if err != nil {
		t.Fatal(err)
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("status = %d, want 200", resp.StatusCode)
	}
	if ct := resp.Header.Get("Content-Type"); ct != "application/javascript" {
		t.Fatalf("content-type = %q, want application/javascript", ct)
	}
	body, _ := io.ReadAll(resp.Body)
	if !strings.Contains(string(body), "caches") {
		t.Fatalf("sw missing cache logic")
	}
}

func TestOfflinePageServed(t *testing.T) {
	ts := newPWAServer(t)
	resp, err := http.Get(ts.URL + "/offline.html")
	if err != nil {
		t.Fatal(err)
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("status = %d, want 200", resp.StatusCode)
	}
	if ct := resp.Header.Get("Content-Type"); !strings.HasPrefix(ct, "text/html") {
		t.Fatalf("content-type = %q, want text/html", ct)
	}
	body, _ := io.ReadAll(resp.Body)
	if !strings.Contains(string(body), "You're offline") {
		t.Fatalf("offline page missing message")
	}
}
