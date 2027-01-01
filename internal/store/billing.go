package store

import (
	"context"
	"encoding/json"
	"fmt"
	"time"

	"github.com/jackc/pgx/v5"
)

func scanBillingPlan(row pgx.Row) (BillingPlan, error) {
	var p BillingPlan
	var featuresRaw []byte
	err := row.Scan(&p.ID, &p.Name, &p.Slug, &p.PriceCents, &p.BillingInterval, &p.MaxUsers, &p.MaxCompanies, &p.MaxOpportunities, &featuresRaw, &p.IsActive, &p.CreatedAt)
	if err != nil {
		return BillingPlan{}, err
	}
	if len(featuresRaw) > 0 {
		_ = json.Unmarshal(featuresRaw, &p.Features)
	}
	if p.Features == nil {
		p.Features = []string{}
	}
	return p, nil
}

func (s *Store) ListBillingPlans(ctx context.Context) ([]BillingPlan, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT id::text, name, slug, price_cents, billing_interval, max_users, max_companies, max_opportunities, features, is_active, created_at
		FROM billing_plans
		WHERE is_active = true
		ORDER BY price_cents ASC`)
	if err != nil {
		return nil, fmt.Errorf("list billing plans: %w", err)
	}
	defer rows.Close()
	var out []BillingPlan
	for rows.Next() {
		p, err := scanBillingPlan(rows)
		if err != nil {
			return nil, err
		}
		out = append(out, p)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	if out == nil {
		out = []BillingPlan{}
	}
	return out, nil
}

func (s *Store) GetBillingPlan(ctx context.Context, id string) (BillingPlan, error) {
	row := s.pool.QueryRow(ctx, `
		SELECT id::text, name, slug, price_cents, billing_interval, max_users, max_companies, max_opportunities, features, is_active, created_at
		FROM billing_plans
		WHERE id = $1::uuid`, id)
	p, err := scanBillingPlan(row)
	if err != nil {
		if err == pgx.ErrNoRows {
			return BillingPlan{}, ErrNotFound
		}
		return BillingPlan{}, fmt.Errorf("get billing plan: %w", err)
	}
	return p, nil
}

func (s *Store) GetWorkspaceSubscription(ctx context.Context, workspaceID string) (WorkspaceSubscription, error) {
	row := s.pool.QueryRow(ctx, `
		SELECT ws.id::text, ws.workspace_id::text, ws.plan_id::text,
		       bp.id::text, bp.name, bp.slug, bp.price_cents, bp.billing_interval, bp.max_users, bp.max_companies, bp.max_opportunities, bp.features, bp.is_active, bp.created_at,
		       ws.status, ws.trial_ends_at, ws.current_period_start, ws.current_period_end, ws.canceled_at, COALESCE(ws.payment_provider,''), COALESCE(ws.payment_provider_subscription_id,''), ws.created_at, ws.updated_at
		FROM workspace_subscriptions ws
		JOIN billing_plans bp ON bp.id = ws.plan_id
		WHERE ws.workspace_id = $1::uuid`, workspaceID)
	var sub WorkspaceSubscription
	var plan BillingPlan
	var featuresRaw []byte
	var trialEnds, canceledAt *time.Time
	err := row.Scan(
		&sub.ID, &sub.WorkspaceID, &sub.PlanID,
		&plan.ID, &plan.Name, &plan.Slug, &plan.PriceCents, &plan.BillingInterval, &plan.MaxUsers, &plan.MaxCompanies, &plan.MaxOpportunities, &featuresRaw, &plan.IsActive, &plan.CreatedAt,
		&sub.Status, &trialEnds, &sub.CurrentPeriodStart, &sub.CurrentPeriodEnd, &canceledAt, &sub.PaymentProvider, &sub.PaymentProviderSubscriptionID, &sub.CreatedAt, &sub.UpdatedAt,
	)
	if err != nil {
		if err == pgx.ErrNoRows {
			return WorkspaceSubscription{}, ErrNotFound
		}
		return WorkspaceSubscription{}, fmt.Errorf("get workspace subscription: %w", err)
	}
	if len(featuresRaw) > 0 {
		_ = json.Unmarshal(featuresRaw, &plan.Features)
	}
	if plan.Features == nil {
		plan.Features = []string{}
	}
	sub.Plan = plan
	sub.TrialEndsAt = trialEnds
	sub.CanceledAt = canceledAt
	return sub, nil
}

func (s *Store) CreateWorkspaceSubscription(ctx context.Context, workspaceID, planID string) (string, error) {
	var id string
	err := s.pool.QueryRow(ctx, `
		INSERT INTO workspace_subscriptions (workspace_id, plan_id)
		VALUES ($1::uuid, $2::uuid)
		ON CONFLICT (workspace_id) DO UPDATE SET plan_id = EXCLUDED.plan_id, updated_at = now()
		RETURNING id::text`, workspaceID, planID).Scan(&id)
	if err != nil {
		return "", fmt.Errorf("create workspace subscription: %w", err)
	}
	return id, nil
}

func (s *Store) UpdateWorkspaceSubscription(ctx context.Context, workspaceID string, updates map[string]any) error {
	if len(updates) == 0 {
		return nil
	}
	// Build dynamic set clause
	allowed := map[string]bool{
		"plan_id": true, "status": true, "trial_ends_at": true,
		"current_period_start": true, "current_period_end": true,
		"canceled_at": true, "payment_provider": true,
		"payment_provider_subscription_id": true,
	}
	setParts := []string{}
	args := []any{}
	i := 1
	for k, v := range updates {
		if !allowed[k] {
			continue
		}
		setParts = append(setParts, fmt.Sprintf("%s = $%d", k, i))
		args = append(args, v)
		i++
	}
	if len(setParts) == 0 {
		return nil
	}
	setParts = append(setParts, "updated_at = now()")
	args = append(args, workspaceID)
	sql := "UPDATE workspace_subscriptions SET " + joinStrings(setParts, ", ") + fmt.Sprintf(" WHERE workspace_id = $%d::uuid", len(args))
	tag, err := s.pool.Exec(ctx, sql, args...)
	if err != nil {
		return fmt.Errorf("update workspace subscription: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

// UpdateWorkspaceSubscriptionByWorkspace is an alias used by billing webhooks.
func (s *Store) UpdateWorkspaceSubscriptionByWorkspace(ctx context.Context, workspaceID string, updates map[string]any) error {
	return s.UpdateWorkspaceSubscription(ctx, workspaceID, updates)
}

func joinStrings(parts []string, sep string) string {
	out := ""
	for i, p := range parts {
		if i > 0 {
			out += sep
		}
		out += p
	}
	return out
}

func (s *Store) CancelWorkspaceSubscription(ctx context.Context, workspaceID string) error {
	_, err := s.pool.Exec(ctx, `
		UPDATE workspace_subscriptions
		SET status = 'canceled', canceled_at = now(), updated_at = now()
		WHERE workspace_id = $1::uuid`, workspaceID)
	if err != nil {
		return fmt.Errorf("cancel workspace subscription: %w", err)
	}
	return nil
}

func (s *Store) RecordUsage(ctx context.Context, workspaceID, metric string, value int) error {
	_, err := s.pool.Exec(ctx, `
		INSERT INTO usage_records (workspace_id, metric, value)
		VALUES ($1::uuid, $2, $3)`, workspaceID, metric, value)
	if err != nil {
		return fmt.Errorf("record usage: %w", err)
	}
	return nil
}

func (s *Store) GetUsage(ctx context.Context, workspaceID, metric string) (int, error) {
	var v int
	err := s.pool.QueryRow(ctx, `
		SELECT COALESCE(value, 0)
		FROM usage_records
		WHERE workspace_id = $1::uuid AND metric = $2
		ORDER BY recorded_at DESC
		LIMIT 1`, workspaceID, metric).Scan(&v)
	if err != nil {
		if err == pgx.ErrNoRows {
			return 0, nil
		}
		return 0, fmt.Errorf("get usage: %w", err)
	}
	return v, nil
}

func (s *Store) CheckLimit(ctx context.Context, workspaceID, metric string) (bool, error) {
	sub, err := s.GetWorkspaceSubscription(ctx, workspaceID)
	if err != nil {
		// no subscription -> allow? default free? We'll treat as allowed false?
		if err == ErrNotFound {
			return true, nil
		}
		return false, err
	}
	var max int
	switch metric {
	case "users":
		max = sub.Plan.MaxUsers
	case "companies":
		max = sub.Plan.MaxCompanies
	case "opportunities":
		max = sub.Plan.MaxOpportunities
	default:
		return true, nil
	}
	if max < 0 {
		return true, nil
	}
	current, err := s.GetUsage(ctx, workspaceID, metric)
	if err != nil {
		return false, err
	}
	return current < max, nil
}
