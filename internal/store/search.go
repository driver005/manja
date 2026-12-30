package store

import (
	"context"
	"strings"
)

// SearchResults contains the top matches for the global command palette.
type SearchResults struct {
	Companies     []Company
	People        []Person
	Opportunities []Opportunity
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
	return results, nil
}

func cleanSearch(value string) string {
	runes := []rune(strings.TrimSpace(value))
	if len(runes) > 100 {
		runes = runes[:100]
	}
	return string(runes)
}
