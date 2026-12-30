package web

import (
	"context"
	"fmt"
	"math"
	"net/http"
	"strconv"
	"strings"
	"time"

	"github.com/driver005/manja/internal/store"
)

var customFieldEntityOrder = []string{"company", "person", "opportunity"}

func hasCustomFields(groups []CustomFieldGroup) bool {
	for _, group := range groups {
		if len(group.Fields) > 0 {
			return true
		}
	}
	return false
}

func customFieldEntityLabel(entity string) string {
	switch entity {
	case "company":
		return "Company"
	case "person":
		return "Person"
	case "opportunity":
		return "Opportunity"
	default:
		return entity
	}
}

func customFieldTypeLabel(fieldType string) string {
	switch fieldType {
	case "text":
		return "Text"
	case "number":
		return "Number"
	case "date":
		return "Date"
	case "checkbox":
		return "Checkbox"
	case "select":
		return "Dropdown"
	default:
		return fieldType
	}
}

func splitFieldOptions(raw string) []string {
	raw = strings.ReplaceAll(raw, "\r\n", "\n")
	raw = strings.ReplaceAll(raw, "\n", ",")
	parts := strings.Split(raw, ",")
	options := make([]string, 0, len(parts))
	seen := map[string]bool{}
	for _, part := range parts {
		option := strings.TrimSpace(part)
		if option == "" {
			continue
		}
		key := strings.ToLower(option)
		if seen[key] {
			continue
		}
		seen[key] = true
		options = append(options, option)
	}
	return options
}

func customFieldInputsFromValues(defs []store.CustomFieldDefinition, values map[string]any) []CustomFieldInput {
	inputs := make([]CustomFieldInput, 0, len(defs))
	for _, def := range defs {
		input := CustomFieldInput{
			Key: def.Key, Label: def.Label, FieldType: def.FieldType, Options: def.Options,
		}
		if value, ok := values[def.Key]; ok {
			switch def.FieldType {
			case "checkbox":
				if flag, ok := value.(bool); ok {
					input.Checked = flag
				}
			case "number":
				if number, ok := value.(float64); ok {
					input.Value = strconv.FormatFloat(number, 'f', -1, 64)
				} else {
					input.Value = fmt.Sprint(value)
				}
			default:
				input.Value = fmt.Sprint(value)
			}
		}
		inputs = append(inputs, input)
	}
	return inputs
}

func customFieldInputsFromRequest(r *http.Request, defs []store.CustomFieldDefinition, errs map[string]string) []CustomFieldInput {
	inputs := make([]CustomFieldInput, 0, len(defs))
	for _, def := range defs {
		raw := strings.TrimSpace(r.PostFormValue("cf_" + def.Key))
		input := CustomFieldInput{
			Key: def.Key, Label: def.Label, FieldType: def.FieldType, Options: def.Options,
			Value: raw, Checked: r.PostFormValue("cf_"+def.Key) != "", Error: errs["cf_"+def.Key],
		}
		inputs = append(inputs, input)
	}
	return inputs
}

// parseCustomFields validates submitted values against the workspace definitions
// and returns the JSON object persisted on the record.
func parseCustomFields(r *http.Request, defs []store.CustomFieldDefinition, errs map[string]string) map[string]any {
	values := make(map[string]any, len(defs))
	for _, def := range defs {
		raw := strings.TrimSpace(r.PostFormValue("cf_" + def.Key))
		errorKey := "cf_" + def.Key
		switch def.FieldType {
		case "checkbox":
			values[def.Key] = r.PostFormValue("cf_"+def.Key) != ""
		case "number":
			if raw == "" {
				continue
			}
			cleaned := strings.ReplaceAll(raw, ",", "")
			number, err := strconv.ParseFloat(cleaned, 64)
			if err != nil || math.IsNaN(number) || math.IsInf(number, 0) || math.Abs(number) > 1_000_000_000_000 {
				errs[errorKey] = "Enter a valid number."
				continue
			}
			values[def.Key] = number
		case "date":
			if raw == "" {
				continue
			}
			parsed, err := time.Parse("2006-01-02", raw)
			if err != nil {
				errs[errorKey] = "Enter a valid date."
				continue
			}
			values[def.Key] = parsed.Format("2006-01-02")
		case "select":
			if raw == "" {
				continue
			}
			valid := false
			for _, option := range def.Options {
				if option == raw {
					valid = true
					break
				}
			}
			if !valid {
				errs[errorKey] = "Choose one of the listed options."
				continue
			}
			values[def.Key] = raw
		default:
			if raw == "" {
				continue
			}
			if len([]rune(raw)) > 1000 {
				errs[errorKey] = "Keep this value under 1,000 characters."
				continue
			}
			values[def.Key] = raw
		}
	}
	return values
}

func customFieldViews(defs []store.CustomFieldDefinition, values map[string]any) []CustomFieldView {
	views := make([]CustomFieldView, 0, len(defs))
	for _, def := range defs {
		view := CustomFieldView{Key: def.Key, Label: def.Label}
		value, ok := values[def.Key]
		if !ok || value == nil {
			views = append(views, view)
			continue
		}
		switch def.FieldType {
		case "checkbox":
			flag, _ := value.(bool)
			view.IsBool = true
			view.IsTrue = flag
			if flag {
				view.Value = "Yes"
			} else {
				view.Value = "No"
			}
		case "number":
			if number, ok := value.(float64); ok {
				view.Value = formatCustomNumber(number)
			} else {
				view.Value = fmt.Sprint(value)
			}
		case "date":
			if parsed, err := time.Parse("2006-01-02", fmt.Sprint(value)); err == nil {
				view.Value = parsed.Format("Jan 2, 2006")
			} else {
				view.Value = fmt.Sprint(value)
			}
		default:
			view.Value = fmt.Sprint(value)
		}
		views = append(views, view)
	}
	return views
}

func formatCustomNumber(number float64) string {
	if math.Trunc(number) == number && math.Abs(number) < 1e15 {
		return formatThousands(int64(number))
	}
	return strconv.FormatFloat(number, 'f', 2, 64)
}

func validateCustomFieldDefinition(entity, label, fieldType, optionsRaw string) ([]string, string) {
	if !store.ValidCustomFieldEntities[entity] {
		return nil, "Choose a record type."
	}
	label = strings.TrimSpace(label)
	if label == "" {
		return nil, "Field label is required."
	}
	if len([]rune(label)) > 80 {
		return nil, "Keep the field label under 80 characters."
	}
	if !store.ValidCustomFieldTypes[fieldType] {
		return nil, "Choose a field type."
	}
	if fieldType != "select" {
		return []string{}, ""
	}
	options := splitFieldOptions(optionsRaw)
	if len(options) == 0 {
		return nil, "Add at least one dropdown option, separated by commas."
	}
	if len(options) > 30 {
		return nil, "Keep dropdown options to 30 or fewer."
	}
	for _, option := range options {
		if len([]rune(option)) > 80 {
			return nil, "Keep each dropdown option under 80 characters."
		}
	}
	return options, ""
}

func (s *Server) customFieldDefs(r *http.Request, entity string) ([]store.CustomFieldDefinition, error) {
	auth, _ := authFrom(r)
	return s.store.ListCustomFields(r.Context(), auth.Identity.Workspace.ID, entity)
}

func (s *Server) loadCustomFieldGroups(ctx context.Context, workspaceID string) ([]CustomFieldGroup, error) {
	defs, err := s.store.ListCustomFields(ctx, workspaceID, "")
	if err != nil {
		return nil, err
	}
	byEntity := make(map[string][]store.CustomFieldDefinition, len(customFieldEntityOrder))
	for _, def := range defs {
		byEntity[def.EntityType] = append(byEntity[def.EntityType], def)
	}
	groups := make([]CustomFieldGroup, 0, len(customFieldEntityOrder))
	for _, entity := range customFieldEntityOrder {
		groups = append(groups, CustomFieldGroup{
			EntityType:  entity,
			EntityLabel: customFieldEntityLabel(entity),
			Fields:      byEntity[entity],
		})
	}
	return groups, nil
}
