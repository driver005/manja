package store

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"
)

// DB exposes the connection pool to the extension host's storage and migration
// adapters. Application handlers use the typed workspace-scoped methods instead.
func (s *Store) DB() *pgxpool.Pool { return s.pool }

// ExtensionJob is a claimed durable job delivered to an extension worker.
type ExtensionJob struct {
	ID          int64
	ExtensionID string
	WorkspaceID string
	Name        string
	Payload     json.RawMessage
	Attempts    int
}

// GetExtensionSetting returns one extension-owned JSON setting.
func (s *Store) GetExtensionSetting(ctx context.Context, workspaceID, extensionID, key string) (json.RawMessage, bool, error) {
	var raw []byte
	err := s.pool.QueryRow(ctx, `
		SELECT value FROM extension_settings
		WHERE workspace_id = $1 AND extension_id = $2 AND key = $3`,
		workspaceID, extensionID, key).Scan(&raw)
	if errors.Is(err, pgx.ErrNoRows) {
		return nil, false, nil
	}
	if err != nil {
		return nil, false, fmt.Errorf("get extension setting: %w", err)
	}
	return json.RawMessage(raw), true, nil
}

// SetExtensionSetting upserts one extension-owned JSON setting.
func (s *Store) SetExtensionSetting(ctx context.Context, workspaceID, extensionID, key string, value []byte) error {
	if len(value) == 0 {
		value = []byte(`{}`)
	}
	_, err := s.pool.Exec(ctx, `
		INSERT INTO extension_settings (workspace_id, extension_id, key, value, updated_at)
		VALUES ($1, $2, $3, $4::jsonb, now())
		ON CONFLICT (workspace_id, extension_id, key)
		DO UPDATE SET value = EXCLUDED.value, updated_at = now()`,
		workspaceID, extensionID, key, string(value))
	if err != nil {
		return fmt.Errorf("set extension setting: %w", err)
	}
	return nil
}

// DeleteExtensionSetting removes one extension-owned setting.
func (s *Store) DeleteExtensionSetting(ctx context.Context, workspaceID, extensionID, key string) error {
	_, err := s.pool.Exec(ctx, `
		DELETE FROM extension_settings
		WHERE workspace_id = $1 AND extension_id = $2 AND key = $3`,
		workspaceID, extensionID, key)
	if err != nil {
		return fmt.Errorf("delete extension setting: %w", err)
	}
	return nil
}

// EnqueueExtensionJob inserts a durable job. A repeated idempotency key is a no-op.
func (s *Store) EnqueueExtensionJob(ctx context.Context, extensionID, workspaceID, name string, payload []byte, runAt time.Time, idempotencyKey string) error {
	if len(payload) == 0 {
		payload = []byte(`{}`)
	}
	if runAt.IsZero() {
		runAt = time.Now()
	}
	var key any
	if idempotencyKey != "" {
		key = idempotencyKey
	}
	_, err := s.pool.Exec(ctx, `
		INSERT INTO extension_jobs (extension_id, workspace_id, name, payload, run_at, idempotency_key)
		VALUES ($1, $2, $3, $4::jsonb, $5, $6)
		ON CONFLICT (workspace_id, extension_id, name, idempotency_key)
		WHERE idempotency_key IS NOT NULL DO NOTHING`,
		extensionID, workspaceID, name, string(payload), runAt, key)
	if err != nil {
		return fmt.Errorf("enqueue extension job: %w", err)
	}
	return nil
}

// ClaimDueExtensionJobs leases a batch of due jobs. SKIP LOCKED allows multiple
// application instances to poll safely.
func (s *Store) ClaimDueExtensionJobs(ctx context.Context, limit int, lease time.Duration) ([]ExtensionJob, error) {
	if limit <= 0 {
		limit = 20
	}
	leaseSeconds := int(lease.Seconds())
	if leaseSeconds < 1 {
		leaseSeconds = 30
	}
	rows, err := s.pool.Query(ctx, `
		WITH due AS (
			SELECT id FROM extension_jobs
			WHERE processed_at IS NULL AND failed_at IS NULL
			  AND run_at <= now()
			  AND (locked_until IS NULL OR locked_until < now())
			ORDER BY id
			LIMIT $1
			FOR UPDATE SKIP LOCKED
		)
		UPDATE extension_jobs j
		SET locked_until = now() + make_interval(secs => $2)
		FROM due
		WHERE j.id = due.id
		RETURNING j.id, j.extension_id, j.workspace_id::text, j.name, j.payload, j.attempts`, limit, leaseSeconds)
	if err != nil {
		return nil, fmt.Errorf("claim extension jobs: %w", err)
	}
	defer rows.Close()

	jobs := make([]ExtensionJob, 0)
	for rows.Next() {
		var job ExtensionJob
		var payload []byte
		if err := rows.Scan(&job.ID, &job.ExtensionID, &job.WorkspaceID, &job.Name, &payload, &job.Attempts); err != nil {
			return nil, err
		}
		job.Payload = json.RawMessage(payload)
		jobs = append(jobs, job)
	}
	return jobs, rows.Err()
}

// CompleteExtensionJob marks a job successful.
func (s *Store) CompleteExtensionJob(ctx context.Context, id int64) error {
	_, err := s.pool.Exec(ctx, `
		UPDATE extension_jobs
		SET processed_at = now(), locked_until = NULL, last_error = '', attempts = attempts + 1
		WHERE id = $1`, id)
	return err
}

// FailExtensionJob records an error and schedules a retry with capped backoff.
func (s *Store) FailExtensionJob(ctx context.Context, id int64, message string, maxAttempts int) error {
	if maxAttempts <= 0 {
		maxAttempts = 8
	}
	if len([]rune(message)) > 1000 {
		message = string([]rune(message)[:1000])
	}
	_, err := s.pool.Exec(ctx, `
		UPDATE extension_jobs
		SET attempts = attempts + 1,
		    last_error = $2,
		    locked_until = NULL,
		    failed_at = CASE WHEN attempts + 1 >= $3 THEN now() ELSE failed_at END,
		    run_at = CASE WHEN attempts + 1 >= $3 THEN run_at
		                  ELSE now() + make_interval(secs => LEAST(3600, 5 * POWER(2, LEAST(attempts, 8)))::double precision) END
		WHERE id = $1`, id, message, maxAttempts)
	return err
}

// PutExtensionSecret stores encrypted secret material for an extension.
func (s *Store) PutExtensionSecret(ctx context.Context, workspaceID, extensionID, key string, nonce, ciphertext []byte) error {
	_, err := s.pool.Exec(ctx, `
		INSERT INTO extension_secrets (workspace_id, extension_id, key, nonce, ciphertext, updated_at)
		VALUES ($1, $2, $3, $4, $5, now())
		ON CONFLICT (workspace_id, extension_id, key)
		DO UPDATE SET nonce = EXCLUDED.nonce, ciphertext = EXCLUDED.ciphertext, updated_at = now()`,
		workspaceID, extensionID, key, nonce, ciphertext)
	if err != nil {
		return fmt.Errorf("put extension secret: %w", err)
	}
	return nil
}

// GetExtensionSecret returns encrypted secret material for an extension.
func (s *Store) GetExtensionSecret(ctx context.Context, workspaceID, extensionID, key string) (nonce, ciphertext []byte, found bool, err error) {
	err = s.pool.QueryRow(ctx, `
		SELECT nonce, ciphertext FROM extension_secrets
		WHERE workspace_id = $1 AND extension_id = $2 AND key = $3`,
		workspaceID, extensionID, key).Scan(&nonce, &ciphertext)
	if errors.Is(err, pgx.ErrNoRows) {
		return nil, nil, false, nil
	}
	if err != nil {
		return nil, nil, false, fmt.Errorf("get extension secret: %w", err)
	}
	return nonce, ciphertext, true, nil
}

// DeleteExtensionSecret removes secret material for an extension.
func (s *Store) DeleteExtensionSecret(ctx context.Context, workspaceID, extensionID, key string) error {
	_, err := s.pool.Exec(ctx, `
		DELETE FROM extension_secrets
		WHERE workspace_id = $1 AND extension_id = $2 AND key = $3`,
		workspaceID, extensionID, key)
	if err != nil {
		return fmt.Errorf("delete extension secret: %w", err)
	}
	return nil
}

// AddRecordNoteOnce adds an idempotent note to any core record relation.
func (s *Store) AddRecordNoteOnce(ctx context.Context, workspaceID, actorID, relationType, relationID, body, idempotencyKey string) error {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	companyID, personID, opportunityID, err := relationTargets(ctx, tx, workspaceID, relationType, relationID)
	if err != nil {
		return err
	}
	var key any
	if idempotencyKey != "" {
		key = idempotencyKey
	}
	tag, err := tx.Exec(ctx, `
		INSERT INTO notes (workspace_id, author_id, body, company_id, person_id, opportunity_id, idempotency_key)
		VALUES ($1, $2, $3, $4, $5, $6, $7)
		ON CONFLICT (workspace_id, idempotency_key) WHERE idempotency_key IS NOT NULL DO NOTHING`,
		workspaceID, nullableID(actorID), body, nullableID(companyID), nullableID(personID), nullableID(opportunityID), key)
	if err != nil {
		return fmt.Errorf("add idempotent record note: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return tx.Commit(ctx)
	}
	if err := logActivity(ctx, tx, workspaceID, actorID, "note_added", "added a note", companyID, personID, opportunityID); err != nil {
		return err
	}
	if err := enqueueEvent(ctx, tx, workspaceID, actorID, "note.added", "note", "", map[string]any{
		"relation_type": relationType, "relation_id": relationID, "body": body,
	}); err != nil {
		return err
	}
	return tx.Commit(ctx)
}

// ListExtensionJobs returns recent jobs for an extension in a workspace. It is
// used by extension status pages and tests.
func (s *Store) ListExtensionJobs(ctx context.Context, workspaceID, extensionID string, limit int) ([]ExtensionJob, error) {
	if limit <= 0 {
		limit = 20
	}
	rows, err := s.pool.Query(ctx, `
		SELECT id, extension_id, workspace_id::text, name, payload, attempts
		FROM extension_jobs
		WHERE workspace_id = $1 AND extension_id = $2
		ORDER BY id DESC LIMIT $3`, workspaceID, extensionID, limit)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	jobs := make([]ExtensionJob, 0)
	for rows.Next() {
		var job ExtensionJob
		var payload []byte
		if err := rows.Scan(&job.ID, &job.ExtensionID, &job.WorkspaceID, &job.Name, &payload, &job.Attempts); err != nil {
			return nil, err
		}
		job.Payload = json.RawMessage(payload)
		jobs = append(jobs, job)
	}
	return jobs, rows.Err()
}

// WorkspaceUserExists reports whether a user belongs to the workspace. It is
// used to validate opportunity owner assignments from extensions.
func (s *Store) WorkspaceUserExists(ctx context.Context, workspaceID, userID string) (bool, error) {
	var exists bool
	err := s.pool.QueryRow(ctx, `
		SELECT EXISTS (
			SELECT 1 FROM memberships
			WHERE workspace_id = $1 AND user_id::text = $2
		)`, workspaceID, userID).Scan(&exists)
	if err != nil {
		return false, fmt.Errorf("check workspace member: %w", err)
	}
	return exists, nil
}

// SetOpportunityOwner updates only the owner of an active opportunity in the
// workspace. An empty ownerID clears the owner.
func (s *Store) SetOpportunityOwner(ctx context.Context, workspaceID, id, ownerID string) error {
	tag, err := s.pool.Exec(ctx, `
		UPDATE opportunities
		SET owner_id = $3, updated_at = now()
		WHERE id = $1 AND workspace_id = $2 AND archived_at IS NULL`,
		id, workspaceID, nullableID(ownerID))
	if err != nil {
		return fmt.Errorf("set opportunity owner: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}
