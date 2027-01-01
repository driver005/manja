package extensionhost_test

import (
	"context"
	"errors"
	"fmt"
	"os"
	"testing"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/driver005/manja/internal/db"
	"github.com/driver005/manja/internal/extensionhost"
	"github.com/driver005/manja/internal/store"
	"github.com/driver005/manja/pkg/extension"
)

func TestHostCustomObjectFieldPermissions(t *testing.T) {
	dsn := os.Getenv("TEST_DATABASE_URL")
	if dsn == "" {
		t.Skip("TEST_DATABASE_URL not set")
	}
	ctx := context.Background()
	pool, err := db.Open(ctx, dsn)
	if err != nil {
		t.Fatalf("open db: %v", err)
	}
	defer pool.Close()
	if err := db.Migrate(ctx, pool); err != nil {
		t.Fatalf("migrate: %v", err)
	}
	// Ensure customobjects schema exists (created by extension migrations when
	// the extension is registered; create minimal tables if missing).
	ensureCustomObjectTables(t, ctx, pool)

	st := store.New(pool)
	suffix := fmt.Sprintf("%d", time.Now().UnixNano())
	owner, err := st.CreateAccount(ctx, "Owner", "owner-"+suffix+"@example.com", "hash", "WS "+suffix)
	if err != nil {
		t.Fatalf("create owner account: %v", err)
	}
	wsID := owner.Workspace.ID
	var memberID string
	if err := pool.QueryRow(ctx, `INSERT INTO users (name, email, password_hash) VALUES ('Member', $1, 'hash') RETURNING id::text`,
		"member-"+suffix+"@example.com").Scan(&memberID); err != nil {
		t.Fatalf("insert member user: %v", err)
	}
	if _, err := pool.Exec(ctx, `INSERT INTO memberships (workspace_id, user_id, role) VALUES ($1, $2, 'member')`, wsID, memberID); err != nil {
		t.Fatalf("insert member membership: %v", err)
	}

	var objectID string
	if err := pool.QueryRow(ctx, `INSERT INTO ext_custom_objects.objects (workspace_id, name, slug) VALUES ($1, 'Ticket', 'ticket') RETURNING id::text`, wsID).Scan(&objectID); err != nil {
		t.Fatalf("insert object: %v", err)
	}
	fields := []struct {
		name, key string
		pos       int
		read, wr  []string
	}{
		{"Public", "public", 1, nil, nil},
		{"Secret", "secret", 2, []string{"admin", "owner"}, []string{"admin", "owner"}},
		{"WriteOnly", "wo", 3, []string{"admin", "owner"}, nil},
		{"ReadOnly", "ro", 4, nil, []string{"admin", "owner"}},
	}
	for _, f := range fields {
		if f.read == nil {
			f.read = []string{}
		}
		if f.wr == nil {
			f.wr = []string{}
		}
		if _, err := pool.Exec(ctx, `INSERT INTO ext_custom_objects.fields (workspace_id, object_id, name, field_key, field_type, position, read_roles, write_roles) VALUES ($1, $2, $3, $4, 'text', $5, $6, $7)`,
			wsID, objectID, f.name, f.key, f.pos, f.read, f.wr); err != nil {
			t.Fatalf("insert field %s: %v", f.key, err)
		}
	}

	host := extensionhost.NewHost(st)

	// System context (no RequestInfo) bypasses field restrictions.
	rec, err := host.CreateCustomObjectRecord(ctx, wsID, "ticket", map[string]any{
		"public": "p0", "secret": "s0", "wo": "w0", "ro": "r0",
	})
	if err != nil {
		t.Fatalf("system create: %v", err)
	}
	if len(rec.Data) != 4 {
		t.Fatalf("system create should return all 4 fields, got %#v", rec.Data)
	}

	// Member context with only UserID: role resolved via membership lookup.
	memberCtx := extension.WithRequestInfo(ctx, extension.RequestInfo{WorkspaceID: wsID, UserID: memberID})

	objs, err := host.ListCustomObjects(memberCtx, wsID)
	if err != nil || len(objs) != 1 {
		t.Fatalf("member list objects: %v (%d)", err, len(objs))
	}
	keys := map[string]bool{}
	for _, f := range objs[0].Fields {
		keys[f.Key] = true
	}
	if !keys["public"] || !keys["ro"] || keys["secret"] || keys["wo"] {
		t.Fatalf("member visible fields wrong: %#v", keys)
	}

	// Member updates public only: non-writable values must be preserved, response filtered.
	updated, err := host.UpdateCustomObjectRecord(memberCtx, wsID, "ticket", rec.ID, map[string]any{"public": "p1"})
	if err != nil {
		t.Fatalf("member update public: %v", err)
	}
	if updated.Data["public"] != "p1" || updated.Data["ro"] != "r0" {
		t.Fatalf("member response should include public and ro: %#v", updated.Data)
	}
	if _, ok := updated.Data["secret"]; ok {
		t.Fatalf("member response leaked secret: %#v", updated.Data)
	}
	if _, ok := updated.Data["wo"]; ok {
		t.Fatalf("member response leaked unreadable wo: %#v", updated.Data)
	}

	full, err := host.GetCustomObjectRecord(ctx, wsID, "ticket", rec.ID)
	if err != nil {
		t.Fatalf("system get: %v", err)
	}
	if full.Data["secret"] != "s0" || full.Data["wo"] != "w0" || full.Data["ro"] != "r0" || full.Data["public"] != "p1" {
		t.Fatalf("stored values clobbered or not updated: %#v", full.Data)
	}

	// Member cannot write non-writable known field or read-only field.
	if _, err := host.UpdateCustomObjectRecord(memberCtx, wsID, "ticket", rec.ID, map[string]any{"secret": "hack"}); !errors.Is(err, extension.ErrInvalidInput) {
		t.Fatalf("expected ErrInvalidInput writing secret, got %v", err)
	}
	if _, err := host.UpdateCustomObjectRecord(memberCtx, wsID, "ticket", rec.ID, map[string]any{"ro": "hack"}); !errors.Is(err, extension.ErrInvalidInput) {
		t.Fatalf("expected ErrInvalidInput writing ro, got %v", err)
	}
	// Member can write write-only field wo (write_roles empty), even though cannot read it.
	woUpdated, err := host.UpdateCustomObjectRecord(memberCtx, wsID, "ticket", rec.ID, map[string]any{"wo": "w1"})
	if err != nil {
		t.Fatalf("member update write-only field: %v", err)
	}
	if _, leaked := woUpdated.Data["wo"]; leaked {
		t.Fatalf("write-only field value leaked in update response: %#v", woUpdated.Data)
	}
	full, _ = host.GetCustomObjectRecord(ctx, wsID, "ticket", rec.ID)
	if full.Data["wo"] != "w1" {
		t.Fatalf("write-only update not persisted: %#v", full.Data)
	}

	// Member create with non-writable field rejected.
	if _, err := host.CreateCustomObjectRecord(memberCtx, wsID, "ticket", map[string]any{"public": "x", "secret": "y"}); !errors.Is(err, extension.ErrInvalidInput) {
		t.Fatalf("expected ErrInvalidInput on member create with secret, got %v", err)
	}

	// Owner role sees secret field and value.
	ownerCtx := extension.WithRequestInfo(ctx, extension.RequestInfo{WorkspaceID: wsID, UserID: owner.User.ID, Role: "owner"})
	ownerRec, err := host.GetCustomObjectRecord(ownerCtx, wsID, "ticket", rec.ID)
	if err != nil {
		t.Fatalf("owner get: %v", err)
	}
	if ownerRec.Data["secret"] != "s0" {
		t.Fatalf("owner should read secret value, got %#v", ownerRec.Data)
	}
}

func ensureCustomObjectTables(t *testing.T, ctx context.Context, pool *pgxpool.Pool) {
	t.Helper()
	stmts := []string{
		`CREATE SCHEMA IF NOT EXISTS ext_custom_objects`,
		`CREATE TABLE IF NOT EXISTS ext_custom_objects.objects (
			id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
			workspace_id uuid NOT NULL,
			name text NOT NULL,
			slug text NOT NULL,
			created_at timestamptz NOT NULL DEFAULT now(),
			updated_at timestamptz NOT NULL DEFAULT now(),
			UNIQUE (workspace_id, slug))`,
		`CREATE TABLE IF NOT EXISTS ext_custom_objects.fields (
			id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
			workspace_id uuid NOT NULL,
			object_id uuid NOT NULL REFERENCES ext_custom_objects.objects(id) ON DELETE CASCADE,
			name text NOT NULL,
			field_key text NOT NULL,
			field_type text NOT NULL,
			options jsonb NOT NULL DEFAULT '[]'::jsonb,
			required boolean NOT NULL DEFAULT false,
			position integer NOT NULL DEFAULT 0,
			read_roles text[] NOT NULL DEFAULT '{}'::text[],
			write_roles text[] NOT NULL DEFAULT '{}'::text[],
			UNIQUE (object_id, field_key))`,
		`CREATE TABLE IF NOT EXISTS ext_custom_objects.records (
			id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
			workspace_id uuid NOT NULL,
			object_id uuid NOT NULL REFERENCES ext_custom_objects.objects(id) ON DELETE CASCADE,
			data jsonb NOT NULL DEFAULT '{}'::jsonb,
			created_at timestamptz NOT NULL DEFAULT now(),
			updated_at timestamptz NOT NULL DEFAULT now())`,
	}
	for _, stmt := range stmts {
		if _, err := pool.Exec(ctx, stmt); err != nil {
			t.Fatalf("ensure custom object table: %v", err)
		}
	}
}
