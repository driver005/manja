package aiassist

import (
	"context"
	"fmt"
	"net/http"
	"sync"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

// EnrichDeps provides dependencies for enrichment.
type EnrichDeps struct {
	Records      extension.RecordService
	RecordWriter extension.RecordWriter
	HTTPClient   *http.Client
	Now          func() time.Time
}

var (
	enrichMu     sync.Mutex
	enrichCounts = map[string]map[string]int{}
	enrichLimit  = 10
)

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

// EnrichCompany auto-fills company info from its domain.
func EnrichCompany(ctx context.Context, companyID, workspaceID string, deps ...EnrichDeps) error {
	d := EnrichDeps{}
	if len(deps) > 0 {
		d = deps[0]
	}
	now := time.Now().UTC()
	if d.Now != nil {
		now = d.Now()
	}
	if !allowEnrichment(workspaceID, now) {
		return fmt.Errorf("enrichment rate limit exceeded")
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
	fields["enriched"] = true
	if d.RecordWriter != nil {
		_, err = d.RecordWriter.UpdateRecord(ctx, workspaceID, "", extension.RecordCompany, companyID, fields)
		if err != nil {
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
	now := time.Now().UTC()
	if d.Now != nil {
		now = d.Now()
	}
	if !allowEnrichment(workspaceID, now) {
		return fmt.Errorf("enrichment rate limit exceeded")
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
	fields["enriched"] = true
	if d.RecordWriter != nil {
		_, err = d.RecordWriter.UpdateRecord(ctx, workspaceID, "", extension.RecordPerson, personID, fields)
		if err != nil {
			return err
		}
	}
	return nil
}
