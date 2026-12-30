package store

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"strings"

	"github.com/jackc/pgx/v5"
)

var (
	ErrDuplicateCustomField = errors.New("a custom field with that label already exists")
	ErrInvalidCustomField   = errors.New("invalid custom field")
)

var ValidCustomFieldEntities = map[string]bool{
	"company":     true,
	"person":      true,
	"opportunity": true,
}

var ValidCustomFieldTypes = map[string]bool{
	"text":     true,
	"number":   true,
	"date":     true,
	"checkbox": true,
	"select":   true,
}

type CustomFieldDefinition struct {
	ID         string
	EntityType string
	Label      string
	Key        string
	FieldType  string
	Options    []string
	Position   int
}

const customFieldColumns = `id::text, entity_type, label, field_key, field_type, options, position`

func scanCustomField(row rowScanner) (CustomFieldDefinition, error) {
	var def CustomFieldDefinition
	var rawOptions []byte
	if err := row.Scan(&def.ID, &def.EntityType, &def.Label, &def.Key, &def.FieldType, &rawOptions, &def.Position); err != nil {
		return CustomFieldDefinition{}, err
	}
	if len(rawOptions) > 0 {
		if err := json.Unmarshal(rawOptions, &def.Options); err != nil {
			return CustomFieldDefinition{}, fmt.Errorf("decode custom field options: %w", err)
		}
	}
	if def.Options == nil {
		def.Options = []string{}
	}
	return def, nil
}

// ListCustomFields returns definitions for one entity type, or all entities when
// entityType is empty, ordered by entity type and position.
func (s *Store) ListCustomFields(ctx context.Context, workspaceID, entityType string) ([]CustomFieldDefinition, error) {
	query := `SELECT ` + customFieldColumns + ` FROM custom_field_definitions WHERE workspace_id = $1`
	args := []any{workspaceID}
	if entityType != "" {
		args = append(args, entityType)
		query += ` AND entity_type = $2`
	}
	query += ` ORDER BY entity_type, position, created_at`
	rows, err := s.pool.Query(ctx, query, args...)
	if err != nil {
		return nil, fmt.Errorf("list custom fields: %w", err)
	}
	defer rows.Close()

	defs := make([]CustomFieldDefinition, 0)
	for rows.Next() {
		def, err := scanCustomField(rows)
		if err != nil {
			return nil, err
		}
		defs = append(defs, def)
	}
	return defs, rows.Err()
}

func (s *Store) CreateCustomField(ctx context.Context, workspaceID, entityType, label, fieldType string, options []string) (CustomFieldDefinition, error) {
	if !ValidCustomFieldEntities[entityType] || !ValidCustomFieldTypes[fieldType] {
		return CustomFieldDefinition{}, ErrInvalidCustomField
	}
	if fieldType != "select" {
		options = []string{}
	}
	if options == nil {
		options = []string{}
	}
	optionsJSON, err := json.Marshal(options)
	if err != nil {
		return CustomFieldDefinition{}, err
	}

	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return CustomFieldDefinition{}, err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	var labelTaken bool
	if err := tx.QueryRow(ctx, `
		SELECT EXISTS (
			SELECT 1 FROM custom_field_definitions
			WHERE workspace_id = $1 AND entity_type = $2 AND lower(label) = lower($3)
		)`, workspaceID, entityType, label).Scan(&labelTaken); err != nil {
		return CustomFieldDefinition{}, fmt.Errorf("check custom field label: %w", err)
	}
	if labelTaken {
		return CustomFieldDefinition{}, ErrDuplicateCustomField
	}

	base := strings.ReplaceAll(slugify(label), "-", "_")
	if base == "" {
		base = "field"
	}
	key := base
	for suffix := 2; ; suffix++ {
		var keyTaken bool
		if err := tx.QueryRow(ctx, `
			SELECT EXISTS (
				SELECT 1 FROM custom_field_definitions
				WHERE workspace_id = $1 AND entity_type = $2 AND field_key = $3
			)`, workspaceID, entityType, key).Scan(&keyTaken); err != nil {
			return CustomFieldDefinition{}, fmt.Errorf("check custom field key: %w", err)
		}
		if !keyTaken {
			break
		}
		key = fmt.Sprintf("%s_%d", base, suffix)
	}

	def, err := scanCustomField(tx.QueryRow(ctx, `
		INSERT INTO custom_field_definitions (workspace_id, entity_type, label, field_key, field_type, options, position)
		VALUES ($1, $2, $3, $4, $5, $6::jsonb,
		        COALESCE((SELECT MAX(position) FROM custom_field_definitions WHERE workspace_id = $1 AND entity_type = $2), 0) + 1)
		RETURNING `+customFieldColumns,
		workspaceID, entityType, label, key, fieldType, string(optionsJSON)))
	if err != nil {
		if isUniqueViolation(err) {
			return CustomFieldDefinition{}, ErrDuplicateCustomField
		}
		return CustomFieldDefinition{}, fmt.Errorf("create custom field: %w", err)
	}
	if err := tx.Commit(ctx); err != nil {
		return CustomFieldDefinition{}, err
	}
	return def, nil
}

// DeleteCustomField removes the definition and the matching value from every
// record of that entity type. Unknown IDs or other workspaces return ErrNotFound.
func (s *Store) DeleteCustomField(ctx context.Context, workspaceID, id string) error {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback(ctx) }()

	var entityType, key string
	err = tx.QueryRow(ctx, `
		SELECT entity_type, field_key FROM custom_field_definitions
		WHERE id = $1 AND workspace_id = $2 FOR UPDATE`, id, workspaceID).Scan(&entityType, &key)
	if errors.Is(err, pgx.ErrNoRows) {
		return ErrNotFound
	}
	if err != nil {
		return fmt.Errorf("load custom field: %w", err)
	}
	if _, err := tx.Exec(ctx, `DELETE FROM custom_field_definitions WHERE id = $1 AND workspace_id = $2`, id, workspaceID); err != nil {
		return fmt.Errorf("delete custom field: %w", err)
	}
	var table string
	switch entityType {
	case "company":
		table = "companies"
	case "person":
		table = "people"
	case "opportunity":
		table = "opportunities"
	default:
		return ErrInvalidCustomField
	}
	if _, err := tx.Exec(ctx, `UPDATE `+table+` SET custom_fields = custom_fields - $2, updated_at = now() WHERE workspace_id = $1`, workspaceID, key); err != nil {
		return fmt.Errorf("remove custom field values: %w", err)
	}
	return tx.Commit(ctx)
}
