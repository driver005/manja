package customobjects

import (
	"fmt"
	"math"
	"net/url"
	"regexp"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"
)

const (
	maxNameLength     = 120
	maxSlugLength     = 80
	maxFieldKeyLength = 60
	maxTextLength     = 1000
	maxOptionLength   = 120
	maxSelectOptions  = 100
)

var allowedFieldTypes = []string{"text", "number", "date", "checkbox", "select"}

var (
	slugPattern     = regexp.MustCompile(`^[a-z0-9-]+$`)
	fieldKeyPattern = regexp.MustCompile(`^[a-z][a-z0-9_]*$`)
	datePattern     = regexp.MustCompile(`^\d{4}-\d{2}-\d{2}$`)
)

func validFieldType(fieldType string) bool {
	for _, allowed := range allowedFieldTypes {
		if fieldType == allowed {
			return true
		}
	}
	return false
}

// deriveSlug builds a URL-safe object slug from a display name.
func deriveSlug(name string) string {
	value := strings.ToLower(strings.TrimSpace(name))
	var b strings.Builder
	lastDash := false
	for _, r := range value {
		switch {
		case r >= 'a' && r <= 'z', r >= '0' && r <= '9':
			b.WriteRune(r)
			lastDash = false
		default:
			if b.Len() > 0 && !lastDash {
				b.WriteByte('-')
				lastDash = true
			}
		}
	}
	slug := strings.Trim(b.String(), "-")
	if len(slug) > maxSlugLength {
		slug = strings.TrimRight(slug[:maxSlugLength], "-")
	}
	return slug
}

// deriveFieldKey builds a stable snake_case key from a field label.
func deriveFieldKey(label string) string {
	value := strings.ToLower(strings.TrimSpace(label))
	var b strings.Builder
	lastUnderscore := false
	for _, r := range value {
		switch {
		case r >= 'a' && r <= 'z', r >= '0' && r <= '9':
			b.WriteRune(r)
			lastUnderscore = false
		default:
			if b.Len() > 0 && !lastUnderscore {
				b.WriteByte('_')
				lastUnderscore = true
			}
		}
	}
	key := strings.Trim(b.String(), "_")
	if key == "" {
		return ""
	}
	first := key[0]
	if first >= '0' && first <= '9' {
		prefix := "field_"
		available := maxFieldKeyLength - len(prefix)
		if len(key) > available {
			key = strings.TrimRight(key[:available], "_")
		}
		key = prefix + key
	}
	if len(key) > maxFieldKeyLength {
		key = strings.TrimRight(key[:maxFieldKeyLength], "_")
	}
	return key
}

// validateObjectInput validates object name and slug. An empty slug is derived
// from the name.
func validateObjectInput(rawName, rawSlug string) (name, slug, errMsg string) {
	name = strings.TrimSpace(rawName)
	if name == "" {
		return "", "", "Object name is required."
	}
	if utf8.RuneCountInString(name) > maxNameLength {
		return "", "", fmt.Sprintf("Keep the object name under %d characters.", maxNameLength)
	}
	slug = strings.TrimSpace(rawSlug)
	if slug == "" {
		slug = deriveSlug(name)
		if slug == "" {
			return "", "", "Enter an object name with letters or numbers, or provide a slug."
		}
	}
	if len(slug) > maxSlugLength || !slugPattern.MatchString(slug) || strings.Trim(slug, "-") == "" {
		return "", "", "Slug must use lowercase letters, numbers, and hyphens only (for example, service-tickets)."
	}
	return name, slug, ""
}

// fieldInput is validated metadata for a new field.
type fieldInput struct {
	Name       string
	FieldKey   string
	Type       string
	Options    []string
	Required   bool
	ReadRoles  []string
	WriteRoles []string
}

// parseOptions splits comma-separated select options, trimming blanks and
// removing duplicates while preserving order.
func parseOptions(raw string) ([]string, string) {
	parts := strings.Split(raw, ",")
	options := make([]string, 0, len(parts))
	seen := map[string]bool{}
	for _, part := range parts {
		option := strings.TrimSpace(part)
		if option == "" || seen[option] {
			continue
		}
		if utf8.RuneCountInString(option) > maxOptionLength {
			return nil, fmt.Sprintf("Keep each option under %d characters.", maxOptionLength)
		}
		seen[option] = true
		options = append(options, option)
		if len(options) > maxSelectOptions {
			return nil, fmt.Sprintf("Use at most %d select options.", maxSelectOptions)
		}
	}
	return options, ""
}

func validateFieldInput(rawName, rawType, rawOptions string, required bool) (fieldInput, string) {
	name := strings.TrimSpace(rawName)
	if name == "" {
		return fieldInput{}, "Field name is required."
	}
	if utf8.RuneCountInString(name) > maxNameLength {
		return fieldInput{}, fmt.Sprintf("Keep the field name under %d characters.", maxNameLength)
	}
	fieldType := strings.ToLower(strings.TrimSpace(rawType))
	if !validFieldType(fieldType) {
		return fieldInput{}, "Field type must be one of text, number, date, checkbox, or select."
	}
	fieldKey := deriveFieldKey(name)
	if fieldKey == "" || !fieldKeyPattern.MatchString(fieldKey) {
		return fieldInput{}, "Enter a field name with letters or numbers."
	}
	if fieldKey == "csrf_token" {
		return fieldInput{}, "That field name is reserved. Choose a different name."
	}
	options := []string{}
	if fieldType == "select" {
		var errMsg string
		options, errMsg = parseOptions(rawOptions)
		if errMsg != "" {
			return fieldInput{}, errMsg
		}
		if len(options) == 0 {
			return fieldInput{}, "Select fields need at least one option."
		}
	}
	return fieldInput{
		Name: name, FieldKey: fieldKey, Type: fieldType,
		Options: options, Required: required,
	}, ""
}

// parseRoleList splits a comma-separated role list, trimming blanks and
// removing duplicates while preserving order.
func parseRoleList(raw string) []string {
	parts := strings.Split(raw, ",")
	out := make([]string, 0, len(parts))
	seen := map[string]bool{}
	for _, part := range parts {
		option := strings.TrimSpace(part)
		if option == "" || seen[option] {
			continue
		}
		seen[option] = true
		out = append(out, option)
	}
	return out
}

func parseFormBool(values []string) bool {
	for _, value := range values {
		switch strings.ToLower(strings.TrimSpace(value)) {
		case "1", "true", "on", "yes":
			return true
		}
	}
	return false
}

func firstFormValue(values []string) string {
	if len(values) == 0 {
		return ""
	}
	return values[0]
}

func validDate(value string) bool {
	if !datePattern.MatchString(value) {
		return false
	}
	_, err := time.Parse("2006-01-02", value)
	return err == nil
}

// validateRecord validates submitted record values against field definitions.
// It returns normalized JSON-ready data, per-field errors, and retained raw
// values for re-rendering the form.
func validateRecord(fields []Field, values url.Values) (map[string]any, map[string]string, map[string]string) {
	data := make(map[string]any, len(fields))
	errs := make(map[string]string)
	retained := make(map[string]string, len(fields))

	for _, field := range fields {
		key := field.FieldKey
		rawValues := values[key]
		switch field.FieldType {
		case "text":
			value := strings.TrimSpace(firstFormValue(rawValues))
			retained[key] = value
			switch {
			case field.Required && value == "":
				errs[key] = "This field is required."
			case utf8.RuneCountInString(value) > maxTextLength:
				errs[key] = fmt.Sprintf("Keep this value under %d characters.", maxTextLength)
			}
			data[key] = value
		case "number":
			value := strings.TrimSpace(firstFormValue(rawValues))
			retained[key] = value
			if value == "" {
				if field.Required {
					errs[key] = "This field is required."
				}
				data[key] = nil
				continue
			}
			number, err := strconv.ParseFloat(value, 64)
			if err != nil || math.IsNaN(number) || math.IsInf(number, 0) {
				errs[key] = "Enter a valid number."
				continue
			}
			data[key] = number
		case "date":
			value := strings.TrimSpace(firstFormValue(rawValues))
			retained[key] = value
			if value == "" {
				if field.Required {
					errs[key] = "This field is required."
				}
				data[key] = ""
				continue
			}
			if !validDate(value) {
				errs[key] = "Enter a valid date in YYYY-MM-DD format."
				continue
			}
			data[key] = value
		case "checkbox":
			checked := false
			invalid := false
			for _, raw := range rawValues {
				switch strings.TrimSpace(raw) {
				case "1":
					checked = true
				case "0":
				case "":
				default:
					invalid = true
				}
			}
			if invalid {
				errs[key] = "Checkbox values must be 0 or 1."
			} else if field.Required && !checked {
				errs[key] = "This checkbox must be checked."
			}
			if checked {
				retained[key] = "1"
			} else {
				retained[key] = "0"
			}
			data[key] = checked
		case "select":
			value := strings.TrimSpace(firstFormValue(rawValues))
			retained[key] = value
			if value == "" {
				if field.Required {
					errs[key] = "This field is required."
				}
				data[key] = ""
				continue
			}
			if !containsString(field.Options, value) {
				errs[key] = "Choose one of the available options."
				continue
			}
			data[key] = value
		default:
			errs[key] = "Unsupported field type."
		}
	}
	return data, errs, retained
}

func containsString(values []string, target string) bool {
	for _, value := range values {
		if value == target {
			return true
		}
	}
	return false
}

func formatRecordValue(field Field, value any) string {
	if value == nil {
		return ""
	}
	switch field.FieldType {
	case "checkbox":
		switch typed := value.(type) {
		case bool:
			if typed {
				return "Yes"
			}
			return "No"
		case string:
			if typed == "1" || strings.EqualFold(typed, "true") {
				return "Yes"
			}
			return "No"
		}
	case "number":
		switch typed := value.(type) {
		case float64:
			return strconv.FormatFloat(typed, 'f', -1, 64)
		case float32:
			return strconv.FormatFloat(float64(typed), 'f', -1, 32)
		case int:
			return strconv.Itoa(typed)
		case int64:
			return strconv.FormatInt(typed, 10)
		}
	}
	if text, ok := value.(string); ok {
		return text
	}
	return fmt.Sprint(value)
}
