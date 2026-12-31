package store

import (
	"context"
	"errors"
	"fmt"
	"github.com/jackc/pgx/v5"
)

const MaxAttachmentSize = 10 * 1024 * 1024

func entityExists(ctx context.Context, q querier, workspaceID, entityType, entityID string) error {
	var table string
	switch entityType {
	case "company":
		table = "companies"
	case "person":
		table = "people"
	case "opportunity":
		table = "opportunities"
	default:
		return fmt.Errorf("unknown entity type %q", entityType)
	}
	var archived string
	if table != "people" {
		// companies and opportunities have archived_at
	}
	_ = archived
	query := fmt.Sprintf(`SELECT id::text FROM %s WHERE id = $1 AND workspace_id = $2`, table)
	if table == "companies" || table == "opportunities" {
		query += ` AND archived_at IS NULL`
	}
	var id string
	err := q.QueryRow(ctx, query, entityID, workspaceID).Scan(&id)
	if errors.Is(err, pgx.ErrNoRows) {
		return ErrNotFound
	}
	if err != nil {
		return err
	}
	return nil
}

func (s *Store) ListAttachments(ctx context.Context, workspaceID, entityType, entityID string) ([]Attachment, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT a.id::text, a.workspace_id::text, a.entity_type, a.entity_id::text,
		       a.file_name, a.content_type, a.file_size,
		       COALESCE(a.uploaded_by::text, ''), COALESCE(u.name, ''),
		       a.created_at
		FROM attachments a
		LEFT JOIN users u ON u.id = a.uploaded_by
		WHERE a.workspace_id = $1 AND a.entity_type = $2 AND a.entity_id = $3
		ORDER BY a.created_at DESC`, workspaceID, entityType, entityID)
	if err != nil {
		return nil, fmt.Errorf("list attachments: %w", err)
	}
	defer rows.Close()
	out := make([]Attachment, 0)
	for rows.Next() {
		var a Attachment
		if err := rows.Scan(&a.ID, &a.WorkspaceID, &a.EntityType, &a.EntityID, &a.FileName, &a.ContentType, &a.FileSize, &a.UploadedBy, &a.UploadedByName, &a.CreatedAt); err != nil {
			return nil, err
		}
		out = append(out, a)
	}
	return out, rows.Err()
}

func (s *Store) GetAttachment(ctx context.Context, workspaceID, id string) (Attachment, []byte, error) {
	var a Attachment
	var data []byte
	err := s.pool.QueryRow(ctx, `
		SELECT a.id::text, a.workspace_id::text, a.entity_type, a.entity_id::text,
		       a.file_name, a.content_type, a.file_size,
		       COALESCE(a.uploaded_by::text, ''), COALESCE(u.name, ''),
		       a.created_at, a.file_data
		FROM attachments a
		LEFT JOIN users u ON u.id = a.uploaded_by
		WHERE a.id = $1 AND a.workspace_id = $2`, id, workspaceID).Scan(
		&a.ID, &a.WorkspaceID, &a.EntityType, &a.EntityID, &a.FileName, &a.ContentType, &a.FileSize, &a.UploadedBy, &a.UploadedByName, &a.CreatedAt, &data)
	if errors.Is(err, pgx.ErrNoRows) {
		return Attachment{}, nil, ErrNotFound
	}
	if err != nil {
		return Attachment{}, nil, fmt.Errorf("get attachment: %w", err)
	}
	return a, data, nil
}

func (s *Store) CreateAttachment(ctx context.Context, workspaceID, entityType, entityID, fileName, contentType string, fileData []byte, uploadedBy string) (string, error) {
	if len(fileData) > MaxAttachmentSize {
		return "", fmt.Errorf("file too large: max %d bytes", MaxAttachmentSize)
	}
	if entityType != "company" && entityType != "person" && entityType != "opportunity" {
		return "", fmt.Errorf("invalid entity type %q", entityType)
	}
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return "", err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	if err := entityExists(ctx, tx, workspaceID, entityType, entityID); err != nil {
		return "", err
	}

	var id string
	err = tx.QueryRow(ctx, `
		INSERT INTO attachments (workspace_id, entity_type, entity_id, file_name, content_type, file_size, file_data, uploaded_by)
		VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
		RETURNING id::text`,
		workspaceID, entityType, entityID, fileName, contentType, int64(len(fileData)), fileData, nullableID(uploadedBy),
	).Scan(&id)
	if err != nil {
		return "", fmt.Errorf("create attachment: %w", err)
	}
	if err := tx.Commit(ctx); err != nil {
		return "", err
	}
	return id, nil
}

func (s *Store) DeleteAttachment(ctx context.Context, workspaceID, id string) error {
	tag, err := s.pool.Exec(ctx, `DELETE FROM attachments WHERE id = $1 AND workspace_id = $2`, id, workspaceID)
	if err != nil {
		return fmt.Errorf("delete attachment: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}
