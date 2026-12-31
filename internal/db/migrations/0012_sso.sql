CREATE TABLE sso_providers (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    provider_type text NOT NULL CHECK (provider_type IN ('oidc', 'saml')),
    name text NOT NULL,
    enabled boolean NOT NULL DEFAULT false,
    issuer_url text,
    client_id text,
    client_secret text,
    scopes text NOT NULL DEFAULT 'openid profile email',
    idp_entity_id text,
    idp_sso_url text,
    idp_certificate text,
    sp_entity_id text,
    auto_provision boolean NOT NULL DEFAULT true,
    default_role text NOT NULL DEFAULT 'member' CHECK (default_role IN ('admin', 'member')),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (workspace_id, provider_type, name)
);

CREATE INDEX sso_providers_workspace_idx ON sso_providers (workspace_id);

CREATE TABLE sso_identities (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider_id uuid NOT NULL REFERENCES sso_providers(id) ON DELETE CASCADE,
    external_id text NOT NULL,
    email text NOT NULL,
    name text NOT NULL DEFAULT '',
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (provider_id, external_id)
);

CREATE INDEX sso_identities_workspace_user_idx ON sso_identities (workspace_id, user_id);
CREATE INDEX sso_identities_provider_external_idx ON sso_identities (provider_id, external_id);