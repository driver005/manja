package store

import (
	"context"
	"strings"
)

// CustomObjectHit is a lightweight search match from extension custom objects.
type CustomObjectHit struct {
	ObjectID   string
	ObjectName string
	ObjectSlug string
	RecordID   string
	Label      string
}

// SearchResults contains the top matches for the global command palette.
type SearchResults struct {
	Companies     []Company
	People        []Person
	Opportunities []Opportunity
	CustomObjects []CustomObjectHit
}

// Search runs case-insensitive searches across the three core record types and
// limits each group. An empty query returns no results.
func (s *Store) Search(ctx context.Context, workspaceID, query string, limit int) (SearchResults, error) {
	query = cleanSearch(query)
	if query == "" {
		return SearchResults{Companies: []Company{}, People: []Person{}, Opportunities: []Opportunity{}}, nil
	}
	if limit <= 0 {
		limit = 5
	}
	var results SearchResults
	var err error

	companies, err := s.ListCompanies(ctx, workspaceID, CompanyFilter{Search: query, Sort: "newest"})
	if err != nil {
		return SearchResults{}, err
	}
	if len(companies) > limit {
		companies = companies[:limit]
	}
	results.Companies = companies

	people, err := s.ListPeople(ctx, workspaceID, PersonFilter{Search: query, Sort: "newest"})
	if err != nil {
		return SearchResults{}, err
	}
	if len(people) > limit {
		people = people[:limit]
	}
	results.People = people

	opportunities, err := s.ListOpportunities(ctx, workspaceID, OpportunityFilter{Search: query})
	if err != nil {
		return SearchResults{}, err
	}
	if len(opportunities) > limit {
		opportunities = opportunities[:limit]
	}
	results.Opportunities = opportunities

	// Best-effort custom object search (extension schema may be absent).
	custom, err := s.searchCustomObjects(ctx, workspaceID, query, limit)
	if err == nil {
		results.CustomObjects = custom
	}
	return results, nil
}

func (s *Store) searchCustomObjects(ctx context.Context, workspaceID, query string, limit int) ([]CustomObjectHit, error) {
	like := "%" + strings.ToLower(query) + "%"
	rows, err := s.pool.Query(ctx, `
		SELECT o.id::text, o.name, o.slug, r.id::text,
		       COALESCE(NULLIF(r.data::text, 'null'), '') AS data_text
		FROM ext_custom_objects.records r
		JOIN ext_custom_objects.objects o ON o.id = r.object_id AND o.workspace_id = r.workspace_id
		WHERE r.workspace_id = $1::uuid
		  AND (
		    lower(o.name) LIKE $2
		    OR lower(o.slug) LIKE $2
		    OR lower(COALESCE(r.data::text, '')) LIKE $2
		  )
		ORDER BY r.updated_at DESC
		LIMIT $3`, workspaceID, like, limit)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	out := make([]CustomObjectHit, 0)
	for rows.Next() {
		var h CustomObjectHit
		var dataText string
		if err := rows.Scan(&h.ObjectID, &h.ObjectName, &h.ObjectSlug, &h.RecordID, &dataText); err != nil {
			return nil, err
		}
		h.Label = labelFromJSONData(dataText, h.RecordID)
		out = append(out, h)
	}
	return out, rows.Err()
}

func labelFromJSONData(raw string, fallback string) string {
	raw = strings.TrimSpace(raw)
	if raw == "" || raw == "{}" {
		return fallback
	}
	// cheap extraction: first string value
	// avoid full json decode complexity; keep safe fallback
	// look for "key":"value"
	needle := `":"`
	for i := 0; i < len(raw)-len(needle); i++ {
		if raw[i:i+len(needle)] == needle {
			rest := raw[i+len(needle):]
			end := strings.IndexByte(rest, '"')
			if end > 0 {
				v := strings.TrimSpace(rest[:end])
				if v != "" {
					return v
				}
			}
		}
	}
	if len(raw) > 60 {
		return raw[:60] + "…"
	}
	return raw
}

func cleanSearch(value string) string {
	runes := []rune(strings.TrimSpace(value))
	if len(runes) > 100 {
		runes = runes[:100]
	}
	return string(runes)
}
