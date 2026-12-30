// Package wonkickoff is a reference Manja extension: when an opportunity moves
// to a won stage, it adds a kickoff checklist note exactly once per event.
package wonkickoff

import (
	"context"
	"errors"
	"fmt"

	"github.com/driver005/manja/pkg/extension"
)

const noteBody = "Kickoff checklist: confirm the handover owner, schedule the kickoff, and share the onboarding plan with the customer."

type Extension struct{}

func New() extension.Extension { return Extension{} }

func (Extension) Descriptor() extension.Descriptor {
	return extension.Descriptor{
		ID:             "won-kickoff",
		Name:           "Won kickoff note",
		Description:    "Adds a kickoff checklist note to an opportunity when it moves into a won stage.",
		Version:        "1.0.0",
		DefaultEnabled: false,
	}
}

func (Extension) Register(reg *extension.Registrar, deps extension.Deps) error {
	if deps.Notes == nil {
		return errors.New("won-kickoff requires the note writer service")
	}
	return reg.HandleEvent("opportunity.stage_changed", func(ctx context.Context, event extension.Event) error {
		won, _ := event.Payload["is_won"].(bool)
		if !won {
			return nil
		}
		if event.EntityID == "" {
			return errors.New("opportunity.stage_changed is missing the opportunity id")
		}
		// The outbox delivers at least once; the event ID makes the note idempotent.
		return deps.Notes.AddOnce(ctx, event.WorkspaceID, event.ActorID, event.EntityID, noteBody, fmt.Sprintf("won-kickoff:%d", event.ID))
	})
}
