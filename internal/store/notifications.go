package store

import (
	"context"
	"fmt"
	"time"

	"github.com/jackc/pgx/v5"
)

type Notification struct {
	ID          string
	WorkspaceID string
	UserID      string
	Type        string
	Title       string
	Body        string
	Link        string
	ReadAt      *time.Time
	CreatedAt   time.Time
}

func (s *Store) CreateNotification(ctx context.Context, workspaceID, userID, notifType, title, body, link string) (string, error) {
	var id string
	err := s.pool.QueryRow(ctx, `
		INSERT INTO notifications (workspace_id, user_id, type, title, body, link)
		VALUES ($1, $2, $3, $4, $5, $6)
		RETURNING id::text`,
		workspaceID, userID, notifType, title, body, link,
	).Scan(&id)
	if err != nil {
		return "", fmt.Errorf("create notification: %w", err)
	}
	return id, nil
}

func (s *Store) ListNotifications(ctx context.Context, workspaceID, userID string, unreadOnly bool, limit int) ([]Notification, error) {
	if limit <= 0 {
		limit = 100
	}
	query := `
		SELECT id::text, workspace_id::text, user_id::text, type, title, body, link, read_at, created_at
		FROM notifications
		WHERE workspace_id = $1 AND user_id = $2`
	args := []any{workspaceID, userID}
	if unreadOnly {
		query += ` AND read_at IS NULL`
	}
	query += ` ORDER BY created_at DESC LIMIT $3`
	args = append(args, limit)

	rows, err := s.pool.Query(ctx, query, args...)
	if err != nil {
		return nil, fmt.Errorf("list notifications: %w", err)
	}
	defer rows.Close()

	var out []Notification
	for rows.Next() {
		var n Notification
		if err := rows.Scan(&n.ID, &n.WorkspaceID, &n.UserID, &n.Type, &n.Title, &n.Body, &n.Link, &n.ReadAt, &n.CreatedAt); err != nil {
			return nil, fmt.Errorf("scan notification: %w", err)
		}
		out = append(out, n)
	}
	if err := rows.Err(); err != nil {
		return nil, fmt.Errorf("list notifications: %w", err)
	}
	if out == nil {
		out = []Notification{}
	}
	return out, nil
}

func (s *Store) MarkNotificationRead(ctx context.Context, workspaceID, userID, id string) error {
	tag, err := s.pool.Exec(ctx, `
		UPDATE notifications
		SET read_at = COALESCE(read_at, now())
		WHERE id = $1 AND workspace_id = $2 AND user_id = $3`,
		id, workspaceID, userID,
	)
	if err != nil {
		return fmt.Errorf("mark notification read: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

func (s *Store) MarkAllNotificationsRead(ctx context.Context, workspaceID, userID string) error {
	_, err := s.pool.Exec(ctx, `
		UPDATE notifications
		SET read_at = now()
		WHERE workspace_id = $1 AND user_id = $2 AND read_at IS NULL`,
		workspaceID, userID,
	)
	if err != nil {
		return fmt.Errorf("mark all notifications read: %w", err)
	}
	return nil
}

func (s *Store) UnreadNotificationCount(ctx context.Context, workspaceID, userID string) (int, error) {
	var count int
	err := s.pool.QueryRow(ctx, `
		SELECT COUNT(*) FROM notifications
		WHERE workspace_id = $1 AND user_id = $2 AND read_at IS NULL`,
		workspaceID, userID,
	).Scan(&count)
	if err != nil {
		return 0, fmt.Errorf("unread notification count: %w", err)
	}
	return count, nil
}

func (s *Store) DeleteNotification(ctx context.Context, workspaceID, userID, id string) error {
	tag, err := s.pool.Exec(ctx, `
		DELETE FROM notifications
		WHERE id = $1 AND workspace_id = $2 AND user_id = $3`,
		id, workspaceID, userID,
	)
	if err != nil {
		return fmt.Errorf("delete notification: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

var _ = pgx.ErrNoRows
