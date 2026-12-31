CREATE TABLE slack_teams_configs (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    provider_type text NOT NULL CHECK (provider_type IN ('slack', 'teams')),
    name text NOT NULL,
    enabled boolean NOT NULL DEFAULT false,
    webhook_url text NOT NULL,
    bot_token text,
    channel_id text,
    notify_on_new_company boolean NOT NULL DEFAULT true,
    notify_on_new_person boolean NOT NULL DEFAULT true,
    notify_on_new_opportunity boolean NOT NULL DEFAULT true,
    notify_on_stage_change boolean NOT NULL DEFAULT true,
    notify_on_task_due boolean NOT NULL DEFAULT true,
    notify_on_note_added boolean NOT NULL DEFAULT false,
    last_notification_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (workspace_id, provider_type, name)
);

CREATE INDEX slack_teams_configs_workspace_idx ON slack_teams_configs (workspace_id);

CREATE TABLE slack_teams_messages (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    config_id uuid NOT NULL REFERENCES slack_teams_configs(id) ON DELETE CASCADE,
    channel text NOT NULL DEFAULT '',
    message_type text NOT NULL,
    content text NOT NULL,
    external_message_id text,
    status text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'sent', 'failed')),
    error_message text NOT NULL DEFAULT '',
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX slack_teams_messages_workspace_config_created_idx ON slack_teams_messages (workspace_id, config_id, created_at DESC);
CREATE INDEX slack_teams_messages_workspace_status_idx ON slack_teams_messages (workspace_id, status);