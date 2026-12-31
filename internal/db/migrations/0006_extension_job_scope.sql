-- Scope job idempotency keys to the workspace as well as the extension.
DROP INDEX IF EXISTS extension_jobs_idempotency_idx;

CREATE UNIQUE INDEX extension_jobs_idempotency_idx
    ON extension_jobs (workspace_id, extension_id, name, idempotency_key)
    WHERE idempotency_key IS NOT NULL;
