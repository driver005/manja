package aiassist

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"net/url"
	"os"
	"regexp"
	"strings"
	"sync"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

// EnrichDeps provides dependencies for enrichment.
type EnrichDeps struct {
	Records      extension.RecordService
	RecordWriter extension.RecordWriter
	HTTPClient   *http.Client
	// Search, when set, is used instead of the built-in HTTP search client.
	Search     func(ctx context.Context, query string) ([]SearchResult, error)
	SearchFunc func(ctx context.Context, query string) ([]SearchResult, error)
	WebSearch  func(ctx context.Context, query string) ([]SearchResult, error)
	Searcher   Searcher
	Now        func() time.Time
}

// SearchResult is one web search hit.
type SearchResult struct {
	Title   string `json:"title"`
	URL     string `json:"url"`
	Snippet string `json:"snippet"`
}

// Searcher is an optional dependency that performs web searches.
type Searcher interface {
	Search(ctx context.Context, query string) ([]SearchResult, error)
}

// ErrEnrichmentRateLimit is returned when a workspace exceeds its daily limit.
var ErrEnrichmentRateLimit = errors.New("enrichment rate limit exceeded")

var (
	enrichMu     sync.Mutex
	enrichCounts = map[string]map[string]int{}
	enrichLimit  = 10
)

func EnrichmentLimit() int { return enrichLimit }

// ResetEnrichmentRateLimits clears in-memory counters (useful in tests).
func ResetEnrichmentRateLimits() {
	enrichMu.Lock()
	defer enrichMu.Unlock()
	enrichCounts = map[string]map[string]int{}
}

func enrichmentDay(t time.Time) string { return t.UTC().Format("2006-01-02") }

func allowEnrichment(workspaceID string, now time.Time) bool {
	enrichMu.Lock()
	defer enrichMu.Unlock()
	day := enrichmentDay(now)
	if enrichCounts[workspaceID] == nil {
		enrichCounts[workspaceID] = map[string]int{}
	}
	if enrichCounts[workspaceID][day] >= enrichLimit {
		return false
	}
	enrichCounts[workspaceID][day]++
	return true
}

func (d EnrichDeps) now() time.Time {
	if d.Now != nil {
		return d.Now()
	}
	return time.Now().UTC()
}

func (d EnrichDeps) client() *http.Client {
	if d.HTTPClient != nil {
		return d.HTTPClient
	}
	return newProviderHTTPClient()
}

func (d EnrichDeps) search(ctx context.Context, query string) ([]SearchResult, error) {
	if d.Search != nil {
		return d.Search(ctx, query)
	}
	if d.SearchFunc != nil {
		return d.SearchFunc(ctx, query)
	}
	if d.WebSearch != nil {
		return d.WebSearch(ctx, query)
	}
	if d.Searcher != nil {
		return d.Searcher.Search(ctx, query)
	}
	return defaultWebSearch(ctx, d.client(), query)
}

func (d EnrichDeps) clearbitCompany(ctx context.Context, domain string) (map[string]any, error) {
	key := strings.TrimSpace(os.Getenv("CLEARBIT_API_KEY"))
	if key == "" || domain == "" {
		return nil, nil
	}
	base := strings.TrimSpace(os.Getenv("CLEARBIT_BASE_URL"))
	if base == "" {
		base = "https://company.clearbit.com"
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, base+"/v2/companies/find?domain="+url.QueryEscape(domain), nil)
	if err != nil {
		return nil, err
	}
	req.Header.Set("Authorization", "Bearer "+key)
	resp, err := d.client().Do(req)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	if resp.StatusCode == http.StatusNotFound {
		return nil, nil
	}
	if resp.StatusCode < 200 || resp.StatusCode >= 300 {
		return nil, fmt.Errorf("clearbit: %s", resp.Status)
	}
	var out map[string]any
	if err := json.NewDecoder(resp.Body).Decode(&out); err != nil {
		return nil, err
	}
	return out, nil
}

func (d EnrichDeps) hunterDomain(ctx context.Context, domain string) (map[string]any, error) {
	key := strings.TrimSpace(os.Getenv("HUNTER_API_KEY"))
	if key == "" || domain == "" {
		return nil, nil
	}
	base := strings.TrimSpace(os.Getenv("HUNTER_BASE_URL"))
	if base == "" {
		base = "https://api.hunter.io"
	}
	u := base + "/v2/domain-search?domain=" + url.QueryEscape(domain) + "&api_key=" + url.QueryEscape(key)
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, u, nil)
	if err != nil {
		return nil, err
	}
	resp, err := d.client().Do(req)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	if resp.StatusCode < 200 || resp.StatusCode >= 300 {
		return nil, fmt.Errorf("hunter: %s", resp.Status)
	}
	var wrap struct {
		Data map[string]any `json:"data"`
	}
	if err := json.NewDecoder(resp.Body).Decode(&wrap); err != nil {
		return nil, err
	}
	return wrap.Data, nil
}

func defaultWebSearch(ctx context.Context, client *http.Client, query string) ([]SearchResult, error) {
	endpoint := "https://html.duckduckgo.com/html/?q=" + url.QueryEscape(query)
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, endpoint, nil)
	if err != nil {
		return nil, err
	}
	req.Header.Set("User-Agent", "manja-aiassist/1.0")
	resp, err := client.Do(req)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	if resp.StatusCode < 200 || resp.StatusCode >= 300 {
		return nil, fmt.Errorf("search failed: %s", resp.Status)
	}
	buf := make([]byte, 0, 64*1024)
	tmp := make([]byte, 4096)
	for {
		n, rerr := resp.Body.Read(tmp)
		if n > 0 {
			buf = append(buf, tmp[:n]...)
		}
		if rerr != nil {
			break
		}
	}
	html := string(buf)
	results := parseDuckDuckGo(html)
	return results, nil
}

func parseDuckDuckGo(html string) []SearchResult {
	var out []SearchResult
	reLink := regexp.MustCompile(`(?s)<a[^>]*class="result__a"[^>]*href="([^"]*)"[^>]*>(.*?)</a>`)
	reSnippet := regexp.MustCompile(`(?s)<a[^>]*class="result__snippet"[^>]*>(.*?)</a>`)
	links := reLink.FindAllStringSubmatch(html, -1)
	snips := reSnippet.FindAllStringSubmatch(html, -1)
	for i, m := range links {
		title := stripHTML(m[2])
		href := m[1]
		snippet := ""
		if i < len(snips) {
			snippet = stripHTML(snips[i][1])
		}
		out = append(out, SearchResult{Title: title, URL: href, Snippet: snippet})
		if len(out) >= 5 {
			break
		}
	}
	return out
}

func stripHTML(s string) string {
	re := regexp.MustCompile(`<[^>]+>`)
	s = re.ReplaceAllString(s, "")
	s = strings.TrimSpace(s)
	return s
}

func combineSnippets(results []SearchResult) string {
	var parts []string
	for _, r := range results {
		if strings.TrimSpace(r.Snippet) != "" {
			parts = append(parts, r.Snippet)
		} else if strings.TrimSpace(r.Title) != "" {
			parts = append(parts, r.Title)
		}
	}
	return strings.Join(parts, " ")
}

func findEmployees(text string) string {
	re := regexp.MustCompile(`(?i)employees[:\s]+(\d[\d,]*)|(\d[\d,]*)\s*employees`)
	m := re.FindStringSubmatch(text)
	if len(m) > 1 {
		val := m[1]
		if val == "" && len(m) > 2 {
			val = m[2]
		}
		if val != "" {
			return strings.ReplaceAll(val, ",", "")
		}
	}
	return ""
}

func findIndustry(text string) string {
	re := regexp.MustCompile(`(?i)industry[:\s]+([A-Za-z][A-Za-z&/ -]{2,30}?)\s*(?:employees|\d|$)`)
	m := re.FindStringSubmatch(text)
	if len(m) > 1 {
		return strings.TrimSpace(m[1])
	}
	return ""
}

func findJobTitle(text string) string {
	re := regexp.MustCompile(`(?i)(?:title|role)[:\s]+([A-Za-z][A-Za-z &/-]{2,60})`)
	m := re.FindStringSubmatch(text)
	if len(m) > 1 {
		return strings.TrimSpace(m[1])
	}
	// "X at Y"
	re2 := regexp.MustCompile(`(?i)([A-Za-z][A-Za-z &/-]{2,40})\s+at\s+`)
	m2 := re2.FindStringSubmatch(text)
	if len(m2) > 1 {
		return strings.TrimSpace(m2[1])
	}
	return ""
}

func findCompany(text string) string {
	re := regexp.MustCompile(`(?i)at\s+([A-Za-z][A-Za-z &.-]{2,60})`)
	m := re.FindStringSubmatch(text)
	if len(m) > 1 {
		return strings.TrimSpace(m[1])
	}
	return ""
}

// EnrichCompany auto-fills company info from its domain.
func EnrichCompany(ctx context.Context, companyID, workspaceID string, deps ...EnrichDeps) error {
	d := EnrichDeps{}
	if len(deps) > 0 {
		d = deps[0]
	}
	now := d.now()
	if !allowEnrichment(workspaceID, now) {
		return fmt.Errorf("%w", ErrEnrichmentRateLimit)
	}
	if d.Records == nil {
		return nil
	}
	rec, err := d.Records.GetRecord(ctx, workspaceID, extension.RecordCompany, companyID)
	if err != nil {
		return err
	}
	fields := map[string]any{}
	for k, v := range rec.Fields {
		fields[k] = v
	}

	domain := strings.TrimSpace(fmt.Sprint(fields["domain"]))
	name := strings.TrimSpace(rec.Title)
	if name == "" {
		name = strings.TrimSpace(fmt.Sprint(fields["name"]))
	}
	query := domain
	if query == "" {
		query = name
	}
	if query != "" {
		query = query + " company"
	}
	// Provider enrichment (Clearbit/Hunter) when keys configured.
	provider := map[string]any{}
	if domain != "" {
		if cb, err := d.clearbitCompany(ctx, domain); err == nil && cb != nil {
			provider["clearbit"] = cb
			if v, _ := fields["industry"].(string); strings.TrimSpace(v) == "" {
				if ind, _ := cb["category"].(map[string]any); ind != nil {
					if s, _ := ind["industry"].(string); s != "" {
						fields["industry"] = s
					}
				}
			}
			if v, _ := fields["description"].(string); strings.TrimSpace(v) == "" {
				if s, _ := cb["description"].(string); s != "" {
					fields["description"] = s
				}
			}
			if name == "" {
				if s, _ := cb["name"].(string); s != "" {
					name = s
					fields["name"] = s
				}
			}
		}
		if hd, err := d.hunterDomain(ctx, domain); err == nil && hd != nil {
			provider["hunter"] = hd
			if v, _ := fields["industry"].(string); strings.TrimSpace(v) == "" {
				if s, _ := hd["industry"].(string); s != "" {
					fields["industry"] = s
				}
			}
			if v, _ := fields["description"].(string); strings.TrimSpace(v) == "" {
				if s, _ := hd["description"].(string); s != "" {
					fields["description"] = s
				}
			}
		}
	}
	results, err := d.search(ctx, query)
	if err != nil && len(provider) == 0 {
		return err
	}
	if err != nil {
		results = nil
	}
	text := combineSnippets(results)
	if text == "" && len(results) > 0 {
		text = results[0].Title
	}

	if v, ok := fields["industry"].(string); !ok || strings.TrimSpace(v) == "" {
		if ind := findIndustry(text); ind != "" {
			fields["industry"] = ind
		}
	}
	if v, ok := fields["employees"]; !ok || v == nil || fmt.Sprint(v) == "" || fmt.Sprint(v) == "0" {
		if emp := findEmployees(text); emp != "" {
			fields["employees"] = emp
		}
	}
	if v, ok := fields["description"].(string); !ok || strings.TrimSpace(v) == "" {
		if text != "" {
			fields["description"] = text
		}
	}

	enriched := map[string]any{
		"query":   query,
		"results": len(results),
	}
	if len(results) > 0 {
		enriched["source"] = results[0].URL
	}
	if len(provider) > 0 {
		enriched["providers"] = provider
	}
	cf, _ := fields["custom_fields"].(map[string]any)
	if cf == nil {
		cf = map[string]any{}
	}
	cf["enrichment"] = enriched
	fields["custom_fields"] = cf
	fields["enriched"] = true

	if d.RecordWriter != nil {
		if _, err := d.RecordWriter.UpdateRecord(ctx, workspaceID, "", extension.RecordCompany, companyID, fields); err != nil {
			return err
		}
	}
	return nil
}

// EnrichPerson auto-fills person info from email domain.
func EnrichPerson(ctx context.Context, personID, workspaceID string, deps ...EnrichDeps) error {
	d := EnrichDeps{}
	if len(deps) > 0 {
		d = deps[0]
	}
	now := d.now()
	if !allowEnrichment(workspaceID, now) {
		return fmt.Errorf("%w", ErrEnrichmentRateLimit)
	}
	if d.Records == nil {
		return nil
	}
	rec, err := d.Records.GetRecord(ctx, workspaceID, extension.RecordPerson, personID)
	if err != nil {
		return err
	}
	fields := map[string]any{}
	for k, v := range rec.Fields {
		fields[k] = v
	}

	email := strings.TrimSpace(fmt.Sprint(fields["email"]))
	domain := ""
	if idx := strings.LastIndex(email, "@"); idx >= 0 {
		domain = email[idx+1:]
	}
	name := strings.TrimSpace(fmt.Sprint(fields["first_name"])) + " " + strings.TrimSpace(fmt.Sprint(fields["last_name"]))
	name = strings.TrimSpace(name)
	query := name
	if domain != "" {
		if query != "" {
			query = query + " " + domain
		} else {
			query = domain
		}
	}
	if query == "" {
		query = "person"
	}
	query = query + " professional profile"

	results, err := d.search(ctx, query)
	if err != nil {
		return err
	}
	text := combineSnippets(results)
	if text == "" && len(results) > 0 {
		text = results[0].Title
	}

	if v, ok := fields["job_title"].(string); !ok || strings.TrimSpace(v) == "" {
		if jt := findJobTitle(text); jt != "" {
			fields["job_title"] = jt
		}
	}
	company := findCompany(text)
	if company != "" {
		if _, ok := fields["company_name"]; !ok || strings.TrimSpace(fmt.Sprint(fields["company_name"])) == "" {
			fields["company_name"] = company
		}
	}
	if v, ok := fields["description"].(string); !ok || strings.TrimSpace(v) == "" {
		if text != "" {
			fields["description"] = text
		}
	}

	cf, _ := fields["custom_fields"].(map[string]any)
	if cf == nil {
		cf = map[string]any{}
	}
	cf["enrichment"] = map[string]any{
		"query":   query,
		"results": len(results),
	}
	fields["custom_fields"] = cf
	fields["enriched"] = true

	if d.RecordWriter != nil {
		if _, err := d.RecordWriter.UpdateRecord(ctx, workspaceID, "", extension.RecordPerson, personID, fields); err != nil {
			return err
		}
	}
	return nil
}

// keep json import used
var _ = json.Marshal
