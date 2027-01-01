package main

import (
	"context"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"log/slog"
	"net/http"
	"os"
	"os/signal"
	"syscall"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/driver005/manja/extensions/aiassist"
	"github.com/driver005/manja/extensions/apitokens"
	"github.com/driver005/manja/extensions/customobjects"
	"github.com/driver005/manja/extensions/savedviews"
	"github.com/driver005/manja/extensions/staledeals"
	"github.com/driver005/manja/extensions/webhooks"
	"github.com/driver005/manja/extensions/wonkickoff"
	"github.com/driver005/manja/extensions/workflows"
	"github.com/driver005/manja/internal/auth"
	"github.com/driver005/manja/internal/config"
	"github.com/driver005/manja/internal/db"
	"github.com/driver005/manja/internal/extensionhost"
	"github.com/driver005/manja/internal/seed"
	"github.com/driver005/manja/internal/store"
	syncpkg "github.com/driver005/manja/internal/sync"
	"github.com/driver005/manja/internal/web"
	"github.com/driver005/manja/pkg/extension"
)

func main() {
	os.Exit(run())
}

func run() int {
	logger := slog.New(slog.NewTextHandler(os.Stdout, &slog.HandlerOptions{Level: slog.LevelInfo}))
	slog.SetDefault(logger)
	cfg := config.Load()

	command := "serve"
	if len(os.Args) > 1 {
		command = os.Args[1]
	}

	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()

	switch command {
	case "serve":
		return serve(ctx, cfg, os.Args[2:], logger)
	case "migrate":
		pool, err := openWithRetry(ctx, cfg.DatabaseURL)
		if err != nil {
			logger.Error("database unavailable", "error", err)
			return 1
		}
		defer pool.Close()
		if err := db.Migrate(ctx, pool); err != nil {
			logger.Error("migration failed", "error", err)
			return 1
		}
		st := store.New(pool)
		registry, err := buildRegistry(st, cfg.SecretKey)
		if err != nil {
			logger.Error("register extensions", "error", err)
			return 1
		}
		if err := extensionhost.Migrate(ctx, pool, registry); err != nil {
			logger.Error("extension migration failed", "error", err)
			return 1
		}
		logger.Info("migrations applied")
		return 0
	case "seed-demo":
		pool, err := openWithRetry(ctx, cfg.DatabaseURL)
		if err != nil {
			logger.Error("database unavailable", "error", err)
			return 1
		}
		defer pool.Close()
		if err := db.Migrate(ctx, pool); err != nil {
			logger.Error("migration failed", "error", err)
			return 1
		}
		created, err := seedDemo(ctx, pool, logger)
		if err != nil {
			logger.Error("demo seed failed", "error", err)
			return 1
		}
		if created {
			logger.Info("demo workspace created", "email", seed.DemoEmail, "password", seed.DemoPassword)
		} else {
			logger.Info("demo workspace already exists", "email", seed.DemoEmail)
		}
		return 0
	case "version":
		fmt.Println("Manja CRM")
		return 0
	default:
		fmt.Fprintf(os.Stderr, "usage: manja [serve|migrate|seed-demo|version]\n")
		return 2
	}
}

func serve(ctx context.Context, cfg config.Config, args []string, logger *slog.Logger) int {
	flags := flag.NewFlagSet("serve", flag.ContinueOnError)
	addr := flags.String("addr", cfg.Addr, "HTTP listen address")
	seedFlag := flags.Bool("seed-demo", cfg.SeedDemo, "create the demo workspace if missing")
	if err := flags.Parse(args); err != nil {
		return 2
	}

	pool, err := openWithRetry(ctx, cfg.DatabaseURL)
	if err != nil {
		logger.Error("database unavailable", "error", err)
		return 1
	}
	defer pool.Close()

	if err := db.Migrate(ctx, pool); err != nil {
		logger.Error("migration failed", "error", err)
		return 1
	}
	if *seedFlag {
		created, err := seedDemo(ctx, pool, logger)
		if err != nil {
			logger.Error("demo seed failed", "error", err)
			return 1
		}
		if created {
			logger.Info("demo workspace created", "email", seed.DemoEmail)
		}
	}

	st := store.New(pool)
	registry, err := buildRegistry(st, cfg.SecretKey)
	if err != nil {
		logger.Error("register extensions", "error", err)
		return 1
	}
	if err := extensionhost.Migrate(ctx, pool, registry); err != nil {
		logger.Error("extension migration failed", "error", err)
		return 1
	}
	var mailer web.Mailer
	if cfg.SMTPHost != "" {
		mailer = syncpkg.NewSMTPClient(syncpkg.SMTPConfig{Host: cfg.SMTPHost, Port: cfg.SMTPPort, Username: cfg.SMTPUsername, Password: cfg.SMTPPassword, UseTLS: cfg.SMTPUseTLS, StartTLS: cfg.SMTPStartTLS, From: cfg.SMTPFrom})
	}
	var stripeCfg *web.StripeConfig
	if cfg.StripeSecretKey != "" {
		stripeCfg = &web.StripeConfig{SecretKey: cfg.StripeSecretKey, WebhookSecret: cfg.StripeWebhookSecret, APIBaseURL: cfg.StripeAPIBaseURL, SuccessURL: cfg.StripeCheckoutSuccessURL, CancelURL: cfg.StripeCheckoutCancelURL}
	}
	handler, err := web.New(st, web.Options{
		AppName:      cfg.AppName,
		CookieSecure: cfg.CookieSecure,
		SessionTTL:   cfg.SessionTTL,
		Extensions:   registry,
		Mailer:       mailer,
		BaseURL:      cfg.BaseURL,
		Stripe:       stripeCfg,
	})
	if err != nil {
		logger.Error("build server", "error", err)
		return 1
	}

	server := &http.Server{
		Addr:              *addr,
		Handler:           handler.Handler(),
		ReadHeaderTimeout: 5 * time.Second,
		ReadTimeout:       15 * time.Second,
		WriteTimeout:      30 * time.Second,
		IdleTimeout:       60 * time.Second,
	}

	go cleanupSessions(ctx, st, logger)
	dispatcher := extensionhost.NewDispatcher(st, registry, logger)
	go dispatcher.Run(ctx)
	jobDispatcher := extensionhost.NewJobDispatcher(st, registry, logger)
	go jobDispatcher.Run(ctx)
	go bootstrapWorkflowSchedulers(ctx, st, logger)

	errCh := make(chan error, 1)
	go func() {
		logger.Info("Manja CRM listening", "addr", *addr)
		if err := server.ListenAndServe(); err != nil && !errors.Is(err, http.ErrServerClosed) {
			errCh <- err
		}
		close(errCh)
	}()

	select {
	case err := <-errCh:
		if err != nil {
			logger.Error("server failed", "error", err)
			return 1
		}
	case <-ctx.Done():
		shutdownCtx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
		defer cancel()
		if err := server.Shutdown(shutdownCtx); err != nil {
			logger.Error("graceful shutdown failed", "error", err)
			return 1
		}
		logger.Info("server stopped")
	}
	return 0
}

// buildRegistry composes the compiled extensions linked into this binary.
func buildRegistry(st *store.Store, secretKey string) (*extension.Registry, error) {
	extHost := extensionhost.NewHost(st)
	extHost.SetSecretKey(secretKey)
	return extension.NewRegistry([]extension.Extension{
		aiassist.New(),
		apitokens.New(),
		customobjects.New(),
		savedviews.New(),
		staledeals.New(),
		webhooks.New(),
		wonkickoff.New(),
		workflows.New(),
	}, extHost.Deps())
}

func openWithRetry(ctx context.Context, databaseURL string) (*pgxpool.Pool, error) {
	var lastErr error
	for attempt := 0; attempt < 15; attempt++ {
		pool, err := db.Open(ctx, databaseURL)
		if err == nil {
			return pool, nil
		}
		lastErr = err
		select {
		case <-ctx.Done():
			return nil, ctx.Err()
		case <-time.After(time.Second):
		}
	}
	return nil, fmt.Errorf("after retries: %w", lastErr)
}

func seedDemo(ctx context.Context, pool *pgxpool.Pool, logger *slog.Logger) (bool, error) {
	hash, err := auth.HashPassword(seed.DemoPassword)
	if err != nil {
		return false, err
	}
	return seed.Demo(ctx, pool, store.New(pool), hash)
}

func bootstrapWorkflowSchedulers(ctx context.Context, st *store.Store, logger *slog.Logger) {
	ids, err := st.ListWorkspaceIDs(ctx)
	if err != nil {
		logger.Warn("bootstrap workflow schedulers: list workspaces", "error", err)
		return
	}
	now := time.Now().UTC().Truncate(time.Minute)
	payload, _ := json.Marshal(map[string]any{"scheduled_for": now})
	startedAt := time.Now().UnixNano()
	for _, id := range ids {
		// Unique bootstrap key runs one immediate (idempotent) tick on startup
		// so missed minutes are backfilled and a dead chain is revived; its
		// self-enqueue for the next minute uses the standard dedupe key.
		key := fmt.Sprintf("workflows:scheduler:bootstrap:%s:%d", id, startedAt)
		err := st.EnqueueExtensionJob(ctx, "workflows", id, "workflows_scheduler", payload, now, key)
		if err != nil {
			logger.Warn("bootstrap workflow scheduler enqueue failed", "workspace_id", id, "error", err)
		}
	}
	if len(ids) > 0 {
		logger.Info("bootstrapped workflow schedulers", "workspaces", len(ids))
	}
}

func cleanupSessions(ctx context.Context, st *store.Store, logger *slog.Logger) {
	ticker := time.NewTicker(30 * time.Minute)
	defer ticker.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
			if err := st.DeleteExpiredSessions(ctx); err != nil && !errors.Is(err, context.Canceled) {
				logger.Warn("session cleanup failed", "error", err)
			}
		}
	}
}
