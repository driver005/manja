package web_test

import (
	"context"
	"fmt"
	"net/http"
	"net/url"
	"regexp"
	"strings"
	"testing"
	"time"

	"github.com/driver005/manja/internal/store"
)

var hiddenCSRF2 = regexp.MustCompile(`name="csrf_token" value="([^"]+)"`)

func extractCSRF2(body string) string {
	m := hiddenCSRF2.FindStringSubmatch(body)
	if len(m) < 2 {
		return ""
	}
	return m[1]
}

func TestReportingHandlers(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	stamp := time.Now().UnixNano()

	client := newHTTPClient(t)
	id := signup(t, server.URL, client, st,
		"Reporting User", fmt.Sprintf("reporting-%d@manja.test", stamp), "Reporting WS", "test-password")

	resp, body := getPage(t, client, server.URL+"/reports")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("reporting page status %d", resp.StatusCode)
	}
	if !strings.Contains(body, "Reporting") {
		t.Fatalf("reporting page missing title")
	}

	csrf := extractCSRF2(body)
	form := url.Values{
		"csrf_token":  {csrf},
		"name":        {"My Report"},
		"report_type": {"pipeline_summary"},
		"schedule":    {"0 9 * * 1"},
		"enabled":     {"on"},
	}
	resp, _ = postForm(t, client, server.URL+"/reports", form)
	if resp.StatusCode != http.StatusSeeOther && resp.StatusCode != http.StatusOK {
		t.Fatalf("create report status %d", resp.StatusCode)
	}

	defs, err := st.ListReportDefinitions(context.Background(), id.Workspace.ID)
	if err != nil || len(defs) == 0 {
		t.Fatalf("no report definitions: %v", err)
	}
	def := defs[0]

	_, body2 := getPage(t, client, server.URL+"/reports")
	csrf2 := extractCSRF2(body2)
	form2 := url.Values{"csrf_token": {csrf2}}
	resp, _ = postForm(t, client, server.URL+"/reports/"+def.ID+"/run", form2)
	if resp.StatusCode != http.StatusSeeOther && resp.StatusCode != http.StatusOK {
		t.Fatalf("run report status %d", resp.StatusCode)
	}

	runs, err := st.ListReportRuns(context.Background(), id.Workspace.ID, def.ID)
	if err != nil || len(runs) == 0 {
		t.Fatalf("no runs: %v", err)
	}
	run := runs[0]

	resp, _ = getPage(t, client, server.URL+"/reports/runs/"+run.ID)
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("run view status %d", resp.StatusCode)
	}

	resp, _ = getPage(t, client, server.URL+"/reports/runs/"+run.ID+"/export.csv")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("csv export status %d", resp.StatusCode)
	}

	resp, _ = getPage(t, client, server.URL+"/reports/runs/"+run.ID+"/export.pdf")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("pdf export status %d", resp.StatusCode)
	}

	_, body3 := getPage(t, client, server.URL+"/reports")
	csrf3 := extractCSRF2(body3)
	form3 := url.Values{"csrf_token": {csrf3}}
	resp, _ = postForm(t, client, server.URL+"/reports/"+def.ID+"/toggle", form3)
	if resp.StatusCode != http.StatusSeeOther && resp.StatusCode != http.StatusOK {
		t.Fatalf("toggle status %d", resp.StatusCode)
	}

	_, body4 := getPage(t, client, server.URL+"/reports")
	csrf4 := extractCSRF2(body4)
	form4 := url.Values{"csrf_token": {csrf4}}
	resp, _ = postForm(t, client, server.URL+"/reports/"+def.ID+"/delete", form4)
	if resp.StatusCode != http.StatusSeeOther && resp.StatusCode != http.StatusOK {
		t.Fatalf("delete status %d", resp.StatusCode)
	}
}
