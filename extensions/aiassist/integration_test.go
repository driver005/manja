package aiassist

import (
	"context"
	"os"
	"testing"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/driver005/manja/internal/extensionhost"
	"github.com/driver005/manja/pkg/extension"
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

func TestPostgresMigrationAndReplyUniqueness(t *testing.T) {
	dsn := os.Getenv("TEST_DATABASE_URL")
	if dsn == "" {
		t.Skip("TEST_DATABASE_URL is not set")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	pool, err := pgxpool.New(ctx, dsn)
	if err != nil {
		t.Fatalf("connect test database: %v", err)
	}
	defer pool.Close()

	storage := poolStorage{pool: pool}
	registry, err := extension.NewRegistry([]extension.Extension{New()}, extension.Deps{
		Storage: storage,
		Records: &fakeRecords{},
		Jobs:    &fakeJobs{},
	})
	if err != nil {
		t.Fatalf("NewRegistry: %v", err)
	}
	if err := extensionhost.Migrate(ctx, pool, registry); err != nil {
		t.Fatalf("Migrate: %v", err)
	}

	var workspaceID, userID string
	if err := pool.QueryRow(ctx, `SELECT gen_random_uuid()::text, gen_random_uuid()::text`).Scan(&workspaceID, &userID); err != nil {
		t.Fatalf("generate ids: %v", err)
	}
	repo := NewSQLRepository(storage)
	conv, err := repo.CreateConversation(ctx, workspaceID, userID, "Integration chat")
	if err != nil {
		t.Fatalf("CreateConversation: %v", err)
	}
	defer func() {
		_, _ = repo.DeleteConversation(context.Background(), workspaceID, userID, conv.ID)
	}()
	userMsg, err := repo.AddMessage(ctx, workspaceID, userID, conv.ID, "user", "how many companies")
	if err != nil {
		t.Fatalf("AddMessage: %v", err)
	}

	// The job only knows the workspace, not the user; GetConversationByID must
	// still enforce workspace isolation.
	if _, _, err := repo.GetConversationByID(ctx, workspaceID, conv.ID); err != nil {
		t.Fatalf("GetConversationByID: %v", err)
	}
	if _, _, err := repo.GetConversationByID(ctx, otherWorkspace, conv.ID); err != ErrNotFound {
		t.Fatalf("GetConversationByID(other workspace) err = %v, want ErrNotFound", err)
	}

	reply, inserted, err := repo.AddReplyMessage(ctx, workspaceID, conv.ID, userMsg.ID, "There are 0 companies in this workspace.")
	if err != nil {
		t.Fatalf("AddReplyMessage: %v", err)
	}
	if !inserted || reply.Role != "assistant" || reply.ReplyTo != userMsg.ID {
		t.Fatalf("first AddReplyMessage = %+v inserted=%v", reply, inserted)
	}
	if _, inserted, err := repo.AddReplyMessage(ctx, workspaceID, conv.ID, userMsg.ID, "duplicate"); err != nil || inserted {
		t.Fatalf("second AddReplyMessage inserted=%v err=%v, want duplicate rejected", inserted, err)
	}
	exists, err := repo.ReplyExists(ctx, workspaceID, userMsg.ID)
	if err != nil || !exists {
		t.Fatalf("ReplyExists = %v, %v", exists, err)
	}
	_, messages, err := repo.GetConversationByID(ctx, workspaceID, conv.ID)
	if err != nil {
		t.Fatalf("GetConversationByID after reply: %v", err)
	}
	if len(messages) != 2 {
		t.Fatalf("messages = %+v, want user and one assistant", messages)
	}
}
