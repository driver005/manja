// Package workflows is a no-code workflow automation extension: workspace
// rules react to core CRM events by adding a note or creating a task.
package workflows

import (
	"context"
	"errors"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

const migrationSQL = `
CREATE TABLE IF NOT EXISTS workflow_rules (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL,
    name text NOT NULL,
    event_name text NOT NULL,
    condition jsonb NOT NULL DEFAULT '{}'::jsonb,
    action_type text NOT NULL CHECK (action_type IN ('add_note', 'create_task', 'scheduled_reminder', 'scheduled_report', 'scheduled_cleanup')),
    action_config jsonb NOT NULL DEFAULT '{}'::jsonb,
    schedule text NOT NULL DEFAULT '',
    enabled boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS workflow_rules_workspace_event_idx
    ON workflow_rules (workspace_id, event_name) WHERE enabled;

CREATE TABLE IF NOT EXISTS workflow_executions (
    id bigserial PRIMARY KEY,
    workspace_id uuid NOT NULL,
    rule_id uuid NOT NULL REFERENCES workflow_rules(id) ON DELETE CASCADE,
    event_id bigint NOT NULL,
    event_name text NOT NULL,
    status text NOT NULL CHECK (status IN ('success', 'skipped', 'error')),
    error_message text NOT NULL DEFAULT '',
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (workspace_id, rule_id, event_id)
);

CREATE INDEX IF NOT EXISTS workflow_executions_workspace_created_idx
    ON workflow_executions (workspace_id, created_at DESC);
`

const combinedActionMigrationSQL = `
ALTER TABLE workflow_rules DROP CONSTRAINT IF EXISTS workflow_rules_action_type_check;
ALTER TABLE workflow_rules ADD CONSTRAINT workflow_rules_action_type_check
    CHECK (action_type IN ('add_note', 'create_task', 'add_note_and_task', 'scheduled_reminder', 'scheduled_report', 'scheduled_cleanup'));
`

const scheduledRulesMigrationSQL = `
ALTER TABLE workflow_rules ADD COLUMN IF NOT EXISTS schedule text NOT NULL DEFAULT '';
ALTER TABLE workflow_rules DROP CONSTRAINT IF EXISTS workflow_rules_action_type_check;
ALTER TABLE workflow_rules ADD CONSTRAINT workflow_rules_action_type_check
    CHECK (action_type IN ('add_note', 'create_task', 'add_note_and_task', 'scheduled_reminder', 'scheduled_report', 'scheduled_cleanup'));
CREATE INDEX IF NOT EXISTS workflow_rules_workspace_schedule_idx
    ON workflow_rules (workspace_id, schedule) WHERE enabled AND schedule <> '';
`

const advancedActionsMigrationSQL = `
ALTER TABLE workflow_rules DROP CONSTRAINT IF EXISTS workflow_rules_action_type_check;
ALTER TABLE workflow_rules ADD CONSTRAINT workflow_rules_action_type_check
    CHECK (action_type IN ('add_note', 'create_task', 'add_note_and_task', 'webhook', 'transform', 'scheduled_reminder', 'scheduled_report', 'scheduled_cleanup'));

ALTER TABLE workflow_executions DROP CONSTRAINT IF EXISTS workflow_executions_status_check;
ALTER TABLE workflow_executions ADD CONSTRAINT workflow_executions_status_check
    CHECK (status IN ('success', 'skipped', 'error', 'pending'));

ALTER TABLE workflow_executions ADD COLUMN IF NOT EXISTS input_payload jsonb NOT NULL DEFAULT '{}'::jsonb;
ALTER TABLE workflow_executions ADD COLUMN IF NOT EXISTS output_payload jsonb NOT NULL DEFAULT '{}'::jsonb;
ALTER TABLE workflow_executions ADD COLUMN IF NOT EXISTS attempt_count integer NOT NULL DEFAULT 1;
ALTER TABLE workflow_executions ADD COLUMN IF NOT EXISTS last_attempt_at timestamptz;
CREATE INDEX IF NOT EXISTS workflow_executions_rule_created_idx
    ON workflow_executions (workspace_id, rule_id, created_at DESC);
`

// Extension implements the workflows plugin.
type Extension struct{}

// New returns the workflows extension.
func New() extension.Extension { return Extension{} }

func (Extension) Descriptor() extension.Descriptor {
	return extension.Descriptor{
		ID:             ExtensionID,
		Name:           "Workflows",
		Description:    "No-code automation rules that add notes or create tasks when CRM events happen.",
		Version:        "1.0.0",
		DefaultEnabled: false,
	}
}

func (Extension) Register(reg *extension.Registrar, deps extension.Deps) error {
	if deps.Storage == nil {
		return errors.New("workflows requires the storage service")
	}
	if deps.Records == nil {
		return errors.New("workflows requires the record service")
	}
	now := deps.Now
	if now == nil {
		now = time.Now
	}
	repo := NewPostgresRepository(deps.Storage)
	if err := reg.AddMigration("initial_schema", migrationSQL); err != nil {
		return err
	}
	if err := reg.AddMigration("002_allow_add_note_and_task", combinedActionMigrationSQL); err != nil {
		return err
	}
	if err := reg.AddMigration("003_scheduled_rules", scheduledRulesMigrationSQL); err != nil {
		return err
	}
	if err := reg.AddMigration("004_advanced_actions_and_run_logs", advancedActionsMigrationSQL); err != nil {
		return err
	}
	if err := reg.AddNavItem(extension.NavItem{
		ID:    "workflows",
		Label: "Workflows",
		Href:  "/ext/workflows",
		Icon:  "sparkle",
	}); err != nil {
		return err
	}
	handlers := newHTTPHandlers(repo, deps.Records, now)
	if err := handlers.register(reg); err != nil {
		return err
	}
	sched := newScheduler(repo, deps.Records, deps.RecordWriter, now, deps.Jobs)
	handler := newEventHandler(repo, deps.Records, now, sched)
	if err := reg.HandleEvent("*", func(ctx context.Context, event extension.Event) error {
		return handler(ctx, event)
	}); err != nil {
		return err
	}
	if err := reg.AddJob(schedulerJobName, sched.handle); err != nil {
		return err
	}
	return nil
}
