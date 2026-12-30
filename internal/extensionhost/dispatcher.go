package extensionhost

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"strings"
	"time"

	"github.com/driver005/manja/internal/store"
	"github.com/driver005/manja/pkg/extension"
)

const (
	defaultBatchSize      = 20
	defaultLease          = 2 * time.Minute
	defaultHandlerTimeout = 10 * time.Second
	defaultMaxAttempts    = 8
	defaultPollInterval   = 2 * time.Second
	defaultEventRetention = 30 * 24 * time.Hour
)

// Dispatcher delivers outbox events to enabled extension handlers at least once.
type Dispatcher struct {
	store          *store.Store
	registry       *extension.Registry
	logger         *slog.Logger
	BatchSize      int
	Lease          time.Duration
	HandlerTimeout time.Duration
	MaxAttempts    int
	PollInterval   time.Duration
	Retention      time.Duration
}

func NewDispatcher(st *store.Store, registry *extension.Registry, logger *slog.Logger) *Dispatcher {
	if logger == nil {
		logger = slog.Default()
	}
	return &Dispatcher{
		store: st, registry: registry, logger: logger,
		BatchSize: defaultBatchSize, Lease: defaultLease, HandlerTimeout: defaultHandlerTimeout,
		MaxAttempts: defaultMaxAttempts, PollInterval: defaultPollInterval, Retention: defaultEventRetention,
	}
}

// Run polls the outbox until ctx is cancelled. It performs an immediate pass.
func (d *Dispatcher) Run(ctx context.Context) {
	poll := time.NewTicker(d.PollInterval)
	defer poll.Stop()
	prune := time.NewTicker(time.Hour)
	defer prune.Stop()

	for {
		if _, err := d.RunOnce(ctx); err != nil && !errors.Is(err, context.Canceled) {
			d.logger.Error("extension event pass failed", "error", err)
		}
		select {
		case <-ctx.Done():
			return
		case <-poll.C:
		case <-prune.C:
			if removed, err := d.store.PruneEvents(ctx, d.Retention); err != nil && !errors.Is(err, context.Canceled) {
				d.logger.Warn("prune extension events failed", "error", err)
			} else if removed > 0 {
				d.logger.Info("pruned extension events", "count", removed)
			}
		}
	}
}

// RunOnce claims and processes all currently due batches. It is safe to call
// concurrently with other dispatchers (claims use FOR UPDATE SKIP LOCKED).
func (d *Dispatcher) RunOnce(ctx context.Context) (int, error) {
	if d.registry == nil {
		return 0, nil
	}
	total := 0
	for {
		if err := ctx.Err(); err != nil {
			return total, err
		}
		events, err := d.store.ClaimDueEvents(ctx, d.BatchSize, d.Lease)
		if err != nil {
			return total, err
		}
		if len(events) == 0 {
			return total, nil
		}
		for _, event := range events {
			d.process(ctx, event)
			total++
		}
	}
}

func (d *Dispatcher) process(ctx context.Context, stored store.DomainEvent) {
	logger := d.logger.With("event_id", stored.ID, "event", stored.Name, "workspace_id", stored.WorkspaceID)
	handlers := d.registry.HandlersFor(stored.Name)
	if len(handlers) == 0 {
		if err := d.store.CompleteEvent(ctx, stored.ID); err != nil {
			logger.Error("complete event without handlers", "error", err)
		}
		return
	}
	overrides, err := d.store.ListExtensionOverrides(ctx, stored.WorkspaceID)
	if err != nil {
		logger.Error("load extension state for event", "error", err)
		_ = d.store.FailEvent(ctx, stored.ID, err.Error(), d.MaxAttempts)
		return
	}
	enabled := EffectiveEnabled(d.registry, overrides)
	event := extension.Event{
		ID: stored.ID, Name: stored.Name, WorkspaceID: stored.WorkspaceID, ActorID: stored.ActorID,
		EntityType: stored.EntityType, EntityID: stored.EntityID, Payload: stored.Payload, OccurredAt: stored.OccurredAt,
	}

	var failures []string
	invoked := 0
	for _, registered := range handlers {
		if !enabled[registered.ExtensionID] {
			continue
		}
		invoked++
		started := time.Now()
		if err := d.invoke(ctx, registered, event); err != nil {
			logger.Error("extension event handler failed", "extension_id", registered.ExtensionID, "attempt", stored.Attempts+1, "duration", time.Since(started), "error", err)
			failures = append(failures, fmt.Sprintf("%s: %v", registered.ExtensionID, err))
		} else {
			logger.Info("extension event handled", "extension_id", registered.ExtensionID, "duration", time.Since(started))
		}
	}
	if invoked == 0 {
		if err := d.store.CompleteEvent(ctx, stored.ID); err != nil {
			logger.Error("complete skipped event", "error", err)
		}
		return
	}
	if len(failures) > 0 {
		if err := d.store.FailEvent(ctx, stored.ID, strings.Join(failures, "; "), d.MaxAttempts); err != nil {
			logger.Error("record event failure", "error", err)
		}
		return
	}
	if err := d.store.CompleteEvent(ctx, stored.ID); err != nil {
		logger.Error("complete event", "error", err)
	}
}

func (d *Dispatcher) invoke(ctx context.Context, registered extension.RegisteredHandler, event extension.Event) (err error) {
	defer func() {
		if recovered := recover(); recovered != nil {
			err = fmt.Errorf("handler panic: %v", recovered)
		}
	}()
	handlerCtx, cancel := context.WithTimeout(ctx, d.HandlerTimeout)
	defer cancel()
	return registered.Handler(handlerCtx, event)
}
