-- Encrypted, write-only per-workspace extension secrets.
CREATE TABLE extension_secrets (
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    extension_id text NOT NULL,
    key text NOT NULL,
    nonce bytea NOT NULL,
    ciphertext bytea NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, extension_id, key)
);
