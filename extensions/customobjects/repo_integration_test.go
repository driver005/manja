package customobjects

import (
	"context"
	"crypto/rand"
	"errors"
	"fmt"
	"os"
	"testing"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
	"github.com/jackc/pgx/v5/pgxpool"
)

type poolStorage struct {
	pool *pgxpool.Pool
}

func (s poolStorage) Exec(ctx context.Context, sql string, args ...any) (pgconn.CommandTag, error) {
	return s.pool.Exec(ctx, sql, args...)
}

func (s poolStorage) Query(ctx context.Context, sql string, args ...any) (pgx.Rows, error) {
	return s.pool.Query(ctx, sql, args...)
}

func (s poolStorage) QueryRow(ctx context.Context, sql string, args ...any) pgx.Row {
	return s.pool.QueryRow(ctx, sql, args...)
}

func randomUUID(t *testing.T) string {
	t.Helper()
	var b [16]byte
	if _, err := rand.Read(b[:]); err != nil {
		t.Fatalf("random uuid: %v", err)
	}
	b[6] = (b[6] & 0x0f) | 0x40
	b[8] = (b[8] & 0x3f) | 0x80
	return fmt.Sprintf("%x-%x-%x-%x-%x", b[0:4], b[4:6], b[6:8], b[8:10], b[10:16])
}

func TestPostgresRepositoryIntegration(t *testing.T) {
	databaseURL := os.Getenv("TEST_DATABASE_URL")
	if databaseURL == "" {
		t.Skip("TEST_DATABASE_URL not set; skipping PostgreSQL integration test")
	}
	ctx := context.Background()
	pool, err := pgxpool.New(ctx, databaseURL)
	if err != nil {
		t.Fatalf("connect database: %v", err)
	}
	defer pool.Close()
	if err := pool.Ping(ctx); err != nil {
		t.Fatalf("ping database: %v", err)
	}

	tx, err := pool.Begin(ctx)
	if err != nil {
		t.Fatalf("begin migration: %v", err)
	}
	if _, err := tx.Exec(ctx, `CREATE SCHEMA IF NOT EXISTS ext_custom_objects`); err != nil {
		_ = tx.Rollback(ctx)
		t.Fatalf("create schema: %v", err)
	}
	if _, err := tx.Exec(ctx, `SET LOCAL search_path TO ext_custom_objects`); err != nil {
		_ = tx.Rollback(ctx)
		t.Fatalf("set search_path: %v", err)
	}
	if _, err := tx.Exec(ctx, migrationSQL, pgx.QueryExecModeSimpleProtocol); err != nil {
		_ = tx.Rollback(ctx)
		t.Fatalf("apply migration: %v", err)
	}
	if _, err := tx.Exec(ctx, fieldPermissionsMigration, pgx.QueryExecModeSimpleProtocol); err != nil {
		_ = tx.Rollback(ctx)
		t.Fatalf("apply field permissions migration: %v", err)
	}
	if err := tx.Commit(ctx); err != nil {
		t.Fatalf("commit migration: %v", err)
	}

	workspaceID := randomUUID(t)
	otherWorkspace := randomUUID(t)
	repo := newPostgresRepository(poolStorage{pool: pool})
	t.Cleanup(func() {
		_, _ = pool.Exec(context.Background(), `DELETE FROM ext_custom_objects.objects WHERE workspace_id = $1`, workspaceID)
	})

	object, err := repo.CreateObject(ctx, workspaceID, "Tickets", "tickets")
	if err != nil {
		t.Fatalf("CreateObject: %v", err)
	}
	if object.ID == "" || object.WorkspaceID != workspaceID || object.Slug != "tickets" {
		t.Fatalf("unexpected object: %+v", object)
	}
	if _, err := repo.CreateObject(ctx, workspaceID, "Duplicate", "tickets"); !errors.Is(err, ErrDuplicate) {
		t.Fatalf("duplicate slug error = %v, want ErrDuplicate", err)
	}
	objects, err := repo.ListObjects(ctx, workspaceID)
	if err != nil || len(objects) != 1 || objects[0].RecordCount != 0 {
		t.Fatalf("ListObjects = %+v, %v", objects, err)
	}
	if otherObjects, err := repo.ListObjects(ctx, otherWorkspace); err != nil || len(otherObjects) != 0 {
		t.Fatalf("other workspace ListObjects = %+v, %v", otherObjects, err)
	}
	if _, err := repo.GetObject(ctx, otherWorkspace, object.ID); !errors.Is(err, ErrNotFound) {
		t.Fatalf("cross-workspace GetObject error = %v, want ErrNotFound", err)
	}
	if _, err := repo.GetObject(ctx, workspaceID, "not-a-uuid"); !errors.Is(err, ErrNotFound) {
		t.Fatalf("invalid id GetObject error = %v, want ErrNotFound", err)
	}

	statusField, err := repo.CreateField(ctx, workspaceID, object.ID, fieldInput{
		Name: "Status", FieldKey: "status", Type: "select",
		Options: []string{"Open", "Done"}, Required: true,
	})
	if err != nil {
		t.Fatalf("CreateField: %v", err)
	}
	if statusField.Position != 0 || len(statusField.Options) != 2 {
		t.Fatalf("unexpected field: %+v", statusField)
	}
	noteField, err := repo.CreateField(ctx, workspaceID, object.ID, fieldInput{
		Name: "Note", FieldKey: "note", Type: "text",
	})
	if err != nil || noteField.Position != 1 {
		t.Fatalf("second CreateField = %+v, %v", noteField, err)
	}
	if _, err := repo.CreateField(ctx, workspaceID, object.ID, fieldInput{
		Name: "Other status", FieldKey: "status", Type: "text",
	}); !errors.Is(err, ErrDuplicate) {
		t.Fatalf("duplicate field error = %v, want ErrDuplicate", err)
	}
	if _, err := repo.CreateField(ctx, otherWorkspace, object.ID, fieldInput{
		Name: "Hidden", FieldKey: "hidden", Type: "text",
	}); !errors.Is(err, ErrNotFound) {
		t.Fatalf("cross-workspace CreateField error = %v, want ErrNotFound", err)
	}
	fields, err := repo.ListFields(ctx, workspaceID, object.ID)
	if err != nil || len(fields) != 2 || fields[0].FieldKey != "status" || fields[1].FieldKey != "note" {
		t.Fatalf("ListFields = %+v, %v", fields, err)
	}
	if _, err := repo.ListFields(ctx, otherWorkspace, object.ID); !errors.Is(err, ErrNotFound) {
		t.Fatalf("cross-workspace ListFields error = %v, want ErrNotFound", err)
	}

	record, err := repo.CreateRecord(ctx, workspaceID, object.ID, map[string]any{
		"status": "Open", "note": "Printer broken",
	})
	if err != nil {
		t.Fatalf("CreateRecord: %v", err)
	}
	if record.Data["status"] != "Open" || record.Data["note"] != "Printer broken" {
		t.Fatalf("unexpected record data: %+v", record.Data)
	}
	if _, err := repo.CreateRecord(ctx, otherWorkspace, object.ID, map[string]any{}); !errors.Is(err, ErrNotFound) {
		t.Fatalf("cross-workspace CreateRecord error = %v, want ErrNotFound", err)
	}
	records, err := repo.ListRecords(ctx, workspaceID, object.ID)
	if err != nil || len(records) != 1 || records[0].ID != record.ID {
		t.Fatalf("ListRecords = %+v, %v", records, err)
	}
	if _, err := repo.ListRecords(ctx, otherWorkspace, object.ID); !errors.Is(err, ErrNotFound) {
		t.Fatalf("cross-workspace ListRecords error = %v, want ErrNotFound", err)
	}
	objects, err = repo.ListObjects(ctx, workspaceID)
	if err != nil || len(objects) != 1 || objects[0].RecordCount != 1 {
		t.Fatalf("record count = %+v, %v", objects, err)
	}

	otherObject, err := repo.CreateObject(ctx, workspaceID, "Other", "other")
	if err != nil {
		t.Fatalf("create second object: %v", err)
	}
	if err := repo.DeleteRecord(ctx, workspaceID, otherObject.ID, record.ID); !errors.Is(err, ErrNotFound) {
		t.Fatalf("wrong-object DeleteRecord error = %v, want ErrNotFound", err)
	}
	if err := repo.DeleteRecord(ctx, otherWorkspace, object.ID, record.ID); !errors.Is(err, ErrNotFound) {
		t.Fatalf("cross-workspace DeleteRecord error = %v, want ErrNotFound", err)
	}
	if err := repo.DeleteRecord(ctx, workspaceID, object.ID, record.ID); err != nil {
		t.Fatalf("DeleteRecord: %v", err)
	}
	if err := repo.DeleteRecord(ctx, workspaceID, object.ID, record.ID); !errors.Is(err, ErrNotFound) {
		t.Fatalf("second DeleteRecord error = %v, want ErrNotFound", err)
	}

	if err := repo.DeleteField(ctx, workspaceID, otherObject.ID, noteField.ID); !errors.Is(err, ErrNotFound) {
		t.Fatalf("wrong-object DeleteField error = %v, want ErrNotFound", err)
	}
	if err := repo.DeleteField(ctx, workspaceID, object.ID, noteField.ID); err != nil {
		t.Fatalf("DeleteField: %v", err)
	}
	if err := repo.DeleteObject(ctx, otherWorkspace, object.ID); !errors.Is(err, ErrNotFound) {
		t.Fatalf("cross-workspace DeleteObject error = %v, want ErrNotFound", err)
	}
	if err := repo.DeleteObject(ctx, workspaceID, object.ID); err != nil {
		t.Fatalf("DeleteObject: %v", err)
	}
	if _, err := repo.GetObject(ctx, workspaceID, object.ID); !errors.Is(err, ErrNotFound) {
		t.Fatalf("GetObject after delete error = %v, want ErrNotFound", err)
	}
	var remaining int
	if err := pool.QueryRow(ctx, `
		SELECT (SELECT COUNT(*) FROM ext_custom_objects.fields WHERE workspace_id = $1) +
		       (SELECT COUNT(*) FROM ext_custom_objects.records WHERE workspace_id = $1)`,
		workspaceID).Scan(&remaining); err != nil {
		t.Fatalf("count remaining rows: %v", err)
	}
	if remaining != 0 {
		t.Fatalf("cascade left %d field/record rows", remaining)
	}
	if err := repo.DeleteObject(ctx, workspaceID, otherObject.ID); err != nil {
		t.Fatalf("cleanup second object: %v", err)
	}
}
