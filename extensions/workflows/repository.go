package workflows

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"strings"

	"github.com/jackc/pgx/v5"

	"github.com/driver005/manja/pkg/extension"
)

// ErrRuleNotFound is returned when a rule does not exist in the workspace.
var ErrRuleNotFound = errors.New("workflow rule not found")

// Repository persists workflow rules and execution logs for one extension schema.
type Repository interface {
	ListRules(ctx context.Context, workspaceID string) ([]Rule, error)
	GetRule(ctx context.Context, workspaceID, id string) (Rule, error)
	ListEnabledRulesForEvent(ctx context.Context, workspaceID, eventName string) ([]Rule, error)
	CreateRule(ctx context.Context, workspaceID string, input RuleInput) (Rule, error)
	UpdateRule(ctx context.Context, workspaceID, id string, input RuleInput) (found bool, err error)
	ToggleRule(ctx context.Context, workspaceID, id string) (enabled bool, found bool, err error)
	DeleteRule(ctx context.Context, workspaceID, id string) (found bool, err error)
	HasSuccessfulExecution(ctx context.Context, workspaceID, ruleID string, eventID int64) (bool, error)
	RecordExecution(ctx context.Context, execution Execution) error
	GetExecution(ctx context.Context, workspaceID string, id int64) (Execution, error)
	ListRecentExecutions(ctx context.Context, workspaceID string, limit int) ([]Execution, error)
	ListRecentExecutionsForRule(ctx context.Context, workspaceID, ruleID string, limit int) ([]Execution, error)
}

// PostgresRepository stores workflows in the isolated ext_workflows schema.
type PostgresRepository struct {
	db extension.Storage
}

// NewPostgresRepository builds a repository over extension storage.
func NewPostgresRepository(db extension.Storage) *PostgresRepository {
	return &PostgresRepository{db: db}
}

type rowScanner interface {
	Scan(dest ...any) error
}

const ruleColumns = `id::text, workspace_id::text, name, event_name, condition, action_type, action_config, schedule, enabled, created_at, updated_at`

func (r *PostgresRepository) ListRules(ctx context.Context, workspaceID string) ([]Rule, error) {
	rows, err := r.db.Query(ctx, `
		SELECT `+ruleColumns+`
		FROM ext_workflows.workflow_rules
		WHERE workspace_id = $1
		ORDER BY created_at DESC, id DESC`, workspaceID)
	if err != nil {
		return nil, fmt.Errorf("list workflow rules: %w", err)
	}
	defer rows.Close()
	rules := make([]Rule, 0)
	for rows.Next() {
		rule, err := scanRule(rows)
		if err != nil {
			return nil, err
		}
		rules = append(rules, rule)
	}
	if err := rows.Err(); err != nil {
		return nil, fmt.Errorf("list workflow rules: %w", err)
	}
	return rules, nil
}

func (r *PostgresRepository) GetRule(ctx context.Context, workspaceID, id string) (Rule, error) {
	row := r.db.QueryRow(ctx, `
		SELECT `+ruleColumns+`
		FROM ext_workflows.workflow_rules
		WHERE workspace_id = $1 AND id::text = $2`, workspaceID, id)
	rule, err := scanRule(row)
	if errors.Is(err, pgx.ErrNoRows) {
		return Rule{}, ErrRuleNotFound
	}
	if err != nil {
		return Rule{}, err
	}
	return rule, nil
}

func (r *PostgresRepository) ListEnabledRulesForEvent(ctx context.Context, workspaceID, eventName string) ([]Rule, error) {
	rows, err := r.db.Query(ctx, `
		SELECT `+ruleColumns+`
		FROM ext_workflows.workflow_rules
		WHERE workspace_id = $1 AND enabled = true AND event_name = $2
		ORDER BY created_at ASC, id ASC`, workspaceID, eventName)
	if err != nil {
		return nil, fmt.Errorf("list matching workflow rules: %w", err)
	}
	defer rows.Close()
	rules := make([]Rule, 0)
	for rows.Next() {
		rule, err := scanRule(rows)
		if err != nil {
			return nil, err
		}
		rules = append(rules, rule)
	}
	if err := rows.Err(); err != nil {
		return nil, fmt.Errorf("list matching workflow rules: %w", err)
	}
	return rules, nil
}

func (r *PostgresRepository) CreateRule(ctx context.Context, workspaceID string, input RuleInput) (Rule, error) {
	if err := ValidateRuleInput(input); err != nil {
		return Rule{}, err
	}
	conditionJSON, err := json.Marshal(input.Condition)
	if err != nil {
		return Rule{}, fmt.Errorf("encode workflow condition: %w", err)
	}
	configJSON, err := json.Marshal(input.ActionConfig)
	if err != nil {
		return Rule{}, fmt.Errorf("encode workflow action config: %w", err)
	}
	rule := Rule{
		WorkspaceID:  workspaceID,
		Name:         strings.TrimSpace(input.Name),
		EventName:    input.EventName,
		Schedule:     strings.TrimSpace(input.Schedule),
		Condition:    input.Condition,
		ActionType:   input.ActionType,
		ActionConfig: input.ActionConfig,
		Enabled:      input.Enabled,
	}
	err = r.db.QueryRow(ctx, `
		INSERT INTO ext_workflows.workflow_rules
			(workspace_id, name, event_name, condition, action_type, action_config, schedule, enabled)
		VALUES ($1, $2, $3, $4::jsonb, $5, $6::jsonb, $7, $8)
		RETURNING id::text, created_at, updated_at`,
		workspaceID, rule.Name, rule.EventName, string(conditionJSON), rule.ActionType, string(configJSON), rule.Schedule, rule.Enabled,
	).Scan(&rule.ID, &rule.CreatedAt, &rule.UpdatedAt)
	if err != nil {
		return Rule{}, fmt.Errorf("create workflow rule: %w", err)
	}
	return rule, nil
}

func (r *PostgresRepository) UpdateRule(ctx context.Context, workspaceID, id string, input RuleInput) (bool, error) {
	if err := ValidateRuleInput(input); err != nil {
		return false, err
	}
	conditionJSON, err := json.Marshal(input.Condition)
	if err != nil {
		return false, fmt.Errorf("encode workflow condition: %w", err)
	}
	configJSON, err := json.Marshal(input.ActionConfig)
	if err != nil {
		return false, fmt.Errorf("encode workflow action config: %w", err)
	}
	tag, err := r.db.Exec(ctx, `
		UPDATE ext_workflows.workflow_rules
		SET name = $3,
		    event_name = $4,
		    condition = $5::jsonb,
		    action_type = $6,
		    action_config = $7::jsonb,
		    schedule = $8,
		    enabled = $9,
		    updated_at = now()
		WHERE workspace_id = $1 AND id::text = $2`,
		workspaceID, id, strings.TrimSpace(input.Name), input.EventName,
		string(conditionJSON), input.ActionType, string(configJSON), strings.TrimSpace(input.Schedule), input.Enabled)
	if err != nil {
		return false, fmt.Errorf("update workflow rule: %w", err)
	}
	return tag.RowsAffected() > 0, nil
}

func (r *PostgresRepository) ToggleRule(ctx context.Context, workspaceID, id string) (bool, bool, error) {
	var enabled bool
	err := r.db.QueryRow(ctx, `
		UPDATE ext_workflows.workflow_rules
		SET enabled = NOT enabled, updated_at = now()
		WHERE workspace_id = $1 AND id::text = $2
		RETURNING enabled`, workspaceID, id).Scan(&enabled)
	if errors.Is(err, pgx.ErrNoRows) {
		return false, false, nil
	}
	if err != nil {
		return false, false, fmt.Errorf("toggle workflow rule: %w", err)
	}
	return enabled, true, nil
}

func (r *PostgresRepository) DeleteRule(ctx context.Context, workspaceID, id string) (bool, error) {
	tag, err := r.db.Exec(ctx, `
		DELETE FROM ext_workflows.workflow_rules
		WHERE workspace_id = $1 AND id::text = $2`, workspaceID, id)
	if err != nil {
		return false, fmt.Errorf("delete workflow rule: %w", err)
	}
	return tag.RowsAffected() > 0, nil
}

func (r *PostgresRepository) HasSuccessfulExecution(ctx context.Context, workspaceID, ruleID string, eventID int64) (bool, error) {
	var exists bool
	err := r.db.QueryRow(ctx, `
		SELECT EXISTS (
			SELECT 1 FROM ext_workflows.workflow_executions
			WHERE workspace_id = $1 AND rule_id::text = $2 AND event_id = $3 AND status = $4
		)`, workspaceID, ruleID, eventID, StatusSuccess).Scan(&exists)
	if err != nil {
		return false, fmt.Errorf("check workflow execution: %w", err)
	}
	return exists, nil
}

func (r *PostgresRepository) RecordExecution(ctx context.Context, execution Execution) error {
	if execution.Status != StatusSuccess && execution.Status != StatusSkipped && execution.Status != StatusError && execution.Status != StatusPending {
		return fmt.Errorf("invalid workflow execution status %q", execution.Status)
	}
	message := execution.ErrorMessage
	if len([]rune(message)) > 1000 {
		message = string([]rune(message)[:1000])
	}
	inputJSON, _ := json.Marshal(execution.InputPayload)
	outputJSON, _ := json.Marshal(execution.OutputPayload)
	if len(inputJSON) == 0 || string(inputJSON) == "null" { inputJSON = []byte("{}") }
	if len(outputJSON) == 0 || string(outputJSON) == "null" { outputJSON = []byte("{}") }
	attempt := execution.Attempt
	if attempt <= 0 { attempt = 1 }
	_, err := r.db.Exec(ctx, `
		INSERT INTO ext_workflows.workflow_executions
			(workspace_id, rule_id, event_id, event_name, status, error_message, input_payload, output_payload, attempt_count, last_attempt_at)
		VALUES ($1, $2::uuid, $3, $4, $5, $6, $7::jsonb, $8::jsonb, $9, now())
		ON CONFLICT (workspace_id, rule_id, event_id) DO UPDATE
		SET status = EXCLUDED.status,
		    error_message = EXCLUDED.error_message,
		    event_name = EXCLUDED.event_name,
		    input_payload = EXCLUDED.input_payload,
		    output_payload = EXCLUDED.output_payload,
		    attempt_count = GREATEST(ext_workflows.workflow_executions.attempt_count, EXCLUDED.attempt_count),
		    last_attempt_at = now(),
		    updated_at = now()`,
		execution.WorkspaceID, execution.RuleID, execution.EventID, execution.EventName, execution.Status, message, string(inputJSON), string(outputJSON), attempt)
	if err != nil {
		return fmt.Errorf("record workflow execution: %w", err)
	}
	return nil
}

func (r *PostgresRepository) GetExecution(ctx context.Context, workspaceID string, id int64) (Execution, error) {
	row := r.db.QueryRow(ctx, `
		SELECT e.id, e.workspace_id::text, e.rule_id::text, COALESCE(r.name, ''),
		       e.event_id, e.event_name, e.status, e.error_message,
		       COALESCE(e.input_payload, '{}'::jsonb), COALESCE(e.output_payload, '{}'::jsonb),
		       COALESCE(e.attempt_count, 1), e.created_at, e.updated_at
		FROM ext_workflows.workflow_executions e
		LEFT JOIN ext_workflows.workflow_rules r ON r.id = e.rule_id AND r.workspace_id = e.workspace_id
		WHERE e.workspace_id = $1 AND e.id = $2`, workspaceID, id)
	ex, err := scanExecution(row)
	if err != nil {
		if errors.Is(err, pgx.ErrNoRows) {
			return Execution{}, fmt.Errorf("workflow execution not found")
		}
		return Execution{}, err
	}
	return ex, nil
}

func (r *PostgresRepository) ListRecentExecutions(ctx context.Context, workspaceID string, limit int) ([]Execution, error) {
	if limit <= 0 { limit = 10 }
	rows, err := r.db.Query(ctx, `
		SELECT e.id, e.workspace_id::text, e.rule_id::text, COALESCE(r.name, ''),
		       e.event_id, e.event_name, e.status, e.error_message,
		       COALESCE(e.input_payload, '{}'::jsonb), COALESCE(e.output_payload, '{}'::jsonb),
		       COALESCE(e.attempt_count, 1), e.created_at, e.updated_at
		FROM ext_workflows.workflow_executions e
		LEFT JOIN ext_workflows.workflow_rules r ON r.id = e.rule_id AND r.workspace_id = e.workspace_id
		WHERE e.workspace_id = $1
		ORDER BY e.created_at DESC, e.id DESC
		LIMIT $2`, workspaceID, limit)
	if err != nil { return nil, fmt.Errorf("list workflow executions: %w", err) }
	defer rows.Close()
	var out []Execution
	for rows.Next() {
		ex, err := scanExecution(rows)
		if err != nil { return nil, err }
		out = append(out, ex)
	}
	if err := rows.Err(); err != nil { return nil, fmt.Errorf("list workflow executions: %w", err) }
	return out, nil
}

func (r *PostgresRepository) ListRecentExecutionsForRule(ctx context.Context, workspaceID, ruleID string, limit int) ([]Execution, error) {
	if limit <= 0 { limit = 10 }
	rows, err := r.db.Query(ctx, `
		SELECT e.id, e.workspace_id::text, e.rule_id::text, COALESCE(r.name, ''),
		       e.event_id, e.event_name, e.status, e.error_message,
		       COALESCE(e.input_payload, '{}'::jsonb), COALESCE(e.output_payload, '{}'::jsonb),
		       COALESCE(e.attempt_count, 1), e.created_at, e.updated_at
		FROM ext_workflows.workflow_executions e
		LEFT JOIN ext_workflows.workflow_rules r ON r.id = e.rule_id AND r.workspace_id = e.workspace_id
		WHERE e.workspace_id = $1 AND e.rule_id::text = $2
		ORDER BY e.created_at DESC, e.id DESC
		LIMIT $3`, workspaceID, ruleID, limit)
	if err != nil { return nil, fmt.Errorf("list workflow executions: %w", err) }
	defer rows.Close()
	var out []Execution
	for rows.Next() {
		ex, err := scanExecution(rows)
		if err != nil { return nil, err }
		out = append(out, ex)
	}
	if err := rows.Err(); err != nil { return nil, fmt.Errorf("list workflow executions: %w", err) }
	return out, nil
}

func scanExecution(row rowScanner) (Execution, error) {
	var ex Execution
	var inputRaw, outputRaw []byte
	if err := row.Scan(
		&ex.ID, &ex.WorkspaceID, &ex.RuleID, &ex.RuleName,
		&ex.EventID, &ex.EventName, &ex.Status, &ex.ErrorMessage,
		&inputRaw, &outputRaw, &ex.Attempt, &ex.CreatedAt, &ex.UpdatedAt,
	); err != nil {
		return Execution{}, fmt.Errorf("scan workflow execution: %w", err)
	}
	_ = json.Unmarshal(inputRaw, &ex.InputPayload)
	_ = json.Unmarshal(outputRaw, &ex.OutputPayload)
	if ex.InputPayload == nil { ex.InputPayload = map[string]any{} }
	if ex.OutputPayload == nil { ex.OutputPayload = map[string]any{} }
	return ex, nil
}

func scanRule(row rowScanner) (Rule, error) {
	var rule Rule
	var conditionRaw, configRaw []byte
	if err := row.Scan(
		&rule.ID, &rule.WorkspaceID, &rule.Name, &rule.EventName, &conditionRaw,
		&rule.ActionType, &configRaw, &rule.Schedule, &rule.Enabled, &rule.CreatedAt, &rule.UpdatedAt,
	); err != nil {
		return Rule{}, fmt.Errorf("scan workflow rule: %w", err)
	}
	condition, err := ParseCondition(conditionRaw)
	if err != nil {
		return Rule{}, fmt.Errorf("workflow rule %s: %w", rule.ID, err)
	}
	config, err := ParseActionConfig(configRaw, rule.ActionType)
	if err != nil {
		return Rule{}, fmt.Errorf("workflow rule %s: %w", rule.ID, err)
	}
	rule.Condition = condition
	rule.ActionConfig = config
	return rule, nil
}
