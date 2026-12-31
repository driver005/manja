CREATE TABLE interactions (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    entity_type text NOT NULL CHECK (entity_type IN ('company', 'person', 'opportunity')),
    entity_id uuid NOT NULL,
    interaction_type text NOT NULL CHECK (interaction_type IN ('email', 'meeting', 'call', 'note')),
    direction text CHECK (direction IN ('inbound', 'outbound')),
    subject text NOT NULL DEFAULT '',
    body text NOT NULL DEFAULT '',
    from_address text NOT NULL DEFAULT '',
    to_address text NOT NULL DEFAULT '',
    occurred_at timestamptz NOT NULL DEFAULT now(),
    duration_minutes integer,
    provider text,
    external_id text,
    created_by uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX interactions_entity_idx ON interactions (workspace_id, entity_type, entity_id, occurred_at DESC);
CREATE INDEX interactions_occurred_idx ON interactions (workspace_id, occurred_at DESC);
CREATE UNIQUE INDEX interactions_external_unique ON interactions (workspace_id, provider, external_id) WHERE external_id IS NOT NULL AND external_id != '';
