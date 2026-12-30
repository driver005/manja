-- Twenty-parity extension: workspace-defined custom fields on standard records.
CREATE TABLE custom_field_definitions (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    entity_type text NOT NULL CHECK (entity_type IN ('company', 'person', 'opportunity')),
    label text NOT NULL,
    field_key text NOT NULL,
    field_type text NOT NULL CHECK (field_type IN ('text', 'number', 'date', 'checkbox', 'select')),
    options jsonb NOT NULL DEFAULT '[]'::jsonb,
    position integer NOT NULL DEFAULT 0,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (workspace_id, entity_type, field_key),
    UNIQUE (workspace_id, entity_type, label)
);

CREATE INDEX custom_field_definitions_scope_idx
    ON custom_field_definitions (workspace_id, entity_type, position);

ALTER TABLE companies
    ADD COLUMN custom_fields jsonb NOT NULL DEFAULT '{}'::jsonb;

ALTER TABLE people
    ADD COLUMN custom_fields jsonb NOT NULL DEFAULT '{}'::jsonb;

ALTER TABLE opportunities
    ADD COLUMN custom_fields jsonb NOT NULL DEFAULT '{}'::jsonb;
