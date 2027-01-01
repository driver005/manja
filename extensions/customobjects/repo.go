package customobjects

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"

	"github.com/driver005/manja/pkg/extension"
)

var (
	// ErrNotFound is returned when an object, field, or record is missing in the
	// requested workspace.
	ErrNotFound = errors.New("not found")
	// ErrDuplicate is returned when a workspace slug or object field key already
	// exists.
	ErrDuplicate = errors.New("duplicate")
)

// Object is a workspace-scoped custom object definition.
type Object struct {
	ID          string
	WorkspaceID string
	Name        string
	Slug        string
	RecordCount int
	CreatedAt   time.Time
	UpdatedAt   time.Time
}

// Field is a field definition belonging to one custom object.
type Field struct {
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

// Record is one stored set of custom field values.
type Record struct {
	ID          string
	WorkspaceID string
	ObjectID    string
	Data        map[string]any
	CreatedAt   time.Time
	UpdatedAt   time.Time
}

// Repository stores custom object metadata and records. Every method is
// scoped by workspace ID.
type Repository interface {
	ListObjects(ctx context.Context, workspaceID string) ([]Object, error)
	CreateObject(ctx context.Context, workspaceID, name, slug string) (Object, error)
	GetObject(ctx context.Context, workspaceID, objectID string) (Object, error)
	UpdateObject(ctx context.Context, workspaceID, objectID, name, slug string) (Object, error)
	DeleteObject(ctx context.Context, workspaceID, objectID string) error

	ListFields(ctx context.Context, workspaceID, objectID string) ([]Field, error)
	CreateField(ctx context.Context, workspaceID, objectID string, input fieldInput) (Field, error)
	UpdateField(ctx context.Context, workspaceID, objectID, fieldID string, input fieldInput) (Field, error)
	MoveField(ctx context.Context, workspaceID, objectID, fieldID, direction string) error
	DeleteField(ctx context.Context, workspaceID, objectID, fieldID string) error

	ListRecords(ctx context.Context, workspaceID, objectID string) ([]Record, error)
	GetRecord(ctx context.Context, workspaceID, objectID, recordID string) (Record, error)
	CreateRecord(ctx context.Context, workspaceID, objectID string, data map[string]any) (Record, error)
	UpdateRecord(ctx context.Context, workspaceID, objectID, recordID string, data map[string]any) (Record, error)
	DeleteRecord(ctx context.Context, workspaceID, objectID, recordID string) error
}

type postgresRepository struct {
	storage extension.Storage
}

func newPostgresRepository(storage extension.Storage) *postgresRepository {
	return &postgresRepository{storage: storage}
}

func lookupError(err error) error {
	if err == nil {
		return nil
	}
	if errors.Is(err, pgx.ErrNoRows) {
		return ErrNotFound
	}
	var pgErr *pgconn.PgError
	if errors.As(err, &pgErr) && pgErr.Code == "22P02" {
		return ErrNotFound
	}
	return nil
}

func isUniqueViolation(err error) bool {
	var pgErr *pgconn.PgError
	return errors.As(err, &pgErr) && pgErr.Code == "23505"
}

func (r *postgresRepository) ListObjects(ctx context.Context, workspaceID string) ([]Object, error) {
	rows, err := r.storage.Query(ctx, `
		SELECT o.id::text, o.workspace_id::text, o.name, o.slug, o.created_at, o.updated_at,
		       (SELECT COUNT(*) FROM ext_custom_objects.records r
		        WHERE r.object_id = o.id AND r.workspace_id = o.workspace_id)
		FROM ext_custom_objects.objects o
		WHERE o.workspace_id = $1
		ORDER BY o.created_at DESC, o.name ASC`, workspaceID)
	if err != nil {
		return nil, fmt.Errorf("list custom objects: %w", err)
	}
	defer rows.Close()

	objects := make([]Object, 0)
	for rows.Next() {
		var object Object
		var count int64
		if err := rows.Scan(&object.ID, &object.WorkspaceID, &object.Name, &object.Slug,
			&object.CreatedAt, &object.UpdatedAt, &count); err != nil {
			return nil, fmt.Errorf("scan custom object: %w", err)
		}
		object.RecordCount = int(count)
		objects = append(objects, object)
	}
	if err := rows.Err(); err != nil {
		return nil, fmt.Errorf("iterate custom objects: %w", err)
	}
	return objects, nil
}

func (r *postgresRepository) CreateObject(ctx context.Context, workspaceID, name, slug string) (Object, error) {
	var object Object
	err := r.storage.QueryRow(ctx, `
		INSERT INTO ext_custom_objects.objects (workspace_id, name, slug)
		VALUES ($1, $2, $3)
		RETURNING id::text, workspace_id::text, name, slug, created_at, updated_at`,
		workspaceID, name, slug).Scan(
		&object.ID, &object.WorkspaceID, &object.Name, &object.Slug,
		&object.CreatedAt, &object.UpdatedAt,
	)
	if err != nil {
		if isUniqueViolation(err) {
			return Object{}, ErrDuplicate
		}
		return Object{}, fmt.Errorf("create custom object: %w", err)
	}
	return object, nil
}

func (r *postgresRepository) GetObject(ctx context.Context, workspaceID, objectID string) (Object, error) {
	var object Object
	var count int64
	err := r.storage.QueryRow(ctx, `
		SELECT o.id::text, o.workspace_id::text, o.name, o.slug, o.created_at, o.updated_at,
		       (SELECT COUNT(*) FROM ext_custom_objects.records r
		        WHERE r.object_id = o.id AND r.workspace_id = o.workspace_id)
		FROM ext_custom_objects.objects o
		WHERE o.id = $1 AND o.workspace_id = $2`, objectID, workspaceID).Scan(
		&object.ID, &object.WorkspaceID, &object.Name, &object.Slug,
		&object.CreatedAt, &object.UpdatedAt, &count,
	)
	if err != nil {
		if mapped := lookupError(err); mapped != nil {
			return Object{}, mapped
		}
		return Object{}, fmt.Errorf("get custom object: %w", err)
	}
	object.RecordCount = int(count)
	return object, nil
}

func (r *postgresRepository) DeleteObject(ctx context.Context, workspaceID, objectID string) error {
	tag, err := r.storage.Exec(ctx, `
		DELETE FROM ext_custom_objects.objects
		WHERE id = $1 AND workspace_id = $2`, objectID, workspaceID)
	if err != nil {
		if mapped := lookupError(err); mapped != nil {
			return mapped
		}
		return fmt.Errorf("delete custom object: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

func (r *postgresRepository) ListFields(ctx context.Context, workspaceID, objectID string) ([]Field, error) {
	if _, err := r.GetObject(ctx, workspaceID, objectID); err != nil {
		return nil, err
	}
	rows, err := r.storage.Query(ctx, `
		SELECT f.id::text, f.workspace_id::text, f.object_id::text, f.name, f.field_key,
		       f.field_type, f.options, f.required, f.position, f.read_roles, f.write_roles
		FROM ext_custom_objects.fields f
		JOIN ext_custom_objects.objects o
		  ON o.id = f.object_id AND o.workspace_id = f.workspace_id
		WHERE f.workspace_id = $1 AND f.object_id = $2
		ORDER BY f.position ASC, f.name ASC`, workspaceID, objectID)
	if err != nil {
		return nil, fmt.Errorf("list custom fields: %w", err)
	}
	defer rows.Close()

	fields := make([]Field, 0)
	for rows.Next() {
		var field Field
		var rawOptions []byte
		var rawRead, rawWrite []string
		if err := rows.Scan(&field.ID, &field.WorkspaceID, &field.ObjectID, &field.Name,
			&field.FieldKey, &field.FieldType, &rawOptions, &field.Required, &field.Position,
			&rawRead, &rawWrite); err != nil {
			return nil, fmt.Errorf("scan custom field: %w", err)
		}
		field.Options = []string{}
		if len(rawOptions) > 0 {
			if err := json.Unmarshal(rawOptions, &field.Options); err != nil {
				return nil, fmt.Errorf("decode custom field options: %w", err)
			}
		}
		if field.Options == nil {
			field.Options = []string{}
		}
		field.ReadRoles = rawRead
		if field.ReadRoles == nil {
			field.ReadRoles = []string{}
		}
		field.WriteRoles = rawWrite
		if field.WriteRoles == nil {
			field.WriteRoles = []string{}
		}
		fields = append(fields, field)
	}
	if err := rows.Err(); err != nil {
		return nil, fmt.Errorf("iterate custom fields: %w", err)
	}
	return fields, nil
}

func (r *postgresRepository) CreateField(ctx context.Context, workspaceID, objectID string, input fieldInput) (Field, error) {
	options := input.Options
	if options == nil {
		options = []string{}
	}
	optionsJSON, err := json.Marshal(options)
	if err != nil {
		return Field{}, fmt.Errorf("encode field options: %w", err)
	}
	readRoles := input.ReadRoles
	if readRoles == nil {
		readRoles = []string{}
	}
	writeRoles := input.WriteRoles
	if writeRoles == nil {
		writeRoles = []string{}
	}
	var field Field
	var rawOptions []byte
	var rawRead, rawWrite []string
	err = r.storage.QueryRow(ctx, `
		INSERT INTO ext_custom_objects.fields
			(workspace_id, object_id, name, field_key, field_type, options, required, position, read_roles, write_roles)
		SELECT $1, o.id, $3, $4, $5, $6::jsonb, $7,
		       COALESCE((
		           SELECT MAX(f.position) FROM ext_custom_objects.fields f
		           WHERE f.workspace_id = $1 AND f.object_id = o.id
		       ), -1) + 1, $8::text[], $9::text[]
		FROM ext_custom_objects.objects o
		WHERE o.id = $2 AND o.workspace_id = $1
		RETURNING id::text, workspace_id::text, object_id::text, name, field_key,
		          field_type, options, required, position, read_roles, write_roles`,
		workspaceID, objectID, input.Name, input.FieldKey, input.Type,
		string(optionsJSON), input.Required, readRoles, writeRoles).Scan(
		&field.ID, &field.WorkspaceID, &field.ObjectID, &field.Name,
		&field.FieldKey, &field.FieldType, &rawOptions, &field.Required, &field.Position,
		&rawRead, &rawWrite,
	)
	if err != nil {
		if mapped := lookupError(err); mapped != nil {
			return Field{}, mapped
		}
		if isUniqueViolation(err) {
			return Field{}, ErrDuplicate
		}
		return Field{}, fmt.Errorf("create custom field: %w", err)
	}
	field.Options = []string{}
	if len(rawOptions) > 0 {
		if err := json.Unmarshal(rawOptions, &field.Options); err != nil {
			return Field{}, fmt.Errorf("decode custom field options: %w", err)
		}
	}
	if field.Options == nil {
		field.Options = []string{}
	}
	field.ReadRoles = rawRead
	if field.ReadRoles == nil {
		field.ReadRoles = []string{}
	}
	field.WriteRoles = rawWrite
	if field.WriteRoles == nil {
		field.WriteRoles = []string{}
	}
	return field, nil
}

func (r *postgresRepository) DeleteField(ctx context.Context, workspaceID, objectID, fieldID string) error {
	tag, err := r.storage.Exec(ctx, `
		DELETE FROM ext_custom_objects.fields f
		USING ext_custom_objects.objects o
		WHERE f.id = $3 AND f.object_id = $2 AND f.workspace_id = $1
		  AND o.id = f.object_id AND o.workspace_id = $1`,
		workspaceID, objectID, fieldID)
	if err != nil {
		if mapped := lookupError(err); mapped != nil {
			return mapped
		}
		return fmt.Errorf("delete custom field: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

func (r *postgresRepository) ListRecords(ctx context.Context, workspaceID, objectID string) ([]Record, error) {
	if _, err := r.GetObject(ctx, workspaceID, objectID); err != nil {
		return nil, err
	}
	rows, err := r.storage.Query(ctx, `
		SELECT r.id::text, r.workspace_id::text, r.object_id::text, r.data, r.created_at, r.updated_at
		FROM ext_custom_objects.records r
		JOIN ext_custom_objects.objects o
		  ON o.id = r.object_id AND o.workspace_id = r.workspace_id
		WHERE r.workspace_id = $1 AND r.object_id = $2
		ORDER BY r.created_at DESC, r.id ASC`, workspaceID, objectID)
	if err != nil {
		return nil, fmt.Errorf("list custom records: %w", err)
	}
	defer rows.Close()

	records := make([]Record, 0)
	for rows.Next() {
		var record Record
		var rawData []byte
		if err := rows.Scan(&record.ID, &record.WorkspaceID, &record.ObjectID, &rawData,
			&record.CreatedAt, &record.UpdatedAt); err != nil {
			return nil, fmt.Errorf("scan custom record: %w", err)
		}
		record.Data = map[string]any{}
		if len(rawData) > 0 {
			if err := json.Unmarshal(rawData, &record.Data); err != nil {
				return nil, fmt.Errorf("decode custom record data: %w", err)
			}
		}
		if record.Data == nil {
			record.Data = map[string]any{}
		}
		records = append(records, record)
	}
	if err := rows.Err(); err != nil {
		return nil, fmt.Errorf("iterate custom records: %w", err)
	}
	return records, nil
}

func (r *postgresRepository) CreateRecord(ctx context.Context, workspaceID, objectID string, data map[string]any) (Record, error) {
	if data == nil {
		data = map[string]any{}
	}
	rawData, err := json.Marshal(data)
	if err != nil {
		return Record{}, fmt.Errorf("encode record data: %w", err)
	}
	var record Record
	var storedData []byte
	err = r.storage.QueryRow(ctx, `
		INSERT INTO ext_custom_objects.records (workspace_id, object_id, data)
		SELECT $1, o.id, $3::jsonb
		FROM ext_custom_objects.objects o
		WHERE o.id = $2 AND o.workspace_id = $1
		RETURNING id::text, workspace_id::text, object_id::text, data, created_at, updated_at`,
		workspaceID, objectID, string(rawData)).Scan(
		&record.ID, &record.WorkspaceID, &record.ObjectID, &storedData,
		&record.CreatedAt, &record.UpdatedAt,
	)
	if err != nil {
		if mapped := lookupError(err); mapped != nil {
			return Record{}, mapped
		}
		return Record{}, fmt.Errorf("create custom record: %w", err)
	}
	record.Data = map[string]any{}
	if len(storedData) > 0 {
		if err := json.Unmarshal(storedData, &record.Data); err != nil {
			return Record{}, fmt.Errorf("decode custom record data: %w", err)
		}
	}
	if record.Data == nil {
		record.Data = map[string]any{}
	}
	return record, nil
}

func (r *postgresRepository) DeleteRecord(ctx context.Context, workspaceID, objectID, recordID string) error {
	tag, err := r.storage.Exec(ctx, `
		DELETE FROM ext_custom_objects.records r
		USING ext_custom_objects.objects o
		WHERE r.id = $3 AND r.object_id = $2 AND r.workspace_id = $1
		  AND o.id = r.object_id AND o.workspace_id = $1`,
		workspaceID, objectID, recordID)
	if err != nil {
		if mapped := lookupError(err); mapped != nil {
			return mapped
		}
		return fmt.Errorf("delete custom record: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

func (r *postgresRepository) UpdateObject(ctx context.Context, workspaceID, objectID, name, slug string) (Object, error) {
	var object Object
	err := r.storage.QueryRow(ctx, `
		UPDATE ext_custom_objects.objects
		SET name = $3, slug = $4, updated_at = now()
		WHERE id = $2 AND workspace_id = $1
		RETURNING id::text, workspace_id::text, name, slug, created_at, updated_at`,
		workspaceID, objectID, name, slug).Scan(
		&object.ID, &object.WorkspaceID, &object.Name, &object.Slug,
		&object.CreatedAt, &object.UpdatedAt,
	)
	if err != nil {
		if mapped := lookupError(err); mapped != nil {
			return Object{}, mapped
		}
		if isUniqueViolation(err) {
			return Object{}, ErrDuplicate
		}
		return Object{}, fmt.Errorf("update custom object: %w", err)
	}
	return object, nil
}

func (r *postgresRepository) UpdateField(ctx context.Context, workspaceID, objectID, fieldID string, input fieldInput) (Field, error) {
	options := input.Options
	if options == nil {
		options = []string{}
	}
	optionsJSON, err := json.Marshal(options)
	if err != nil {
		return Field{}, fmt.Errorf("encode field options: %w", err)
	}
	readRoles := input.ReadRoles
	if readRoles == nil {
		readRoles = []string{}
	}
	writeRoles := input.WriteRoles
	if writeRoles == nil {
		writeRoles = []string{}
	}
	var field Field
	var rawOptions []byte
	var rawRead, rawWrite []string
	err = r.storage.QueryRow(ctx, `
		UPDATE ext_custom_objects.fields
		SET name = $4, options = $5::jsonb, required = $6, read_roles = $7::text[], write_roles = $8::text[]
		WHERE id = $3 AND object_id = $2 AND workspace_id = $1
		RETURNING id::text, workspace_id::text, object_id::text, name, field_key,
		          field_type, options, required, position, read_roles, write_roles`,
		workspaceID, objectID, fieldID, input.Name, string(optionsJSON), input.Required, readRoles, writeRoles).Scan(
		&field.ID, &field.WorkspaceID, &field.ObjectID, &field.Name,
		&field.FieldKey, &field.FieldType, &rawOptions, &field.Required, &field.Position,
		&rawRead, &rawWrite,
	)
	if err != nil {
		if mapped := lookupError(err); mapped != nil {
			return Field{}, mapped
		}
		return Field{}, fmt.Errorf("update custom field: %w", err)
	}
	field.Options = []string{}
	if len(rawOptions) > 0 {
		if err := json.Unmarshal(rawOptions, &field.Options); err != nil {
			return Field{}, fmt.Errorf("decode custom field options: %w", err)
		}
	}
	field.ReadRoles = rawRead
	if field.ReadRoles == nil {
		field.ReadRoles = []string{}
	}
	field.WriteRoles = rawWrite
	if field.WriteRoles == nil {
		field.WriteRoles = []string{}
	}
	return field, nil
}

func (r *postgresRepository) MoveField(ctx context.Context, workspaceID, objectID, fieldID, direction string) error {
	fields, err := r.ListFields(ctx, workspaceID, objectID)
	if err != nil {
		return err
	}
	index := -1
	for i, field := range fields {
		if field.ID == fieldID {
			index = i
			break
		}
	}
	if index < 0 {
		return ErrNotFound
	}
	neighbor := index
	switch direction {
	case "up":
		if index > 0 {
			neighbor = index - 1
		}
	case "down":
		if index < len(fields)-1 {
			neighbor = index + 1
		}
	default:
		return fmt.Errorf("invalid move direction %q", direction)
	}
	if neighbor == index {
		return nil
	}
	firstPos := fields[index].Position
	secondPos := fields[neighbor].Position
	if _, err := r.storage.Exec(ctx, `
		UPDATE ext_custom_objects.fields SET position = $1 WHERE id = $2 AND workspace_id = $3`,
		secondPos, fields[index].ID, workspaceID); err != nil {
		return fmt.Errorf("move custom field: %w", err)
	}
	if _, err := r.storage.Exec(ctx, `
		UPDATE ext_custom_objects.fields SET position = $1 WHERE id = $2 AND workspace_id = $3`,
		firstPos, fields[neighbor].ID, workspaceID); err != nil {
		return fmt.Errorf("move custom field neighbor: %w", err)
	}
	return nil
}

func (r *postgresRepository) GetRecord(ctx context.Context, workspaceID, objectID, recordID string) (Record, error) {
	var record Record
	var rawData []byte
	err := r.storage.QueryRow(ctx, `
		SELECT r.id::text, r.workspace_id::text, r.object_id::text, r.data, r.created_at, r.updated_at
		FROM ext_custom_objects.records r
		JOIN ext_custom_objects.objects o
		  ON o.id = r.object_id AND o.workspace_id = r.workspace_id
		WHERE r.id = $3 AND r.object_id = $2 AND r.workspace_id = $1`,
		workspaceID, objectID, recordID).Scan(
		&record.ID, &record.WorkspaceID, &record.ObjectID, &rawData,
		&record.CreatedAt, &record.UpdatedAt,
	)
	if err != nil {
		if mapped := lookupError(err); mapped != nil {
			return Record{}, mapped
		}
		return Record{}, fmt.Errorf("get custom record: %w", err)
	}
	record.Data = map[string]any{}
	if len(rawData) > 0 {
		if err := json.Unmarshal(rawData, &record.Data); err != nil {
			return Record{}, fmt.Errorf("decode custom record data: %w", err)
		}
	}
	return record, nil
}

func (r *postgresRepository) UpdateRecord(ctx context.Context, workspaceID, objectID, recordID string, data map[string]any) (Record, error) {
	if data == nil {
		data = map[string]any{}
	}
	rawData, err := json.Marshal(data)
	if err != nil {
		return Record{}, fmt.Errorf("encode record data: %w", err)
	}
	var record Record
	var storedData []byte
	err = r.storage.QueryRow(ctx, `
		UPDATE ext_custom_objects.records
		SET data = $4::jsonb, updated_at = now()
		WHERE id = $3 AND object_id = $2 AND workspace_id = $1
		RETURNING id::text, workspace_id::text, object_id::text, data, created_at, updated_at`,
		workspaceID, objectID, recordID, string(rawData)).Scan(
		&record.ID, &record.WorkspaceID, &record.ObjectID, &storedData,
		&record.CreatedAt, &record.UpdatedAt,
	)
	if err != nil {
		if mapped := lookupError(err); mapped != nil {
			return Record{}, mapped
		}
		return Record{}, fmt.Errorf("update custom record: %w", err)
	}
	record.Data = map[string]any{}
	if len(storedData) > 0 {
		if err := json.Unmarshal(storedData, &record.Data); err != nil {
			return Record{}, fmt.Errorf("decode custom record data: %w", err)
		}
	}
	return record, nil
}
