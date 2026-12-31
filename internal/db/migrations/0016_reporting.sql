CREATE TABLE report_definitions (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    name text NOT NULL,
    description text NOT NULL DEFAULT '',
    report_type text NOT NULL CHECK (report_type IN ('pipeline_summary', 'revenue_by_month', 'conversion_funnel', 'top_companies', 'top_performers', 'activity_summary', 'custom')),
    config jsonb NOT NULL DEFAULT '{}',
    schedule text,
    enabled boolean NOT NULL DEFAULT true,
    created_by uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX report_definitions_workspace_created_idx ON report_definitions (workspace_id, created_at DESC);

CREATE TABLE report_runs (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    report_id uuid NOT NULL REFERENCES report_definitions(id) ON DELETE CASCADE,
    status text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'running', 'completed', 'failed')),
    result jsonb,
    error_message text NOT NULL DEFAULT '',
    started_at timestamptz,
    completed_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX report_runs_workspace_report_created_idx ON report_runs (workspace_id, report_id, created_at DESC);
CREATE INDEX report_runs_workspace_status_idx ON report_runs (workspace_id, status);