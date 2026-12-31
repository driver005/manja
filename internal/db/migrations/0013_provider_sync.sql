CREATE TABLE sync_providers (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    provider_type text NOT NULL CHECK (provider_type IN ('imap', 'smtp', 'caldav', 'google', 'microsoft')),
    name text NOT NULL,
    enabled boolean NOT NULL DEFAULT false,
    host text NOT NULL,
    port integer NOT NULL,
    username text NOT NULL,
    password text NOT NULL,
    use_tls boolean NOT NULL DEFAULT true,
    mailbox text,
    calendar_url text,
    sync_interval_minutes integer NOT NULL DEFAULT 15,
    last_sync_at timestamptz,
    last_sync_status text,
    last_sync_error text NOT NULL DEFAULT '',
    sync_cursor text,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (workspace_id, provider_type, name)
);

CREATE INDEX sync_providers_workspace_idx ON sync_providers (workspace_id);

CREATE TABLE synced_messages (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    provider_id uuid NOT NULL REFERENCES sync_providers(id) ON DELETE CASCADE,
    external_id text NOT NULL,
    subject text NOT NULL DEFAULT '',
    from_address text NOT NULL DEFAULT '',
    to_address text NOT NULL DEFAULT '',
    body_preview text NOT NULL DEFAULT '',
    occurred_at timestamptz NOT NULL,
    interaction_id uuid REFERENCES interactions(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (provider_id, external_id)
);

CREATE INDEX synced_messages_workspace_occurred_idx ON synced_messages (workspace_id, occurred_at DESC);

CREATE TABLE synced_events (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    provider_id uuid NOT NULL REFERENCES sync_providers(id) ON DELETE CASCADE,
    external_id text NOT NULL,
    title text NOT NULL DEFAULT '',
    description text NOT NULL DEFAULT '',
    start_time timestamptz NOT NULL,
    end_time timestamptz NOT NULL,
    location text NOT NULL DEFAULT '',
    attendees text NOT NULL DEFAULT '',
    interaction_id uuid REFERENCES interactions(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (provider_id, external_id)
);

CREATE INDEX synced_events_workspace_start_idx ON synced_events (workspace_id, start_time DESC);