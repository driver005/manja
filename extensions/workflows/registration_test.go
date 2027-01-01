package workflows

import (
	"context"
	"strings"
	"testing"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"

	"github.com/driver005/manja/pkg/extension"
)

type noopStorage struct{}

func (noopStorage) Exec(context.Context, string, ...any) (pgconn.CommandTag, error) {
	return pgconn.CommandTag{}, nil
}

func (noopStorage) Query(context.Context, string, ...any) (pgx.Rows, error) {
	return nil, nil
}

func (noopStorage) QueryRow(context.Context, string, ...any) pgx.Row {
	return nil
}

func TestRegistrationContract(t *testing.T) {
	registry, err := extension.NewRegistry(
		[]extension.Extension{New()},
		extension.Deps{Storage: noopStorage{}, Records: &fakeRecords{}},
	)
	if err != nil {
		t.Fatalf("NewRegistry() error: %v", err)
	}
	descriptor, ok := registry.Descriptor("workflows")
	if !ok {
		t.Fatal("workflows descriptor missing")
	}
	if descriptor.Name != "Workflows" || descriptor.Version != "1.0.0" || descriptor.DefaultEnabled {
		t.Fatalf("descriptor = %+v", descriptor)
	}
	nav := registry.NavItems()
	if len(nav) != 1 || nav[0].Label != "Workflows" || nav[0].Href != "/ext/workflows" || nav[0].Icon != "sparkle" {
		t.Fatalf("nav items = %+v", nav)
	}
	routes := registry.Routes()
	wantRoutes := map[string]bool{
		"GET /":               true,
		"GET /edit/{id}":      true,
		"POST /create":        true,
		"POST /update":        true,
		"POST /toggle":        true,
		"POST /delete":        true,
		"POST /executions/{id}/replay": true,
	}
	if len(routes) != len(wantRoutes) {
		t.Fatalf("routes = %+v", routes)
	}
	for _, route := range routes {
		key := route.Method + " " + route.Path
		if !wantRoutes[key] || route.ExtensionID != "workflows" || route.Handler == nil {
			t.Fatalf("unexpected route %+v", route)
		}
	}
	migrations := registry.Migrations()
	if len(migrations) != 4 || migrations[0].Name != "initial_schema" || migrations[1].Name != "002_allow_add_note_and_task" || migrations[2].Name != "003_scheduled_rules" || migrations[3].Name != "004_advanced_actions_and_run_logs" {
		t.Fatalf("migrations = %+v", migrations)
	}
	for _, table := range []string{"workflow_rules", "workflow_executions"} {
		if !strings.Contains(migrations[0].SQL, table) {
			t.Fatalf("migration missing table %s", table)
		}
	}
	if !strings.Contains(migrations[1].SQL, "add_note_and_task") {
		t.Fatalf("second migration missing combined action: %+v", migrations[1])
	}
	for _, want := range []string{"schedule", "scheduled_reminder", "scheduled_report", "scheduled_cleanup"} {
		if !strings.Contains(migrations[2].SQL, want) {
			t.Fatalf("third migration missing %q: %+v", want, migrations[2])
		}
	}
	for _, want := range []string{"webhook", "transform", "input_payload", "output_payload", "attempt_count"} {
		if !strings.Contains(migrations[3].SQL, want) {
			t.Fatalf("fourth migration missing %q: %+v", want, migrations[3])
		}
	}
	handlers := registry.HandlersFor("opportunity.created")
	if len(handlers) != 1 || handlers[0].ExtensionID != "workflows" || handlers[0].Handler == nil {
		t.Fatalf("wildcard handlers = %+v", handlers)
	}
}

func TestRegistrationRequiresServices(t *testing.T) {
	if _, err := extension.NewRegistry([]extension.Extension{New()}, extension.Deps{Records: &fakeRecords{}}); err == nil {
		t.Fatal("registration without storage succeeded")
	}
	if _, err := extension.NewRegistry([]extension.Extension{New()}, extension.Deps{Storage: noopStorage{}}); err == nil {
		t.Fatal("registration without records succeeded")
	}
}
