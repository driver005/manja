package extensionhost

import (
	"context"
	"errors"
	"fmt"
	"math"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"

	"github.com/driver005/manja/internal/store"
	"github.com/driver005/manja/pkg/extension"
)

const maxCustomObjectTextLength = 1000

func mapCustomObjectNotFound(err error, message string) error {
	if err == nil {
		return nil
	}
	if errors.Is(err, store.ErrNotFound) {
		return fmt.Errorf("%w: %s", extension.ErrNotFound, message)
	}
	return err
}

func platformFieldToExtension(field store.PlatformCustomObjectField) extension.CustomObjectField {
	options := field.Options
	if options == nil {
		options = []string{}
	}
	return extension.CustomObjectField{
		ID: field.ID, ObjectID: field.ObjectID, Name: field.Name, Key: field.FieldKey,
		Type: field.FieldType, Options: options, Required: field.Required, Position: field.Position,
	}
}

func platformObjectToExtension(object store.PlatformCustomObject) extension.CustomObject {
	fields := make([]extension.CustomObjectField, 0, len(object.Fields))
	for _, field := range object.Fields {
		fields = append(fields, platformFieldToExtension(field))
	}
	return extension.CustomObject{
		ID: object.ID, Name: object.Name, Slug: object.Slug, RecordCount: object.RecordCount,
		Fields: fields, CreatedAt: object.CreatedAt, UpdatedAt: object.UpdatedAt,
	}
}

func platformRecordToExtension(record store.PlatformCustomObjectRecord) extension.CustomObjectRecord {
	data := record.Data
	if data == nil {
		data = map[string]any{}
	}
	return extension.CustomObjectRecord{
		ID: record.ID, ObjectID: record.ObjectID, ObjectSlug: record.ObjectSlug,
		Data: data, CreatedAt: record.CreatedAt, UpdatedAt: record.UpdatedAt,
	}
}

func customObjectFieldError(field store.PlatformCustomObjectField, message string) error {
	name := field.Name
	if strings.TrimSpace(name) == "" {
		name = field.FieldKey
	}
	return fmt.Errorf("%w: %s: %s", extension.ErrInvalidInput, name, message)
}

func validateCustomObjectValue(field store.PlatformCustomObjectField, raw any, present bool) (any, error) {
	if !present {
		raw = nil
	}
	switch field.FieldType {
	case "text":
		value := ""
		if raw != nil {
			text, ok := raw.(string)
			if !ok {
				return nil, customObjectFieldError(field, "must be text")
			}
			value = strings.TrimSpace(text)
		}
		if field.Required && value == "" {
			return nil, customObjectFieldError(field, "this field is required")
		}
		if utf8.RuneCountInString(value) > maxCustomObjectTextLength {
			return nil, customObjectFieldError(field, fmt.Sprintf("keep this value under %d characters", maxCustomObjectTextLength))
		}
		return value, nil

	case "number":
		if raw == nil {
			if field.Required {
				return nil, customObjectFieldError(field, "this field is required")
			}
			return nil, nil
		}
		var number float64
		if text, ok := raw.(string); ok {
			text = strings.TrimSpace(text)
			if text == "" {
				if field.Required {
					return nil, customObjectFieldError(field, "this field is required")
				}
				return nil, nil
			}
			parsed, err := strconv.ParseFloat(text, 64)
			if err != nil {
				return nil, customObjectFieldError(field, "enter a valid number")
			}
			number = parsed
		} else {
			parsed, ok := normalizeNumber(raw)
			if !ok {
				return nil, customObjectFieldError(field, "must be a number")
			}
			number = parsed
		}
		if math.IsNaN(number) || math.IsInf(number, 0) {
			return nil, customObjectFieldError(field, "enter a valid number")
		}
		return number, nil

	case "date":
		value := ""
		if raw != nil {
			text, ok := raw.(string)
			if !ok {
				return nil, customObjectFieldError(field, "must be a date in YYYY-MM-DD format")
			}
			value = strings.TrimSpace(text)
		}
		if value == "" {
			if field.Required {
				return nil, customObjectFieldError(field, "this field is required")
			}
			return "", nil
		}
		if len(value) != 10 {
			return nil, customObjectFieldError(field, "enter a valid date in YYYY-MM-DD format")
		}
		if _, err := time.Parse("2006-01-02", value); err != nil {
			return nil, customObjectFieldError(field, "enter a valid date in YYYY-MM-DD format")
		}
		return value, nil

	case "checkbox":
		checked := false
		if raw != nil {
			switch typed := raw.(type) {
			case bool:
				checked = typed
			case string:
				switch strings.ToLower(strings.TrimSpace(typed)) {
				case "", "0", "false", "no":
					checked = false
				case "1", "true", "yes":
					checked = true
				default:
					return nil, customObjectFieldError(field, "checkbox values must be true or false")
				}
			default:
				if number, ok := normalizeNumber(raw); ok {
					switch number {
					case 0:
						checked = false
					case 1:
						checked = true
					default:
						return nil, customObjectFieldError(field, "checkbox values must be true or false")
					}
				} else {
					return nil, customObjectFieldError(field, "must be a checkbox value")
				}
			}
		}
		if field.Required && !checked {
			return nil, customObjectFieldError(field, "this checkbox must be checked")
		}
		return checked, nil

	case "select":
		value := ""
		if raw != nil {
			text, ok := raw.(string)
			if !ok {
				return nil, customObjectFieldError(field, "must be text")
			}
			value = strings.TrimSpace(text)
		}
		if value == "" {
			if field.Required {
				return nil, customObjectFieldError(field, "this field is required")
			}
			return "", nil
		}
		for _, option := range field.Options {
			if option == value {
				return value, nil
			}
		}
		return nil, customObjectFieldError(field, "choose one of the available options")

	default:
		return nil, customObjectFieldError(field, "unsupported field type")
	}
}

func validateCustomObjectRecord(fields []store.PlatformCustomObjectField, data map[string]any) (map[string]any, error) {
	if data == nil {
		data = map[string]any{}
	}
	known := make(map[string]bool, len(fields))
	for _, field := range fields {
		known[field.FieldKey] = true
	}
	for key := range data {
		if !known[key] {
			return nil, fmt.Errorf("%w: unknown field %q", extension.ErrInvalidInput, key)
		}
	}
	normalized := make(map[string]any, len(fields))
	for _, field := range fields {
		raw, present := data[field.FieldKey]
		value, err := validateCustomObjectValue(field, raw, present)
		if err != nil {
			return nil, err
		}
		normalized[field.FieldKey] = value
	}
	return normalized, nil
}

func (h *Host) ListCustomObjects(ctx context.Context, workspaceID string) ([]extension.CustomObject, error) {
	objects, err := h.store.ListPlatformCustomObjects(ctx, workspaceID)
	if err != nil {
		return nil, mapCustomObjectNotFound(err, "custom object not found")
	}
	result := make([]extension.CustomObject, 0, len(objects))
	for _, object := range objects {
		result = append(result, platformObjectToExtension(object))
	}
	return result, nil
}

func (h *Host) resolveCustomObject(ctx context.Context, workspaceID, object string) (store.PlatformCustomObject, error) {
	object = strings.TrimSpace(object)
	if object == "" {
		return store.PlatformCustomObject{}, fmt.Errorf("%w: custom object not found", extension.ErrNotFound)
	}
	resolved, err := h.store.GetPlatformCustomObject(ctx, workspaceID, object)
	if err != nil {
		return store.PlatformCustomObject{}, mapCustomObjectNotFound(err, "custom object not found")
	}
	return resolved, nil
}

func (h *Host) ListCustomObjectRecords(ctx context.Context, workspaceID, object string, limit int) ([]extension.CustomObjectRecord, error) {
	resolved, err := h.resolveCustomObject(ctx, workspaceID, object)
	if err != nil {
		return nil, err
	}
	records, err := h.store.ListPlatformCustomObjectRecords(ctx, workspaceID, resolved.ID, limit)
	if err != nil {
		return nil, mapCustomObjectNotFound(err, "custom object not found")
	}
	result := make([]extension.CustomObjectRecord, 0, len(records))
	for _, record := range records {
		result = append(result, platformRecordToExtension(record))
	}
	return result, nil
}

func (h *Host) GetCustomObjectRecord(ctx context.Context, workspaceID, object, recordID string) (extension.CustomObjectRecord, error) {
	resolved, err := h.resolveCustomObject(ctx, workspaceID, object)
	if err != nil {
		return extension.CustomObjectRecord{}, err
	}
	record, err := h.store.GetPlatformCustomObjectRecord(ctx, workspaceID, resolved.ID, strings.TrimSpace(recordID))
	if err != nil {
		return extension.CustomObjectRecord{}, mapCustomObjectNotFound(err, "record not found")
	}
	return platformRecordToExtension(record), nil
}

func (h *Host) CreateCustomObjectRecord(ctx context.Context, workspaceID, object string, data map[string]any) (extension.CustomObjectRecord, error) {
	resolved, err := h.resolveCustomObject(ctx, workspaceID, object)
	if err != nil {
		return extension.CustomObjectRecord{}, err
	}
	normalized, err := validateCustomObjectRecord(resolved.Fields, data)
	if err != nil {
		return extension.CustomObjectRecord{}, err
	}
	record, err := h.store.CreatePlatformCustomObjectRecord(ctx, workspaceID, resolved.ID, normalized)
	if err != nil {
		return extension.CustomObjectRecord{}, mapCustomObjectNotFound(err, "custom object not found")
	}
	return platformRecordToExtension(record), nil
}

func (h *Host) UpdateCustomObjectRecord(ctx context.Context, workspaceID, object, recordID string, data map[string]any) (extension.CustomObjectRecord, error) {
	resolved, err := h.resolveCustomObject(ctx, workspaceID, object)
	if err != nil {
		return extension.CustomObjectRecord{}, err
	}
	existing, err := h.store.GetPlatformCustomObjectRecord(ctx, workspaceID, resolved.ID, strings.TrimSpace(recordID))
	if err != nil {
		return extension.CustomObjectRecord{}, mapCustomObjectNotFound(err, "record not found")
	}
	known := make(map[string]bool, len(resolved.Fields))
	for _, field := range resolved.Fields {
		known[field.FieldKey] = true
	}
	merged := make(map[string]any, len(existing.Data)+len(data))
	for key, value := range existing.Data {
		if known[key] {
			merged[key] = value
		}
	}
	for key, value := range data {
		merged[key] = value
	}
	normalized, err := validateCustomObjectRecord(resolved.Fields, merged)
	if err != nil {
		return extension.CustomObjectRecord{}, err
	}
	record, err := h.store.UpdatePlatformCustomObjectRecord(ctx, workspaceID, resolved.ID, existing.ID, normalized)
	if err != nil {
		return extension.CustomObjectRecord{}, mapCustomObjectNotFound(err, "record not found")
	}
	return platformRecordToExtension(record), nil
}

func (h *Host) DeleteCustomObjectRecord(ctx context.Context, workspaceID, object, recordID string) error {
	resolved, err := h.resolveCustomObject(ctx, workspaceID, object)
	if err != nil {
		return err
	}
	err = h.store.DeletePlatformCustomObjectRecord(ctx, workspaceID, resolved.ID, strings.TrimSpace(recordID))
	return mapCustomObjectNotFound(err, "record not found")
}
