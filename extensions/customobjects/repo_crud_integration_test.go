package customobjects

import (
	"context"
	"errors"
	"os"
	"testing"

	"github.com/jackc/pgx/v5/pgxpool"
)

func TestPostgresRepositoryExtendedCRUD(t *testing.T) {
	databaseURL := os.Getenv("TEST_DATABASE_URL")
	if databaseURL == "" {
		t.Skip("TEST_DATABASE_URL not set")
	}
	ctx := context.Background()
	pool, err := pgxpool.New(ctx, databaseURL)
	if err != nil {
		t.Fatalf("connect database: %v", err)
	}
	defer pool.Close()

	wsID := randomUUID(t)
	otherWS := randomUUID(t)
	repo := newPostgresRepository(poolStorage{pool: pool})
	t.Cleanup(func() {
		_, _ = pool.Exec(context.Background(), `DELETE FROM ext_custom_objects.objects WHERE workspace_id = $1`, wsID)
	})

	obj, err := repo.CreateObject(ctx, wsID, "Projects", "projects-ext-test")
	if err != nil {
		t.Fatalf("CreateObject: %v", err)
	}
	if _, err := repo.CreateObject(ctx, otherWS, "Other", "projects-ext-test"); err != nil {
		t.Fatalf("other workspace same slug CreateObject: %v", err)
	}
	otherObjs, err := repo.ListObjects(ctx, otherWS)
	if err == nil && len(otherObjs) > 0 {
		t.Cleanup(func() {
			_, _ = pool.Exec(context.Background(), `DELETE FROM ext_custom_objects.objects WHERE workspace_id = $1`, otherWS)
		})
	}

	updatedObj, err := repo.UpdateObject(ctx, wsID, obj.ID, "Projects Renamed", "projects-renamed")
	if err != nil || updatedObj.Name != "Projects Renamed" || updatedObj.Slug != "projects-renamed" {
		t.Fatalf("UpdateObject = %+v, %v", updatedObj, err)
	}
	obj2, err := repo.CreateObject(ctx, wsID, "Second", "second-ext-test")
	if err != nil {
		t.Fatalf("CreateObject second: %v", err)
	}
	if _, err := repo.UpdateObject(ctx, wsID, obj2.ID, "DupOther", "projects-renamed"); !errors.Is(err, ErrDuplicate) {
		t.Fatalf("expected ErrDuplicate on duplicate slug, got %v", err)
	}

	f1, err := repo.CreateField(ctx, wsID, obj.ID, fieldInput{Name: "Alpha", FieldKey: "alpha", Type: "text"})
	if err != nil {
		t.Fatalf("CreateField f1: %v", err)
	}
	f2, err := repo.CreateField(ctx, wsID, obj.ID, fieldInput{Name: "Beta", FieldKey: "beta", Type: "text", ReadRoles: []string{"admin"}, WriteRoles: []string{"admin"}})
	if err != nil {
		t.Fatalf("CreateField f2: %v", err)
	}
	upField, err := repo.UpdateField(ctx, wsID, obj.ID, f1.ID, fieldInput{
		Name: "Alpha2", Options: []string{}, Required: true,
		ReadRoles: []string{"owner"}, WriteRoles: []string{"owner", "admin"},
	})
	if err != nil || upField.Name != "Alpha2" || !upField.Required || len(upField.ReadRoles) != 1 || upField.ReadRoles[0] != "owner" {
		t.Fatalf("UpdateField = %+v, %v", upField, err)
	}
	// Cross-workspace UpdateField must not touch row.
	if _, err := repo.UpdateField(ctx, otherWS, obj.ID, f1.ID, fieldInput{Name: "Hacked"}); !errors.Is(err, ErrNotFound) {
		t.Fatalf("cross-workspace UpdateField err = %v, want ErrNotFound", err)
	}

	// Move f2 above f1.
	if err := repo.MoveField(ctx, wsID, obj.ID, f2.ID, "up"); err != nil {
		t.Fatalf("MoveField up: %v", err)
	}
	fields, err := repo.ListFields(ctx, wsID, obj.ID)
	if err != nil || len(fields) != 2 || fields[0].ID != f2.ID || fields[1].ID != f1.ID {
		t.Fatalf("field order after move = %+v, %v", fields, err)
	}

	rec, err := repo.CreateRecord(ctx, wsID, obj.ID, map[string]any{"alpha": "one", "beta": "two"})
	if err != nil {
		t.Fatalf("CreateRecord: %v", err)
	}
	got, err := repo.GetRecord(ctx, wsID, obj.ID, rec.ID)
	if err != nil || got.Data["alpha"] != "one" {
		t.Fatalf("GetRecord = %+v, %v", got, err)
	}
	merged := map[string]any{"alpha": "changed", "beta": got.Data["beta"]}
	updatedRec, err := repo.UpdateRecord(ctx, wsID, obj.ID, rec.ID, merged)
	if err != nil || updatedRec.Data["alpha"] != "changed" || updatedRec.Data["beta"] != "two" {
		t.Fatalf("UpdateRecord = %+v, %v", updatedRec, err)
	}
	if _, err := repo.UpdateRecord(ctx, otherWS, obj.ID, rec.ID, map[string]any{"alpha": "x"}); !errors.Is(err, ErrNotFound) {
		t.Fatalf("cross-workspace UpdateRecord err = %v, want ErrNotFound", err)
	}
}
