package store

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
)

// PlatformCustomObjectField mirrors one field definition stored by the built-in
// custom objects extension. Every query in this file is workspace-scoped.
type PlatformCustomObjectField struct {
	ID          string
	WorkspaceID string
	ObjectID    string
	Name        string
	FieldKey    string
	FieldType   string
	Options     []string
	Required    bool
	Position    int
	ReadRoles   []string
	WriteRoles  []string
}

// PlatformCustomObject is a custom object definition plus its fields.
type PlatformCustomObject struct {
	ID          string
	WorkspaceID string
	Name        string
	Slug        string
	RecordCount int
	Fields      []PlatformCustomObjectField
	CreatedAt   time.Time
	UpdatedAt   time.Time
}

// PlatformCustomObjectRecord is one stored custom object record.
type PlatformCustomObjectRecord struct {
	ID          string
	WorkspaceID string
	ObjectID    string
	ObjectSlug  string
	Data        map[string]any
	CreatedAt   time.Time
	UpdatedAt   time.Time
}

func isUndefinedRelation(err error) bool {
	var pgErr *pgconn.PgError
	if !errors.As(err, &pgErr) {
		return false
	}
	return pgErr.Code == "42P01" || pgErr.Code == "3F000"
}

func mapCustomObjectStoreError(err error) error {
	if err == nil {
		return nil
	}
	if errors.Is(err, pgx.ErrNoRows) {
		return ErrNotFound
	}
	if isUndefinedRelation(err) {
		return ErrNotFound
	}
	return err
}

func decodeCustomObjectOptions(raw []byte) ([]string, error) {
	options := []string{}
	if len(raw) > 0 {
		if err := json.Unmarshal(raw, &options); err != nil {
			return nil, fmt.Errorf("decode custom field options: %w", err)
		}
	}
	if options == nil {
		options = []string{}
	}
	return options, nil
}

func decodeCustomObjectData(raw []byte) (map[string]any, error) {
	data := map[string]any{}
	if len(raw) > 0 {
		if err := json.Unmarshal(raw, &data); err != nil {
			return nil, fmt.Errorf("decode custom record data: %w", err)
		}
	}
	if data == nil {
		data = map[string]any{}
	}
	return data, nil
}

func (s *Store) ListPlatformCustomObjects(ctx context.Context, workspaceID string) ([]PlatformCustomObject, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT o.id::text, o.workspace_id::text, o.name, o.slug, o.created_at, o.updated_at,
		       (SELECT COUNT(*) FROM ext_custom_objects.records r
		        WHERE r.object_id = o.id AND r.workspace_id = o.workspace_id)
		FROM ext_custom_objects.objects o
		WHERE o.workspace_id = $1
		ORDER BY o.created_at DESC, o.name ASC`, workspaceID)
	if err != nil {
		if isUndefinedRelation(err) {
			return []PlatformCustomObject{}, nil
		}
		if mapped := mapCustomObjectStoreError(err); mapped != nil && !errors.Is(mapped, err) {
			return nil, mapped
		}
		return nil, fmt.Errorf("list custom objects: %w", err)
	}
	defer rows.Close()

	objects := make([]PlatformCustomObject, 0)
	byID := map[string]int{}
	for rows.Next() {
		var object PlatformCustomObject
		var count int64
		if err := rows.Scan(&object.ID, &object.WorkspaceID, &object.Name, &object.Slug,
			&object.CreatedAt, &object.UpdatedAt, &count); err != nil {
			return nil, fmt.Errorf("scan custom object: %w", err)
		}
		object.RecordCount = int(count)
		object.Fields = []PlatformCustomObjectField{}
		byID[object.ID] = len(objects)
		objects = append(objects, object)
	}
	if err := rows.Err(); err != nil {
		if isUndefinedRelation(err) {
			return nil, ErrNotFound
		}
		return nil, fmt.Errorf("iterate custom objects: %w", err)
	}
	if len(objects) == 0 {
		return objects, nil
	}

	fieldRows, err := s.pool.Query(ctx, `
		SELECT f.id::text, f.workspace_id::text, f.object_id::text, f.name, f.field_key,
		       f.field_type, f.options, f.required, f.position, f.read_roles, f.write_roles
		FROM ext_custom_objects.fields f
		JOIN ext_custom_objects.objects o
		  ON o.id = f.object_id AND o.workspace_id = f.workspace_id
		WHERE f.workspace_id = $1
		ORDER BY f.position ASC, f.name ASC`, workspaceID)
	if err != nil {
		if mapped := mapCustomObjectStoreError(err); mapped != nil && !errors.Is(mapped, err) {
			return nil, mapped
		}
		return nil, fmt.Errorf("list custom fields: %w", err)
	}
	defer fieldRows.Close()
	for fieldRows.Next() {
		field, err := scanPlatformCustomObjectField(fieldRows)
		if err != nil {
			return nil, err
		}
		if idx, ok := byID[field.ObjectID]; ok {
			objects[idx].Fields = append(objects[idx].Fields, field)
		}
	}
	if err := fieldRows.Err(); err != nil {
		if isUndefinedRelation(err) {
			return nil, ErrNotFound
		}
		return nil, fmt.Errorf("iterate custom fields: %w", err)
	}
	return objects, nil
}

func scanPlatformCustomObjectField(row rowScanner) (PlatformCustomObjectField, error) {
	var field PlatformCustomObjectField
	var rawOptions []byte
	var rawRead, rawWrite []string
	if err := row.Scan(&field.ID, &field.WorkspaceID, &field.ObjectID, &field.Name,
		&field.FieldKey, &field.FieldType, &rawOptions, &field.Required, &field.Position,
		&rawRead, &rawWrite); err != nil {
		return PlatformCustomObjectField{}, err
	}
	options, err := decodeCustomObjectOptions(rawOptions)
	if err != nil {
		return PlatformCustomObjectField{}, err
	}
	field.Options = options
	field.ReadRoles = rawRead
	field.WriteRoles = rawWrite
	if field.ReadRoles == nil {
		field.ReadRoles = []string{}
	}
	if field.WriteRoles == nil {
		field.WriteRoles = []string{}
	}
	return field, nil
}

func (s *Store) listPlatformCustomObjectFields(ctx context.Context, workspaceID, objectID string) ([]PlatformCustomObjectField, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT f.id::text, f.workspace_id::text, f.object_id::text, f.name, f.field_key,
		       f.field_type, f.options, f.required, f.position, f.read_roles, f.write_roles
		FROM ext_custom_objects.fields f
		JOIN ext_custom_objects.objects o
		  ON o.id = f.object_id AND o.workspace_id = f.workspace_id
		WHERE f.workspace_id = $1 AND f.object_id = $2
		ORDER BY f.position ASC, f.name ASC`, workspaceID, objectID)
	if err != nil {
		if mapped := mapCustomObjectStoreError(err); mapped != nil && !errors.Is(mapped, err) {
			return nil, mapped
		}
		return nil, fmt.Errorf("list custom fields: %w", err)
	}
	defer rows.Close()

	fields := make([]PlatformCustomObjectField, 0)
	for rows.Next() {
		field, err := scanPlatformCustomObjectField(rows)
		if err != nil {
			return nil, fmt.Errorf("scan custom field: %w", err)
		}
		fields = append(fields, field)
	}
	if err := rows.Err(); err != nil {
		if isUndefinedRelation(err) {
			return nil, ErrNotFound
		}
		return nil, fmt.Errorf("iterate custom fields: %w", err)
	}
	return fields, nil
}

// GetPlatformCustomObject resolves a custom object by either ID or slug inside
// the workspace, returning its field definitions too.
func (s *Store) GetPlatformCustomObject(ctx context.Context, workspaceID, object string) (PlatformCustomObject, error) {
	var result PlatformCustomObject
	var count int64
	err := s.pool.QueryRow(ctx, `
		SELECT o.id::text, o.workspace_id::text, o.name, o.slug, o.created_at, o.updated_at,
		       (SELECT COUNT(*) FROM ext_custom_objects.records r
		        WHERE r.object_id = o.id AND r.workspace_id = o.workspace_id)
		FROM ext_custom_objects.objects o
		WHERE o.workspace_id = $1 AND (o.id::text = $2 OR o.slug = $2)`, workspaceID, object).Scan(
		&result.ID, &result.WorkspaceID, &result.Name, &result.Slug,
		&result.CreatedAt, &result.UpdatedAt, &count,
	)
	if err != nil {
		if mapped := mapCustomObjectStoreError(err); mapped != nil {
			if errors.Is(mapped, ErrNotFound) {
				return PlatformCustomObject{}, ErrNotFound
			}
			if !errors.Is(mapped, err) {
				return PlatformCustomObject{}, mapped
			}
		}
		return PlatformCustomObject{}, fmt.Errorf("get custom object: %w", err)
	}
	result.RecordCount = int(count)
	fields, err := s.listPlatformCustomObjectFields(ctx, workspaceID, result.ID)
	if err != nil {
		return PlatformCustomObject{}, err
	}
	result.Fields = fields
	return result, nil
}

func scanPlatformCustomObjectRecord(row rowScanner, includeSlug bool) (PlatformCustomObjectRecord, error) {
	var record PlatformCustomObjectRecord
	var raw []byte
	var err error
	if includeSlug {
		err = row.Scan(&record.ID, &record.WorkspaceID, &record.ObjectID, &record.ObjectSlug,
			&raw, &record.CreatedAt, &record.UpdatedAt)
	} else {
		err = row.Scan(&record.ID, &record.WorkspaceID, &record.ObjectID,
			&raw, &record.CreatedAt, &record.UpdatedAt)
	}
	if err != nil {
		return PlatformCustomObjectRecord{}, err
	}
	data, err := decodeCustomObjectData(raw)
	if err != nil {
		return PlatformCustomObjectRecord{}, err
	}
	record.Data = data
	return record, nil
}

func (s *Store) ListPlatformCustomObjectRecords(ctx context.Context, workspaceID, objectID string, limit int) ([]PlatformCustomObjectRecord, error) {
	query := `
		SELECT r.id::text, r.workspace_id::text, r.object_id::text, o.slug, r.data, r.created_at, r.updated_at
		FROM ext_custom_objects.records r
		JOIN ext_custom_objects.objects o
		  ON o.id = r.object_id AND o.workspace_id = r.workspace_id
		WHERE r.workspace_id = $1 AND r.object_id = $2
		ORDER BY r.created_at DESC, r.id ASC`
	args := []any{workspaceID, objectID}
	if limit > 0 {
		args = append(args, limit)
		query += ` LIMIT $3`
	}
	rows, err := s.pool.Query(ctx, query, args...)
	if err != nil {
		if mapped := mapCustomObjectStoreError(err); mapped != nil && !errors.Is(mapped, err) {
			return nil, mapped
		}
		return nil, fmt.Errorf("list custom records: %w", err)
	}
	defer rows.Close()

	records := make([]PlatformCustomObjectRecord, 0)
	for rows.Next() {
		record, err := scanPlatformCustomObjectRecord(rows, true)
		if err != nil {
			return nil, fmt.Errorf("scan custom record: %w", err)
		}
		records = append(records, record)
	}
	if err := rows.Err(); err != nil {
		if isUndefinedRelation(err) {
			return nil, ErrNotFound
		}
		return nil, fmt.Errorf("iterate custom records: %w", err)
	}
	return records, nil
}

func (s *Store) GetPlatformCustomObjectRecord(ctx context.Context, workspaceID, objectID, recordID string) (PlatformCustomObjectRecord, error) {
	row := s.pool.QueryRow(ctx, `
		SELECT r.id::text, r.workspace_id::text, r.object_id::text, o.slug, r.data, r.created_at, r.updated_at
		FROM ext_custom_objects.records r
		JOIN ext_custom_objects.objects o
		  ON o.id = r.object_id AND o.workspace_id = r.workspace_id
		WHERE r.workspace_id = $1 AND r.object_id = $2 AND r.id::text = $3`,
		workspaceID, objectID, recordID)
	record, err := scanPlatformCustomObjectRecord(row, true)
	if err != nil {
		if errors.Is(err, pgx.ErrNoRows) || isUndefinedRelation(err) {
			return PlatformCustomObjectRecord{}, ErrNotFound
		}
		return PlatformCustomObjectRecord{}, fmt.Errorf("get custom record: %w", err)
	}
	return record, nil
}

func (s *Store) CreatePlatformCustomObjectRecord(ctx context.Context, workspaceID, objectID string, data map[string]any) (PlatformCustomObjectRecord, error) {
	if data == nil {
		data = map[string]any{}
	}
	raw, err := json.Marshal(data)
	if err != nil {
		return PlatformCustomObjectRecord{}, fmt.Errorf("encode custom record data: %w", err)
	}
	row := s.pool.QueryRow(ctx, `
		WITH inserted AS (
			INSERT INTO ext_custom_objects.records (workspace_id, object_id, data)
			SELECT $1, o.id, $3::jsonb
			FROM ext_custom_objects.objects o
			WHERE o.id = $2 AND o.workspace_id = $1
			RETURNING id, workspace_id, object_id, data, created_at, updated_at
		)
		SELECT i.id::text, i.workspace_id::text, i.object_id::text, o.slug, i.data, i.created_at, i.updated_at
		FROM inserted i
		JOIN ext_custom_objects.objects o ON o.id = i.object_id AND o.workspace_id = i.workspace_id`,
		workspaceID, objectID, string(raw))
	record, err := scanPlatformCustomObjectRecord(row, true)
	if err != nil {
		if errors.Is(err, pgx.ErrNoRows) || isUndefinedRelation(err) {
			return PlatformCustomObjectRecord{}, ErrNotFound
		}
		return PlatformCustomObjectRecord{}, fmt.Errorf("create custom record: %w", err)
	}
	return record, nil
}

func (s *Store) UpdatePlatformCustomObjectRecord(ctx context.Context, workspaceID, objectID, recordID string, data map[string]any) (PlatformCustomObjectRecord, error) {
	if data == nil {
		data = map[string]any{}
	}
	raw, err := json.Marshal(data)
	if err != nil {
		return PlatformCustomObjectRecord{}, fmt.Errorf("encode custom record data: %w", err)
	}
	row := s.pool.QueryRow(ctx, `
		WITH updated AS (
			UPDATE ext_custom_objects.records r
			SET data = $4::jsonb, updated_at = now()
			WHERE r.workspace_id = $1 AND r.object_id = $2 AND r.id::text = $3
			  AND EXISTS (
			      SELECT 1 FROM ext_custom_objects.objects o
			      WHERE o.id = r.object_id AND o.workspace_id = $1
			  )
			RETURNING r.id, r.workspace_id, r.object_id, r.data, r.created_at, r.updated_at
		)
		SELECT u.id::text, u.workspace_id::text, u.object_id::text, o.slug, u.data, u.created_at, u.updated_at
		FROM updated u
		JOIN ext_custom_objects.objects o ON o.id = u.object_id AND o.workspace_id = u.workspace_id`,
		workspaceID, objectID, recordID, string(raw))
	record, err := scanPlatformCustomObjectRecord(row, true)
	if err != nil {
		if errors.Is(err, pgx.ErrNoRows) || isUndefinedRelation(err) {
			return PlatformCustomObjectRecord{}, ErrNotFound
		}
		return PlatformCustomObjectRecord{}, fmt.Errorf("update custom record: %w", err)
	}
	return record, nil
}

func (s *Store) DeletePlatformCustomObjectRecord(ctx context.Context, workspaceID, objectID, recordID string) error {
	tag, err := s.pool.Exec(ctx, `
		DELETE FROM ext_custom_objects.records r
		USING ext_custom_objects.objects o
		WHERE r.id::text = $3 AND r.object_id = $2 AND r.workspace_id = $1
		  AND o.id = r.object_id AND o.workspace_id = $1`,
		workspaceID, objectID, recordID)
	if err != nil {
		if mapped := mapCustomObjectStoreError(err); mapped != nil {
			if errors.Is(mapped, ErrNotFound) {
				return ErrNotFound
			}
			if !errors.Is(mapped, err) {
				return mapped
			}
		}
		return fmt.Errorf("delete custom record: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}
