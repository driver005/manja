-- Durable extension settings and background jobs.
CREATE TABLE extension_settings (
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    extension_id text NOT NULL,
    key text NOT NULL,
    value jsonb NOT NULL DEFAULT '{}'::jsonb,
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, extension_id, key)
);

CREATE TABLE extension_jobs (
    id bigserial PRIMARY KEY,
    extension_id text NOT NULL,
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    name text NOT NULL,
    payload jsonb NOT NULL DEFAULT '{}'::jsonb,
    idempotency_key text,
    run_at timestamptz NOT NULL DEFAULT now(),
    attempts integer NOT NULL DEFAULT 0,
    max_attempts integer NOT NULL DEFAULT 8,
    processed_at timestamptz,
    failed_at timestamptz,
    last_error text NOT NULL DEFAULT '',
    locked_until timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX extension_jobs_due_idx
    ON extension_jobs (run_at, id)
    WHERE processed_at IS NULL AND failed_at IS NULL;

CREATE UNIQUE INDEX extension_jobs_idempotency_idx
    ON extension_jobs (extension_id, name, idempotency_key)
    WHERE idempotency_key IS NOT NULL;
