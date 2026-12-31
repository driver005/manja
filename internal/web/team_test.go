package web

import (
	"testing"
)

func TestSafeNext(t *testing.T) {
	valid := []string{
		"/dashboard",
		"/invite/abc-123_xyz",
		"/settings?tab=team",
		"/team#invitations",
	}
	for _, next := range valid {
		if got := safeNext(next); got != next {
			t.Errorf("safeNext(%q) = %q, want unchanged", next, got)
		}
	}
	invalid := []string{
		"",
		"dashboard",
		"//evil.example",
		"https://evil.example/invite/abc",
		"http://localhost/dashboard",
		"/\\evil.example",
		"/ok\nLocation: https://evil.example",
		"javascript:alert(1)",
		" ///evil.example",
	}
	for _, next := range invalid {
		if got := safeNext(next); got != "" {
			t.Errorf("safeNext(%q) = %q, want empty", next, got)
		}
	}
	if got := nextOrDashboard("//evil.example"); got != "/dashboard" {
		t.Errorf("nextOrDashboard unsafe = %q", got)
	}
	if got := nextOrDashboard("/invite/token"); got != "/invite/token" {
		t.Errorf("nextOrDashboard safe = %q", got)
	}
}
