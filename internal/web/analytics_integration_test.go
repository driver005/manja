package web_test

import (
	"net/http"
	"strings"
	"testing"
	"time"

	"github.com/driver005/manja/internal/store"
)

func TestHTTPAnalyticsRenders(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	stamp := time.Now().UnixNano()

	client := newHTTPClient(t)
	signup(t, server.URL, client, st, "Analytics Owner", "analytics-owner-"+time.Now().Format("150405")+"@manja.test", "Analytics Co", "test-password")
	_ = stamp

	resp, body := getPage(t, client, server.URL+"/analytics")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("GET /analytics status = %d", resp.StatusCode)
	}
	for _, want := range []string{"Analytics", "Total pipeline", "Win rate", "Avg deal size", "Recent activity", "Pipeline funnel", "Revenue by month", "Top companies", "Top performers", "Conversion funnel"} {
		if !strings.Contains(body, want) {
			t.Errorf("analytics page missing %q", want)
		}
	}
}
