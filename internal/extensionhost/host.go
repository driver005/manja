// Package extensionhost connects compiled extensions to Manja's store and
// delivers durable domain events from the outbox.
package extensionhost

import (
	"context"
	"time"

	"github.com/driver005/manja/internal/store"
	"github.com/driver005/manja/pkg/extension"
)

// Host adapts Manja's workspace-scoped store to the narrow extension contracts.
type Host struct {
	store *store.Store
}

func NewHost(st *store.Store) *Host {
	return &Host{store: st}
}

func (h *Host) Deps() extension.Deps {
	return extension.Deps{
		Opportunities: h,
		Notes:         h,
		Now:           time.Now,
	}
}

// ListOpen returns open opportunities not updated since updatedBefore.
func (h *Host) ListOpen(ctx context.Context, workspaceID string, updatedBefore time.Time, limit int) ([]extension.Opportunity, error) {
	opportunities, err := h.store.ListOpportunities(ctx, workspaceID, store.OpportunityFilter{})
	if err != nil {
		return nil, err
	}
	if limit <= 0 {
		limit = 5
	}
	result := make([]extension.Opportunity, 0, limit)
	for _, o := range opportunities {
		if o.StageIsWon || o.StageIsLost {
			continue
		}
		if !o.UpdatedAt.Before(updatedBefore) {
			continue
		}
		result = append(result, extension.Opportunity{
			ID: o.ID, Name: o.Name, CompanyName: o.CompanyName, StageName: o.StageName,
			Amount: o.Amount, Currency: o.Currency, CloseDate: o.CloseDate, UpdatedAt: o.UpdatedAt,
		})
		if len(result) >= limit {
			break
		}
	}
	return result, nil
}

// AddOnce adds an extension-authored note idempotently.
func (h *Host) AddOnce(ctx context.Context, workspaceID, actorID, opportunityID, body, idempotencyKey string) error {
	return h.store.AddNoteOnce(ctx, workspaceID, actorID, opportunityID, body, idempotencyKey)
}

// EffectiveEnabled overlays stored workspace overrides on extension defaults.
func EffectiveEnabled(registry *extension.Registry, overrides map[string]bool) map[string]bool {
	enabled := make(map[string]bool)
	for _, descriptor := range registry.Descriptors() {
		enabled[descriptor.ID] = descriptor.DefaultEnabled
	}
	for id, value := range overrides {
		if _, exists := enabled[id]; exists {
			enabled[id] = value
		}
	}
	return enabled
}
