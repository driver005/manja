package extensionhost

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/driver005/manja/internal/store"
	"github.com/driver005/manja/pkg/extension"
)

// Migrate creates one isolated schema per extension and applies each registered
// migration exactly once. Core migrations must already have run.
func Migrate(ctx context.Context, pool *pgxpool.Pool, registry *extension.Registry) error {
	if registry == nil {
		return nil
	}
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return fmt.Errorf("acquire migration connection: %w", err)
	}
	defer conn.Release()
	if _, err := conn.Exec(ctx, `SELECT pg_advisory_lock(hashtext('manja_extension_migrations'))`); err != nil {
		return fmt.Errorf("lock extension migrations: %w", err)
	}
	defer func() {
		unlockCtx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
		defer cancel()
		_, _ = conn.Exec(unlockCtx, `SELECT pg_advisory_unlock(hashtext('manja_extension_migrations'))`)
	}()

	if _, err := conn.Exec(ctx, `
		CREATE TABLE IF NOT EXISTS schema_migrations (
			version text PRIMARY KEY,
			applied_at timestamptz NOT NULL DEFAULT now()
		)`); err != nil {
		return fmt.Errorf("prepare extension migrations: %w", err)
	}
	created := map[string]bool{}
	migrations := registry.Migrations()
	for _, migration := range migrations {
		schema := extension.SchemaName(migration.ExtensionID)
		if !created[migration.ExtensionID] {
			if _, err := conn.Exec(ctx, `CREATE SCHEMA IF NOT EXISTS `+pgx.Identifier{schema}.Sanitize()); err != nil {
				return fmt.Errorf("create schema for %s: %w", migration.ExtensionID, err)
			}
			created[migration.ExtensionID] = true
		}
		version := "ext:" + migration.ExtensionID + ":" + migration.Name
		var applied bool
		err := conn.QueryRow(ctx, `SELECT EXISTS (SELECT 1 FROM schema_migrations WHERE version = $1)`, version).Scan(&applied)
		if err != nil {
			return fmt.Errorf("check extension migration %s: %w", version, err)
		}
		if applied {
			continue
		}
		tx, err := conn.Begin(ctx)
		if err != nil {
			return fmt.Errorf("begin extension migration %s: %w", version, err)
		}
		if _, err := tx.Exec(ctx, `SET LOCAL search_path TO `+pgx.Identifier{schema}.Sanitize()); err != nil {
			_ = tx.Rollback(ctx)
			return fmt.Errorf("scope extension migration %s: %w", version, err)
		}
		if _, err := tx.Exec(ctx, migration.SQL, pgx.QueryExecModeSimpleProtocol); err != nil {
			_ = tx.Rollback(ctx)
			return fmt.Errorf("apply extension migration %s: %w", version, err)
		}
		if _, err := tx.Exec(ctx, `INSERT INTO public.schema_migrations (version) VALUES ($1)`, version); err != nil {
			_ = tx.Rollback(ctx)
			return fmt.Errorf("record extension migration %s: %w", version, err)
		}
		if err := tx.Commit(ctx); err != nil {
			return fmt.Errorf("commit extension migration %s: %w", version, err)
		}
	}
	for _, descriptor := range registry.Descriptors() {
		if created[descriptor.ID] {
			continue
		}
		schema := extension.SchemaName(descriptor.ID)
		if _, err := conn.Exec(ctx, `CREATE SCHEMA IF NOT EXISTS `+pgx.Identifier{schema}.Sanitize()); err != nil {
			return fmt.Errorf("create schema for %s: %w", descriptor.ID, err)
		}
	}
	return nil
}

const (
	jobBatchSize      = 20
	jobLease          = 2 * time.Minute
	jobHandlerTimeout = 30 * time.Second
	jobMaxAttempts    = 8
	jobPollInterval   = 2 * time.Second
)

// JobDispatcher delivers durable extension jobs to enabled extensions.
type JobDispatcher struct {
	store          *store.Store
	registry       *extension.Registry
	logger         *slog.Logger
	BatchSize      int
	Lease          time.Duration
	HandlerTimeout time.Duration
	MaxAttempts    int
	PollInterval   time.Duration
}

func NewJobDispatcher(st *store.Store, registry *extension.Registry, logger *slog.Logger) *JobDispatcher {
	if logger == nil {
		logger = slog.Default()
	}
	return &JobDispatcher{
		store: st, registry: registry, logger: logger,
		BatchSize: jobBatchSize, Lease: jobLease, HandlerTimeout: jobHandlerTimeout,
		MaxAttempts: jobMaxAttempts, PollInterval: jobPollInterval,
	}
}

// Run polls due jobs until ctx is cancelled, starting with an immediate pass.
func (d *JobDispatcher) Run(ctx context.Context) {
	poll := time.NewTicker(d.PollInterval)
	defer poll.Stop()
	for {
		if _, err := d.RunOnce(ctx); err != nil && !errors.Is(err, context.Canceled) {
			d.logger.Error("extension job pass failed", "error", err)
		}
		select {
		case <-ctx.Done():
			return
		case <-poll.C:
		}
	}
}

// RunOnce claims and processes all currently due jobs.
func (d *JobDispatcher) RunOnce(ctx context.Context) (int, error) {
	if d.registry == nil {
		return 0, nil
	}
	total := 0
	for {
		if err := ctx.Err(); err != nil {
			return total, err
		}
		jobs, err := d.store.ClaimDueExtensionJobs(ctx, d.BatchSize, d.Lease)
		if err != nil {
			return total, err
		}
		if len(jobs) == 0 {
			return total, nil
		}
		for _, job := range jobs {
			d.process(ctx, job)
			total++
		}
	}
}

func (d *JobDispatcher) process(ctx context.Context, stored store.ExtensionJob) {
	logger := d.logger.With("job_id", stored.ID, "extension_id", stored.ExtensionID, "job", stored.Name, "workspace_id", stored.WorkspaceID)
	handler, ok := d.registry.JobHandler(stored.ExtensionID, stored.Name)
	if !ok {
		logger.Error("extension job handler missing")
		if err := d.store.FailExtensionJob(ctx, stored.ID, "job handler is not registered", d.MaxAttempts); err != nil {
			logger.Error("record missing-handler job failure", "error", err)
		}
		return
	}
	overrides, err := d.store.ListExtensionOverrides(ctx, stored.WorkspaceID)
	if err != nil {
		logger.Error("load extension state for job", "error", err)
		if failErr := d.store.FailExtensionJob(ctx, stored.ID, err.Error(), d.MaxAttempts); failErr != nil {
			logger.Error("record extension job failure", "error", failErr)
		}
		return
	}
	if !EffectiveEnabled(d.registry, overrides)[stored.ExtensionID] {
		logger.Info("extension job skipped because extension is disabled")
		if err := d.store.CompleteExtensionJob(ctx, stored.ID); err != nil {
			logger.Error("complete skipped extension job", "error", err)
		}
		return
	}
	started := time.Now()
	err = d.invokeJob(ctx, handler, extension.Job{
		ID: stored.ID, ExtensionID: stored.ExtensionID, WorkspaceID: stored.WorkspaceID,
		Name: stored.Name, Payload: stored.Payload, Attempts: stored.Attempts,
	})
	if err != nil {
		logger.Error("extension job failed", "attempt", stored.Attempts+1, "duration", time.Since(started), "error", err)
		if failErr := d.store.FailExtensionJob(ctx, stored.ID, err.Error(), d.MaxAttempts); failErr != nil {
			logger.Error("record extension job failure", "error", failErr)
		}
		return
	}
	if err := d.store.CompleteExtensionJob(ctx, stored.ID); err != nil {
		logger.Error("complete extension job", "error", err)
		return
	}
	logger.Info("extension job handled", "duration", time.Since(started))
}

func (d *JobDispatcher) invokeJob(ctx context.Context, handler extension.JobHandler, job extension.Job) (err error) {
	defer func() {
		if recovered := recover(); recovered != nil {
			err = fmt.Errorf("job panic: %v", recovered)
		}
	}()
	jobCtx, cancel := context.WithTimeout(ctx, d.HandlerTimeout)
	defer cancel()
	return handler(jobCtx, job)
}
