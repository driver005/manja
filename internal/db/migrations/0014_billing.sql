CREATE TABLE billing_plans (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    name text NOT NULL,
    slug text NOT NULL UNIQUE,
    price_cents integer NOT NULL DEFAULT 0,
    billing_interval text NOT NULL DEFAULT 'monthly' CHECK (billing_interval IN ('monthly', 'yearly')),
    max_users integer NOT NULL DEFAULT 1,
    max_companies integer NOT NULL DEFAULT 100,
    max_opportunities integer NOT NULL DEFAULT 100,
    features jsonb NOT NULL DEFAULT '[]',
    is_active boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE workspace_subscriptions (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE UNIQUE,
    plan_id uuid NOT NULL REFERENCES billing_plans(id),
    status text NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'trialing', 'past_due', 'canceled', 'expired')),
    trial_ends_at timestamptz,
    current_period_start timestamptz NOT NULL DEFAULT now(),
    current_period_end timestamptz NOT NULL DEFAULT now() + interval '30 days',
    canceled_at timestamptz,
    payment_provider text,
    payment_provider_subscription_id text,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX workspace_subscriptions_workspace_idx ON workspace_subscriptions (workspace_id);

CREATE TABLE usage_records (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    metric text NOT NULL,
    value integer NOT NULL DEFAULT 0,
    recorded_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX usage_records_workspace_metric_recorded_idx ON usage_records (workspace_id, metric, recorded_at DESC);

INSERT INTO billing_plans (name, slug, price_cents, billing_interval, max_users, max_companies, max_opportunities, features, is_active) VALUES
    ('Free', 'free', 0, 'monthly', 1, 100, 100, '[]', true),
    ('Pro', 'pro', 2900, 'monthly', 10, 10000, 10000, '[]', true),
    ('Enterprise', 'enterprise', 9900, 'monthly', -1, -1, -1, '[]', true);
