-- Extension enablement, durable domain events, and idempotent note writes.
CREATE TABLE workspace_extensions (
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    extension_id text NOT NULL,
    enabled boolean NOT NULL,
    settings jsonb NOT NULL DEFAULT '{}'::jsonb,
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, extension_id)
);

CREATE TABLE domain_events (
    id bigserial PRIMARY KEY,
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    actor_id uuid REFERENCES users(id) ON DELETE SET NULL,
    name text NOT NULL,
    entity_type text NOT NULL DEFAULT '',
    entity_id uuid,
    payload jsonb NOT NULL DEFAULT '{}'::jsonb,
    created_at timestamptz NOT NULL DEFAULT now(),
    available_at timestamptz NOT NULL DEFAULT now(),
    processed_at timestamptz,
    failed_at timestamptz,
    attempts integer NOT NULL DEFAULT 0,
    last_error text NOT NULL DEFAULT '',
    locked_until timestamptz
);

CREATE INDEX domain_events_due_idx
    ON domain_events (available_at, id)
    WHERE processed_at IS NULL AND failed_at IS NULL;

CREATE INDEX domain_events_workspace_idx
    ON domain_events (workspace_id, created_at DESC);

ALTER TABLE notes ADD COLUMN idempotency_key text;

CREATE UNIQUE INDEX notes_idempotency_idx
    ON notes (workspace_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;
