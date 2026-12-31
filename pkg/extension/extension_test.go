package extension_test

import (
	"context"
	"errors"
	"html/template"
	"net/http"
	"testing"

	"github.com/driver005/manja/pkg/extension"
)

type fakeExtension struct {
	descriptor extension.Descriptor
	setup      func(*extension.Registrar, extension.Deps) error
	keep       **extension.Registrar
}

func (f fakeExtension) Descriptor() extension.Descriptor { return f.descriptor }
func (f fakeExtension) Register(reg *extension.Registrar, deps extension.Deps) error {
	if f.keep != nil {
		*f.keep = reg
	}
	if f.setup != nil {
		return f.setup(reg, deps)
	}
	return nil
}

func desc(id string, defaultEnabled bool) extension.Descriptor {
	return extension.Descriptor{ID: id, Name: id, Version: "1.0.0", Description: "test", DefaultEnabled: defaultEnabled}
}

func TestRegistryValidatesAndFreezes(t *testing.T) {
	var kept *extension.Registrar
	ext := fakeExtension{descriptor: desc("alpha", true), keep: &kept, setup: func(reg *extension.Registrar, _ extension.Deps) error {
		if err := reg.AddWidget(extension.Widget{ID: "w", Title: "Widget", Render: func(context.Context, extension.ViewContext) (template.HTML, error) {
			return "<p>ok</p>", nil
		}}); err != nil {
			return err
		}
		if err := reg.AddNavItem(extension.NavItem{ID: "nav", Label: "Alpha", Href: "/ext/alpha", Icon: "clock"}); err != nil {
			return err
		}
		if err := reg.AddRoute(extension.Route{Method: "get", Path: "/", Handler: func(http.ResponseWriter, *http.Request) {}}); err != nil {
			return err
		}
		if err := reg.HandleEvent("opportunity.created", func(context.Context, extension.Event) error { return nil }); err != nil {
			return err
		}
		return reg.HandleEvent("*", func(context.Context, extension.Event) error { return nil })
	}}
	registry, err := extension.NewRegistry([]extension.Extension{ext}, extension.Deps{})
	if err != nil {
		t.Fatalf("NewRegistry: %v", err)
	}
	if !registry.IsFrozen() {
		t.Fatal("registry should be frozen after NewRegistry")
	}
	if !registry.DefaultEnabled("alpha") || len(registry.Widgets()) != 1 || len(registry.NavItems()) != 1 || len(registry.Routes()) != 1 {
		t.Fatalf("unexpected registry content: %+v", registry.Descriptors())
	}
	if got := registry.Routes()[0].Method; got != "GET" {
		t.Fatalf("route method = %q, want GET", got)
	}
	if got := len(registry.HandlersFor("company.created")); got != 1 {
		t.Fatalf("wildcard handler count = %d, want 1", got)
	}
	if got := len(registry.HandlersFor("opportunity.created")); got != 2 {
		t.Fatalf("exact + wildcard handler count = %d, want 2", got)
	}
	if err := kept.AddNavItem(extension.NavItem{ID: "late", Label: "Late", Href: "/late"}); !errors.Is(err, extension.ErrRegistryFrozen) {
		t.Fatalf("registrar after freeze returned %v, want ErrRegistryFrozen", err)
	}
}

func TestRegistryRejectsConflicts(t *testing.T) {
	noop := func(context.Context, extension.Event) error { return nil }
	widget := extension.Widget{ID: "w", Title: "W", Render: func(context.Context, extension.ViewContext) (template.HTML, error) { return "", nil }}
	route := extension.Route{Method: "GET", Path: "/", Handler: func(http.ResponseWriter, *http.Request) {}}

	cases := []struct {
		name string
		exts []extension.Extension
	}{
		{"duplicate id", []extension.Extension{
			fakeExtension{descriptor: desc("same", true)},
			fakeExtension{descriptor: desc("same", false)},
		}},
		{"invalid id", []extension.Extension{fakeExtension{descriptor: desc("Bad_ID", true)}}},
		{"invalid version", []extension.Extension{fakeExtension{descriptor: extension.Descriptor{ID: "alpha", Name: "Alpha", Version: "v1"}}}},
		{"duplicate widget", []extension.Extension{fakeExtension{descriptor: desc("alpha", true), setup: func(reg *extension.Registrar, _ extension.Deps) error {
			if err := reg.AddWidget(widget); err != nil {
				return err
			}
			return reg.AddWidget(widget)
		}}}},
		{"duplicate route within extension", []extension.Extension{
			fakeExtension{descriptor: desc("alpha", true), setup: func(reg *extension.Registrar, _ extension.Deps) error {
				if err := reg.AddRoute(route); err != nil {
					return err
				}
				return reg.AddRoute(route)
			}},
		}},
		{"bad event name", []extension.Extension{fakeExtension{descriptor: desc("alpha", true), setup: func(reg *extension.Registrar, _ extension.Deps) error {
			return reg.HandleEvent("created", noop)
		}}}},
		{"nil handler", []extension.Extension{fakeExtension{descriptor: desc("alpha", true), setup: func(reg *extension.Registrar, _ extension.Deps) error {
			return reg.HandleEvent("task.created", nil)
		}}}},
		{"bad route path", []extension.Extension{fakeExtension{descriptor: desc("alpha", true), setup: func(reg *extension.Registrar, _ extension.Deps) error {
			return reg.AddRoute(extension.Route{Method: "GET", Path: "../escape", Handler: func(http.ResponseWriter, *http.Request) {}})
		}}}},
		{"nil extension", []extension.Extension{nil}},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			if _, err := extension.NewRegistry(tc.exts, extension.Deps{}); !errors.Is(err, extension.ErrInvalid) {
				t.Fatalf("NewRegistry error = %v, want ErrInvalid", err)
			}
		})
	}
}

func TestRegistryAcceptsPlatformContributions(t *testing.T) {
	var kept *extension.Registrar
	ext := fakeExtension{descriptor: desc("platform", true), keep: &kept, setup: func(reg *extension.Registrar, _ extension.Deps) error {
		if err := reg.AddMigration("001_init", "CREATE TABLE t (id int)"); err != nil {
			return err
		}
		if err := reg.AddJob("deliver", func(context.Context, extension.Job) error { return nil }); err != nil {
			return err
		}
		return reg.AddPublicRoute(extension.PublicRoute{
			Method: "post", Path: "/hook", Handler: func(http.ResponseWriter, *http.Request) {},
		})
	}}
	registry, err := extension.NewRegistry([]extension.Extension{ext}, extension.Deps{})
	if err != nil {
		t.Fatalf("NewRegistry: %v", err)
	}
	if got := len(registry.Migrations()); got != 1 || registry.Migrations()[0].ExtensionID != "platform" {
		t.Fatalf("migrations = %+v", registry.Migrations())
	}
	if got := len(registry.Jobs()); got != 1 {
		t.Fatalf("jobs = %+v", registry.Jobs())
	}
	if _, ok := registry.JobHandler("platform", "deliver"); !ok {
		t.Fatal("job handler not indexed")
	}
	if got := registry.PublicRoutes(); len(got) != 1 || got[0].Method != "POST" {
		t.Fatalf("public routes = %+v", got)
	}
	if got := extension.SchemaName("saved-views"); got != "ext_saved_views" {
		t.Fatalf("schema name = %q", got)
	}
	if err := kept.AddJob("late", func(context.Context, extension.Job) error { return nil }); !errors.Is(err, extension.ErrRegistryFrozen) {
		t.Fatalf("AddJob after freeze = %v", err)
	}
}

func TestRegistryRejectsInvalidPlatformContributions(t *testing.T) {
	noopJob := func(context.Context, extension.Job) error { return nil }
	cases := []struct {
		name  string
		setup func(*extension.Registrar) error
	}{
		{"empty migration", func(reg *extension.Registrar) error { return reg.AddMigration("001_init", " ") }},
		{"bad migration name", func(reg *extension.Registrar) error { return reg.AddMigration("../bad", "select 1") }},
		{"duplicate migration", func(reg *extension.Registrar) error {
			if err := reg.AddMigration("001_init", "select 1"); err != nil {
				return err
			}
			return reg.AddMigration("001_init", "select 2")
		}},
		{"nil job handler", func(reg *extension.Registrar) error { return reg.AddJob("deliver", nil) }},
		{"duplicate job", func(reg *extension.Registrar) error {
			if err := reg.AddJob("deliver", noopJob); err != nil {
				return err
			}
			return reg.AddJob("deliver", noopJob)
		}},
		{"public route conflicts with app route", func(reg *extension.Registrar) error {
			if err := reg.AddRoute(extension.Route{Method: "GET", Path: "/same", Handler: func(http.ResponseWriter, *http.Request) {}}); err != nil {
				return err
			}
			return reg.AddPublicRoute(extension.PublicRoute{Method: "GET", Path: "/same", Handler: func(http.ResponseWriter, *http.Request) {}})
		}},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			ext := fakeExtension{descriptor: desc("alpha", true), setup: func(reg *extension.Registrar, _ extension.Deps) error { return tc.setup(reg) }}
			if _, err := extension.NewRegistry([]extension.Extension{ext}, extension.Deps{}); !errors.Is(err, extension.ErrInvalid) {
				t.Fatalf("NewRegistry error = %v, want ErrInvalid", err)
			}
		})
	}
}

func TestRequestInfoContext(t *testing.T) {
	info := extension.RequestInfo{WorkspaceID: "ws-1", UserID: "u-1", CSRFToken: "token"}
	ctx := extension.WithRequestInfo(context.Background(), info)
	got, ok := extension.RequestInfoFromContext(ctx)
	if !ok || got != info {
		t.Fatalf("RequestInfoFromContext = %+v, %v", got, ok)
	}
	if _, ok := extension.RequestInfoFromContext(context.Background()); ok {
		t.Fatal("empty context should not contain request info")
	}
}
