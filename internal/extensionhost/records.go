package extensionhost

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"net/mail"
	"strings"
	"time"

	"github.com/jackc/pgx/v5/pgconn"

	"github.com/driver005/manja/internal/store"
	"github.com/driver005/manja/pkg/extension"
)

var recordAllowedFields = map[extension.RecordKind]map[string]bool{
	extension.RecordCompany: {
		"name": true, "domain": true, "industry": true, "employees": true,
		"city": true, "country": true, "description": true, "custom_fields": true,
	},
	extension.RecordPerson: {
		"first_name": true, "last_name": true, "email": true, "phone": true,
		"job_title": true, "company_id": true, "city": true, "country": true,
		"description": true, "custom_fields": true,
	},
	extension.RecordOpportunity: {
		"name": true, "amount": true, "currency": true, "close_date": true,
		"company_id": true, "contact_id": true, "stage_id": true, "owner_id": true,
		"description": true, "custom_fields": true,
	},
}

func invalidRecord(format string, args ...any) error {
	return fmt.Errorf("%w: %s", extension.ErrInvalidInput, fmt.Sprintf(format, args...))
}

func normalizeStringField(key string, value any) (string, error) {
	if value == nil {
		return "", nil
	}
	text, ok := value.(string)
	if !ok {
		return "", invalidRecord("%s must be a string", key)
	}
	return strings.TrimSpace(text), nil
}

func normalizeIDField(key string, value any) (string, error) {
	text, err := normalizeStringField(key, value)
	if err != nil {
		return "", err
	}
	if len(text) > 200 {
		return "", invalidRecord("%s is too long", key)
	}
	return text, nil
}

func normalizeNumber(value any) (float64, bool) {
	switch typed := value.(type) {
	case float64:
		return typed, true
	case float32:
		return float64(typed), true
	case int:
		return float64(typed), true
	case int32:
		return float64(typed), true
	case int64:
		return float64(typed), true
	case json.Number:
		parsed, err := typed.Float64()
		return parsed, err == nil
	default:
		return 0, false
	}
}

func normalizeEmployees(value any) (int, error) {
	if value == nil {
		return 0, nil
	}
	number, ok := normalizeNumber(value)
	if !ok || math.IsNaN(number) || math.IsInf(number, 0) || math.Trunc(number) != number ||
		number < 0 || number > 10_000_000 {
		return 0, invalidRecord("employees must be a whole number between 0 and 10000000")
	}
	return int(number), nil
}

func normalizeAmount(value any) (float64, error) {
	if value == nil {
		return 0, nil
	}
	number, ok := normalizeNumber(value)
	if !ok || math.IsNaN(number) || math.IsInf(number, 0) || number < 0 || number > 1_000_000_000_000 {
		return 0, invalidRecord("amount must be a number of zero or more")
	}
	return math.Round(number*100) / 100, nil
}

func normalizeCurrency(value any) (string, error) {
	text, err := normalizeStringField("currency", value)
	if err != nil {
		return "", err
	}
	text = strings.ToUpper(text)
	if text == "" {
		return "USD", nil
	}
	if len(text) != 3 || strings.IndexFunc(text, func(r rune) bool { return r < 'A' || r > 'Z' }) != -1 {
		return "", invalidRecord("currency must be a three-letter currency code")
	}
	return text, nil
}

func normalizeCloseDate(value any) (string, error) {
	text, err := normalizeStringField("close_date", value)
	if err != nil {
		return "", err
	}
	if text == "" {
		return "", nil
	}
	parsed, err := time.Parse("2006-01-02", text)
	if err != nil {
		return "", invalidRecord("close_date must be formatted YYYY-MM-DD")
	}
	return parsed.Format("2006-01-02"), nil
}

func normalizeCustomFields(value any) (map[string]any, error) {
	if value == nil {
		return map[string]any{}, nil
	}
	fields, ok := value.(map[string]any)
	if !ok {
		return nil, invalidRecord("custom_fields must be an object")
	}
	copied := make(map[string]any, len(fields))
	for key, item := range fields {
		copied[key] = item
	}
	return copied, nil
}

func validRecordEmail(value string) bool {
	if value == "" {
		return true
	}
	address, err := mail.ParseAddress(value)
	if err != nil || address.Address != value {
		return false
	}
	at := strings.LastIndex(value, "@")
	return at > 0 && strings.Contains(value[at+1:], ".") && !strings.ContainsAny(value, " \t\r\n")
}

func normalizeRecordField(kind extension.RecordKind, key string, value any) (any, error) {
	if !recordAllowedFields[kind][key] {
		return nil, invalidRecord("field %q is not allowed for %s", key, kind)
	}
	switch key {
	case "employees":
		return normalizeEmployees(value)
	case "amount":
		return normalizeAmount(value)
	case "currency":
		return normalizeCurrency(value)
	case "close_date":
		return normalizeCloseDate(value)
	case "custom_fields":
		return normalizeCustomFields(value)
	case "company_id", "contact_id", "stage_id", "owner_id":
		return normalizeIDField(key, value)
	default:
		return normalizeStringField(key, value)
	}
}

func mergeRecordFields(kind extension.RecordKind, current map[string]any, patch map[string]any) (map[string]any, error) {
	if patch == nil {
		return nil, invalidRecord("request body must be a JSON object")
	}
	merged := make(map[string]any, len(current)+len(patch))
	for key, value := range current {
		merged[key] = value
	}
	for key, value := range patch {
		normalized, err := normalizeRecordField(kind, key, value)
		if err != nil {
			return nil, err
		}
		merged[key] = normalized
	}
	return merged, nil
}

func mergedString(fields map[string]any, key string) string {
	value, _ := fields[key].(string)
	return value
}

func mergedMap(fields map[string]any, key string) map[string]any {
	value, _ := fields[key].(map[string]any)
	if value == nil {
		return map[string]any{}
	}
	return value
}

func mergedEmployees(fields map[string]any) int {
	if value, ok := fields["employees"].(int); ok {
		return value
	}
	return 0
}

func mergedAmount(fields map[string]any) float64 {
	if value, ok := fields["amount"].(float64); ok {
		return value
	}
	return 0
}

func parseMergedDate(fields map[string]any, key string) (*time.Time, error) {
	text := mergedString(fields, key)
	if text == "" {
		return nil, nil
	}
	parsed, err := time.Parse("2006-01-02", text)
	if err != nil {
		return nil, invalidRecord("%s must be formatted YYYY-MM-DD", key)
	}
	date := time.Date(parsed.Year(), parsed.Month(), parsed.Day(), 0, 0, 0, 0, time.UTC)
	return &date, nil
}

func isInvalidTextRepresentation(err error) bool {
	var pgErr *pgconn.PgError
	return errors.As(err, &pgErr) && pgErr.Code == "22P02"
}

func mapRecordStoreError(err error, message string) error {
	if err == nil {
		return nil
	}
	if errors.Is(err, store.ErrNotFound) || isInvalidTextRepresentation(err) {
		return fmt.Errorf("%w: %s", extension.ErrNotFound, message)
	}
	return err
}

func relationLookupError(err error, field string) error {
	if errors.Is(err, store.ErrNotFound) || isInvalidTextRepresentation(err) {
		return invalidRecord("%s does not exist in this workspace", field)
	}
	return err
}

// UpdateRecord applies a validated, partial field update to a core record.
func (h *Host) UpdateRecord(ctx context.Context, workspaceID, actorID string, kind extension.RecordKind, id string, fields map[string]any) (extension.Record, error) {
	if _, supported := recordAllowedFields[kind]; !supported {
		return extension.Record{}, invalidRecord("unsupported record kind %q", kind)
	}
	id = strings.TrimSpace(id)
	if id == "" {
		return extension.Record{}, invalidRecord("record id is required")
	}
	current, fetchErr := h.GetRecord(ctx, workspaceID, kind, id)
	if fetchErr != nil {
		return extension.Record{}, mapRecordStoreError(fetchErr, "record not found")
	}
	merged, err := mergeRecordFields(kind, current.Fields, fields)
	if err != nil {
		return extension.Record{}, err
	}
	var updateErr error

	switch kind {
	case extension.RecordCompany:
		name := mergedString(merged, "name")
		if name == "" {
			return extension.Record{}, invalidRecord("name is required")
		}
		if len([]rune(name)) > 160 {
			return extension.Record{}, invalidRecord("name must be under 160 characters")
		}
		domain := mergedString(merged, "domain")
		if len(domain) > 200 || strings.ContainsAny(domain, " /?#") {
			return extension.Record{}, invalidRecord("domain must be a valid hostname")
		}
		if len([]rune(mergedString(merged, "industry"))) > 100 ||
			len([]rune(mergedString(merged, "city"))) > 100 ||
			len([]rune(mergedString(merged, "country"))) > 100 ||
			len([]rune(mergedString(merged, "description"))) > 5000 {
			return extension.Record{}, invalidRecord("one or more company fields exceed the maximum length")
		}
		updateErr = h.store.UpdateCompany(ctx, workspaceID, actorID, id, store.CompanyInput{
			Name: name, Domain: domain, Industry: mergedString(merged, "industry"),
			Employees: mergedEmployees(merged), City: mergedString(merged, "city"),
			Country: mergedString(merged, "country"), Description: mergedString(merged, "description"),
			CustomFields: mergedMap(merged, "custom_fields"),
		})

	case extension.RecordPerson:
		firstName := mergedString(merged, "first_name")
		if firstName == "" {
			return extension.Record{}, invalidRecord("first_name is required")
		}
		email := strings.ToLower(mergedString(merged, "email"))
		if !validRecordEmail(email) {
			return extension.Record{}, invalidRecord("email must be a valid email address")
		}
		if len([]rune(firstName)) > 100 || len([]rune(mergedString(merged, "last_name"))) > 100 ||
			len([]rune(mergedString(merged, "phone"))) > 60 ||
			len([]rune(mergedString(merged, "job_title"))) > 150 ||
			len([]rune(mergedString(merged, "city"))) > 100 ||
			len([]rune(mergedString(merged, "country"))) > 100 ||
			len([]rune(mergedString(merged, "description"))) > 5000 {
			return extension.Record{}, invalidRecord("one or more person fields exceed the maximum length")
		}
		companyID := mergedString(merged, "company_id")
		if companyID != "" {
			if _, lookupErr := h.store.GetCompany(ctx, workspaceID, companyID); lookupErr != nil {
				if err := relationLookupError(lookupErr, "company_id"); err != nil {
					return extension.Record{}, err
				}
			}
		}
		updateErr = h.store.UpdatePerson(ctx, workspaceID, actorID, id, store.PersonInput{
			FirstName: firstName, LastName: mergedString(merged, "last_name"),
			Email: email, Phone: mergedString(merged, "phone"),
			JobTitle: mergedString(merged, "job_title"), CompanyID: companyID,
			City: mergedString(merged, "city"), Country: mergedString(merged, "country"),
			Description:  mergedString(merged, "description"),
			CustomFields: mergedMap(merged, "custom_fields"),
		})

	case extension.RecordOpportunity:
		name := mergedString(merged, "name")
		if name == "" {
			return extension.Record{}, invalidRecord("name is required")
		}
		if len([]rune(name)) > 180 || len([]rune(mergedString(merged, "description"))) > 5000 {
			return extension.Record{}, invalidRecord("one or more opportunity fields exceed the maximum length")
		}
		stageID := mergedString(merged, "stage_id")
		if stageID == "" {
			return extension.Record{}, invalidRecord("stage_id is required")
		}
		stages, listErr := h.store.ListStages(ctx, workspaceID)
		if listErr != nil {
			return extension.Record{}, listErr
		}
		stageFound := false
		for _, stage := range stages {
			if stage.ID == stageID {
				stageFound = true
				break
			}
		}
		if !stageFound {
			return extension.Record{}, invalidRecord("stage_id does not exist in this workspace")
		}
		companyID := mergedString(merged, "company_id")
		if companyID != "" {
			if _, lookupErr := h.store.GetCompany(ctx, workspaceID, companyID); lookupErr != nil {
				if err := relationLookupError(lookupErr, "company_id"); err != nil {
					return extension.Record{}, err
				}
			}
		}
		contactID := mergedString(merged, "contact_id")
		if contactID != "" {
			if _, lookupErr := h.store.GetPerson(ctx, workspaceID, contactID); lookupErr != nil {
				if err := relationLookupError(lookupErr, "contact_id"); err != nil {
					return extension.Record{}, err
				}
			}
		}
		ownerID := mergedString(merged, "owner_id")
		if ownerID != "" {
			exists, memberErr := h.store.WorkspaceUserExists(ctx, workspaceID, ownerID)
			if memberErr != nil {
				return extension.Record{}, memberErr
			}
			if !exists {
				return extension.Record{}, invalidRecord("owner_id is not a member of this workspace")
			}
		}
		closeDate, dateErr := parseMergedDate(merged, "close_date")
		if dateErr != nil {
			return extension.Record{}, dateErr
		}
		updateErr = h.store.UpdateOpportunity(ctx, workspaceID, actorID, id, store.OpportunityInput{
			Name: name, CompanyID: companyID, ContactID: contactID, StageID: stageID,
			Amount: mergedAmount(merged), Currency: mergedString(merged, "currency"),
			CloseDate: closeDate, Description: mergedString(merged, "description"),
			CustomFields: mergedMap(merged, "custom_fields"),
		})
		if updateErr == nil {
			if _, ownerProvided := fields["owner_id"]; ownerProvided {
				if ownerErr := h.store.SetOpportunityOwner(ctx, workspaceID, id, ownerID); ownerErr != nil {
					return extension.Record{}, mapRecordStoreError(ownerErr, "record not found")
				}
			}
		}
	}
	if updateErr != nil {
		if errors.Is(updateErr, store.ErrNotFound) && kind != extension.RecordOpportunity {
			return extension.Record{}, mapRecordStoreError(updateErr, "record not found")
		}
		if errors.Is(updateErr, store.ErrNotFound) {
			return extension.Record{}, invalidRecord("a related record no longer exists")
		}
		return extension.Record{}, updateErr
	}
	updated, err := h.GetRecord(ctx, workspaceID, kind, id)
	if err != nil {
		return extension.Record{}, mapRecordStoreError(err, "record not found")
	}
	return updated, nil
}

// DeleteRecord archives a core record in the workspace.
func (h *Host) DeleteRecord(ctx context.Context, workspaceID, actorID string, kind extension.RecordKind, id string) error {
	id = strings.TrimSpace(id)
	if id == "" {
		return fmt.Errorf("%w: record not found", extension.ErrNotFound)
	}
	var err error
	switch kind {
	case extension.RecordCompany:
		err = h.store.ArchiveCompany(ctx, workspaceID, actorID, id)
	case extension.RecordPerson:
		err = h.store.ArchivePerson(ctx, workspaceID, actorID, id)
	case extension.RecordOpportunity:
		err = h.store.ArchiveOpportunity(ctx, workspaceID, actorID, id)
	default:
		return invalidRecord("unsupported record kind %q", kind)
	}
	return mapRecordStoreError(err, "record not found")
}
