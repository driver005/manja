package web

import "net/http"

// searchResults returns an HTMX fragment for the global command palette.
func (s *Server) searchResults(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	query := clean(r.URL.Query().Get("q"))
	if runes := []rune(query); len(runes) > 100 {
		query = string(runes[:100])
	}
	results, err := s.store.Search(r.Context(), auth.Identity.Workspace.ID, query, 5)
	if err != nil {
		s.logger.Error("global search", "error", err)
		http.Error(w, "Search is unavailable right now.", http.StatusInternalServerError)
		return
	}
	data := SearchPage{
		Query:         query,
		Companies:     results.Companies,
		People:        results.People,
		Opportunities: results.Opportunities,
		CustomObjects: results.CustomObjects,
		Total:         len(results.Companies) + len(results.People) + len(results.Opportunities) + len(results.CustomObjects),
	}
	s.renderFragment(w, r, "search_results", data)
}
