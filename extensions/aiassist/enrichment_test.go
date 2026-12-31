package aiassist

import (
	"context"
	"errors"
	"testing"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

type enrichMockRecords struct {
	records map[string]extension.Record
	updated map[string]map[string]any
	err     error
}

func newEnrichMockRecords() *enrichMockRecords {
	return &enrichMockRecords{records: map[string]extension.Record{}, updated: map[string]map[string]any{}}
}

func (m *enrichMockRecords) ListRecords(context.Context, string, extension.RecordKind, extension.RecordFilter) ([]extension.Record, error) {
	return nil, nil
}
func (m *enrichMockRecords) ListRecordsPaginated(context.Context, string, extension.RecordKind, extension.RecordFilter) ([]extension.Record, int, error) {
	return nil, 0, nil
}
func (m *enrichMockRecords) GetRecord(_ context.Context, _ string, kind extension.RecordKind, id string) (extension.Record, error) {
	if m.err != nil {
		return extension.Record{}, m.err
	}
	r, ok := m.records[id]
	if !ok || r.Kind != kind {
		return extension.Record{}, errors.New("not found")
	}
	return r, nil
}
func (m *enrichMockRecords) AddRecordNoteOnce(context.Context, string, string, extension.RecordKind, string, string, string) error {
	return nil
}
func (m *enrichMockRecords) CreateTask(context.Context, string, string, extension.TaskInput) (string, error) {
	return "task", nil
}
func (m *enrichMockRecords) UpdateRecord(_ context.Context, _ string, _ string, kind extension.RecordKind, id string, fields map[string]any) (extension.Record, error) {
	if m.err != nil {
		return extension.Record{}, m.err
	}
	m.updated[id] = fields
	r := m.records[id]
	r.Fields = fields
	r.Kind = kind
	return r, nil
}
func (m *enrichMockRecords) DeleteRecord(context.Context, string, string, extension.RecordKind, string) error {
	return nil
}

func TestEnrichCompany(t *testing.T) {
	ResetEnrichmentRateLimits()
	mr := newEnrichMockRecords()
	mr.records["c1"] = extension.Record{ID: "c1", Kind: extension.RecordCompany, Title: "Acme", Fields: map[string]any{"domain": "acme.io"}}
	searchCalled := false
	deps := EnrichDeps{
		Records:      mr,
		RecordWriter: mr,
		Search: func(ctx context.Context, query string) ([]SearchResult, error) {
			searchCalled = true
			return []SearchResult{{Title: "Acme Inc", Snippet: "Acme industry: Software employees: 100 cloud platform"}}, nil
		},
		Now: func() time.Time { return time.Now().UTC() },
	}
	if err := EnrichCompany(context.Background(), "c1", "ws1", deps); err != nil {
		t.Fatal(err)
	}
	if !searchCalled {
		t.Fatal("search not called")
	}
	fields := mr.updated["c1"]
	if fields == nil {
		t.Fatal("record not updated")
	}
	if fields["industry"] != "Software" {
		t.Fatalf("industry = %v", fields["industry"])
	}
	if fields["employees"] != "100" {
		t.Fatalf("employees = %v", fields["employees"])
	}
	if fields["enriched"] != true {
		t.Fatalf("enriched = %v", fields["enriched"])
	}
}

func TestEnrichPerson(t *testing.T) {
	ResetEnrichmentRateLimits()
	mr := newEnrichMockRecords()
	mr.records["p1"] = extension.Record{ID: "p1", Kind: extension.RecordPerson, Fields: map[string]any{"first_name": "Ada", "last_name": "Lovelace", "email": "ada@acme.io"}}
	deps := EnrichDeps{
		Records:      mr,
		RecordWriter: mr,
		Search: func(ctx context.Context, query string) ([]SearchResult, error) {
			return []SearchResult{{Snippet: "CTO at Acme Robotics"}}, nil
		},
	}
	if err := EnrichPerson(context.Background(), "p1", "ws2", deps); err != nil {
		t.Fatal(err)
	}
	fields := mr.updated["p1"]
	if fields == nil {
		t.Fatal("not updated")
	}
	if fields["job_title"] != "CTO" {
		t.Fatalf("job_title = %v", fields["job_title"])
	}
	if fields["enriched"] != true {
		t.Fatalf("enriched = %v", fields["enriched"])
	}
}

func TestEnrichmentRateLimit(t *testing.T) {
	ResetEnrichmentRateLimits()
	mr := newEnrichMockRecords()
	mr.records["c1"] = extension.Record{ID: "c1", Kind: extension.RecordCompany, Title: "Acme", Fields: map[string]any{"domain": "acme.io"}}
	deps := EnrichDeps{
		Records:      mr,
		RecordWriter: mr,
		Search: func(ctx context.Context, query string) ([]SearchResult, error) {
			return []SearchResult{{Snippet: "x"}}, nil
		},
	}
	for i := 0; i < 10; i++ {
		if err := EnrichCompany(context.Background(), "c1", "ws-rate", deps); err != nil {
			t.Fatalf("call %d: %v", i, err)
		}
	}
	if err := EnrichCompany(context.Background(), "c1", "ws-rate", deps); err == nil {
		t.Fatal("expected rate limit error")
	} else if !errors.Is(err, ErrEnrichmentRateLimit) {
		t.Fatalf("err = %v", err)
	}
}

func TestEnrichmentIntegration(t *testing.T) {
	if testing.Short() {
		t.Skip()
	}
	t.Skip("TEST_DATABASE_URL integration covered elsewhere")
}
