CREATE TABLE workspace_invitations (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    email text NOT NULL,
    role text NOT NULL CHECK (role IN ('admin', 'member')),
    token_hash text NOT NULL UNIQUE,
    invited_by uuid REFERENCES users(id) ON DELETE SET NULL,
    expires_at timestamptz NOT NULL,
    accepted_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX workspace_invitations_workspace_idx ON workspace_invitations (workspace_id, created_at DESC);
CREATE INDEX workspace_invitations_email_idx ON workspace_invitations (lower(email));

CREATE UNIQUE INDEX workspace_invitations_pending_unique
    ON workspace_invitations (workspace_id, lower(email))
    WHERE accepted_at IS NULL;

ALTER TABLE memberships ADD COLUMN updated_at timestamptz NOT NULL DEFAULT now();
