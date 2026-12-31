// Package extensionhost connects compiled extensions to Manja's store and
// delivers durable domain events from the outbox.
package extensionhost

import (
	"context"
	"crypto/sha256"
	"encoding/json"
	"fmt"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"

	"github.com/driver005/manja/internal/store"
	"github.com/driver005/manja/pkg/extension"
)

// Host adapts Manja's workspace-scoped store to the narrow extension contracts.
type Host struct {
	store     *store.Store
	secretKey []byte
}

func NewHost(st *store.Store) *Host {
	return &Host{store: st}
}

func (h *Host) Deps() extension.Deps {
	return extension.Deps{
		Opportunities: h,
		Notes:         h,
		Records:       h,
		RecordWriter:  h,
		CustomObjects: h,
		Activities:    h,
		Jobs:          h,
		Settings:      h,
		Secrets:       h,
		Enablement:    h,
		Storage:       h,
		Now:           time.Now,
	}
}

func (h *Host) ExtensionEnabled(ctx context.Context, workspaceID, extensionID string, defaultEnabled bool) (bool, error) {
	overrides, err := h.store.ListExtensionOverrides(ctx, workspaceID)
	if err != nil {
		return false, err
	}
	if enabled, ok := overrides[extensionID]; ok {
		return enabled, nil
	}
	return defaultEnabled, nil
}

// SetSecretKey enables encrypted extension secret storage. Without a key,
// secret operations return an error instead of storing plaintext.
func (h *Host) SetSecretKey(key string) {
	if key == "" {
		h.secretKey = nil
		return
	}
	sum := sha256.Sum256([]byte(key))
	h.secretKey = sum[:]
}

// Database access is limited by convention to each extension's own schema.
func (h *Host) Exec(ctx context.Context, sql string, args ...any) (pgconn.CommandTag, error) {
	return h.store.DB().Exec(ctx, sql, args...)
}

func (h *Host) Query(ctx context.Context, sql string, args ...any) (pgx.Rows, error) {
	return h.store.DB().Query(ctx, sql, args...)
}

func (h *Host) QueryRow(ctx context.Context, sql string, args ...any) pgx.Row {
	return h.store.DB().QueryRow(ctx, sql, args...)
}

// Settings

func (h *Host) GetSetting(ctx context.Context, workspaceID, extensionID, key string) (json.RawMessage, bool, error) {
	return h.store.GetExtensionSetting(ctx, workspaceID, extensionID, key)
}

func (h *Host) SetSetting(ctx context.Context, workspaceID, extensionID, key string, value any) error {
	raw, err := json.Marshal(value)
	if err != nil {
		return fmt.Errorf("encode extension setting: %w", err)
	}
	return h.store.SetExtensionSetting(ctx, workspaceID, extensionID, key, raw)
}

func (h *Host) DeleteSetting(ctx context.Context, workspaceID, extensionID, key string) error {
	return h.store.DeleteExtensionSetting(ctx, workspaceID, extensionID, key)
}

// Jobs

func (h *Host) Enqueue(ctx context.Context, request extension.JobRequest) error {
	if strings.TrimSpace(request.ExtensionID) == "" || strings.TrimSpace(request.Name) == "" || request.WorkspaceID == "" {
		return fmt.Errorf("job request requires workspace, extension, and name")
	}
	var payload []byte
	if request.Payload != nil {
		encoded, err := json.Marshal(request.Payload)
		if err != nil {
			return fmt.Errorf("encode job payload: %w", err)
		}
		payload = encoded
	}
	return h.store.EnqueueExtensionJob(ctx, request.ExtensionID, request.WorkspaceID, request.Name, payload, request.RunAt, request.IdempotencyKey)
}

// Records

func (h *Host) ListRecords(ctx context.Context, workspaceID string, kind extension.RecordKind, filter extension.RecordFilter) ([]extension.Record, error) {
	records, _, err := h.ListRecordsPaginated(ctx, workspaceID, kind, filter)
	return records, err
}

func (h *Host) ListRecordsPaginated(ctx context.Context, workspaceID string, kind extension.RecordKind, filter extension.RecordFilter) ([]extension.Record, int, error) {
	var allRecords []extension.Record
	switch kind {
	case extension.RecordCompany:
		companies, err := h.store.ListCompanies(ctx, workspaceID, store.CompanyFilter{
			Search:   filter.Search,
			Sort:     filter.Sort,
			Industry: filter.Industry,
			City:     filter.City,
			Country:  filter.Country,
		})
		if err != nil {
			return nil, 0, err
		}
		allRecords = make([]extension.Record, 0, len(companies))
		for _, company := range companies {
			allRecords = append(allRecords, companyRecord(company))
		}
	case extension.RecordPerson:
		people, err := h.store.ListPeople(ctx, workspaceID, store.PersonFilter{
			Search:    filter.Search,
			Sort:      filter.Sort,
			CompanyID: filter.CompanyID,
			City:      filter.City,
			Country:   filter.Country,
			JobTitle:  filter.JobTitle,
		})
		if err != nil {
			return nil, 0, err
		}
		allRecords = make([]extension.Record, 0, len(people))
		for _, person := range people {
			allRecords = append(allRecords, personRecord(person))
		}
	case extension.RecordOpportunity:
		opportunities, err := h.store.ListOpportunities(ctx, workspaceID, store.OpportunityFilter{
			Search:    filter.Search,
			CompanyID: filter.CompanyID,
			StageID:   filter.StageID,
			Status:    filter.Status,
		})
		if err != nil {
			return nil, 0, err
		}
		allRecords = make([]extension.Record, 0, len(opportunities))
		for _, opportunity := range opportunities {
			allRecords = append(allRecords, opportunityRecord(opportunity))
		}
	default:
		return nil, 0, fmt.Errorf("unsupported record kind %q", kind)
	}
	total := len(allRecords)
	start := filter.Offset
	if start > total {
		start = total
	}
	end := total
	if filter.Limit > 0 && start+filter.Limit < end {
		end = start + filter.Limit
	}
	return allRecords[start:end], total, nil
}

func (h *Host) GetRecord(ctx context.Context, workspaceID string, kind extension.RecordKind, id string) (extension.Record, error) {
	switch kind {
	case extension.RecordCompany:
		company, err := h.store.GetCompany(ctx, workspaceID, id)
		if err != nil {
			return extension.Record{}, err
		}
		return companyRecord(company), nil
	case extension.RecordPerson:
		person, err := h.store.GetPerson(ctx, workspaceID, id)
		if err != nil {
			return extension.Record{}, err
		}
		return personRecord(person), nil
	case extension.RecordOpportunity:
		opportunity, err := h.store.GetOpportunity(ctx, workspaceID, id)
		if err != nil {
			return extension.Record{}, err
		}
		return opportunityRecord(opportunity), nil
	default:
		return extension.Record{}, fmt.Errorf("unsupported record kind %q", kind)
	}
}

func (h *Host) AddRecordNoteOnce(ctx context.Context, workspaceID, actorID string, kind extension.RecordKind, id, body, idempotencyKey string) error {
	return h.store.AddRecordNoteOnce(ctx, workspaceID, actorID, string(kind), id, body, idempotencyKey)
}

func (h *Host) CreateTask(ctx context.Context, workspaceID, actorID string, input extension.TaskInput) (string, error) {
	relatedType := input.RelatedType
	if input.RelatedID == "" {
		relatedType = ""
	} else if relatedType == "" {
		relatedType = string(extension.RecordOpportunity)
	}
	return h.store.CreateTask(ctx, workspaceID, actorID, store.TaskInput{
		Title: input.Title, Description: input.Description, DueDate: input.DueDate,
		RelatedType: relatedType, RelatedID: input.RelatedID,
	})
}

func limitRecords(records []extension.Record, limit int) []extension.Record {
	if limit > 0 && len(records) > limit {
		return records[:limit]
	}
	return records
}

func companyRecord(company store.Company) extension.Record {
	return extension.Record{
		ID: company.ID, Kind: extension.RecordCompany, Title: company.Name, Subtitle: company.Industry,
		Fields: map[string]any{
			"name": company.Name, "domain": company.Domain, "industry": company.Industry,
			"employees": company.Employees, "city": company.City, "country": company.Country,
			"description": company.Description, "custom_fields": company.CustomFields,
		},
		CreatedAt: company.CreatedAt, UpdatedAt: company.UpdatedAt,
	}
}

func personRecord(person store.Person) extension.Record {
	return extension.Record{
		ID: person.ID, Kind: extension.RecordPerson, Title: person.FullName(), Subtitle: person.Email,
		Fields: map[string]any{
			"first_name": person.FirstName, "last_name": person.LastName, "email": person.Email,
			"phone": person.Phone, "job_title": person.JobTitle, "company_id": person.CompanyID,
			"company_name": person.CompanyName, "city": person.City, "country": person.Country,
			"description": person.Description, "custom_fields": person.CustomFields,
		},
		CreatedAt: person.CreatedAt, UpdatedAt: person.UpdatedAt,
	}
}

func opportunityRecord(opportunity store.Opportunity) extension.Record {
	fields := map[string]any{
		"name": opportunity.Name, "company_id": opportunity.CompanyID, "company_name": opportunity.CompanyName,
		"contact_id": opportunity.ContactID, "contact_name": opportunity.ContactName,
		"stage_id": opportunity.StageID, "stage_name": opportunity.StageName,
		"stage_is_won": opportunity.StageIsWon, "stage_is_lost": opportunity.StageIsLost,
		"owner_id": opportunity.OwnerID, "owner_name": opportunity.OwnerName,
		"amount": opportunity.Amount, "currency": opportunity.Currency,
		"description": opportunity.Description, "custom_fields": opportunity.CustomFields,
	}
	if opportunity.CloseDate != nil {
		fields["close_date"] = opportunity.CloseDate.Format("2006-01-02")
	} else {
		fields["close_date"] = ""
	}
	return extension.Record{
		ID: opportunity.ID, Kind: extension.RecordOpportunity, Title: opportunity.Name,
		Subtitle: opportunity.StageName, Fields: fields,
		CreatedAt: opportunity.CreatedAt, UpdatedAt: opportunity.UpdatedAt,
	}
}

// ListOpen returns open opportunities not updated since updatedBefore.
func (h *Host) ListOpen(ctx context.Context, workspaceID string, updatedBefore time.Time, limit int) ([]extension.Opportunity, error) {
	opportunities, err := h.store.ListOpportunities(ctx, workspaceID, store.OpportunityFilter{})
	if err != nil {
		return nil, err
	}
	if limit <= 0 {
		limit = 5
	}
	result := make([]extension.Opportunity, 0, limit)
	for _, o := range opportunities {
		if o.StageIsWon || o.StageIsLost {
			continue
		}
		if !o.UpdatedAt.Before(updatedBefore) {
			continue
		}
		result = append(result, extension.Opportunity{
			ID: o.ID, Name: o.Name, CompanyName: o.CompanyName, StageName: o.StageName,
			Amount: o.Amount, Currency: o.Currency, CloseDate: o.CloseDate, UpdatedAt: o.UpdatedAt,
		})
		if len(result) >= limit {
			break
		}
	}
	return result, nil
}

// AddOnce adds an extension-authored note idempotently.
func (h *Host) AddOnce(ctx context.Context, workspaceID, actorID, opportunityID, body, idempotencyKey string) error {
	return h.store.AddNoteOnce(ctx, workspaceID, actorID, opportunityID, body, idempotencyKey)
}

// EffectiveEnabled overlays stored workspace overrides on extension defaults.
func EffectiveEnabled(registry *extension.Registry, overrides map[string]bool) map[string]bool {
	enabled := make(map[string]bool)
	for _, descriptor := range registry.Descriptors() {
		enabled[descriptor.ID] = descriptor.DefaultEnabled
	}
	for id, value := range overrides {
		if _, exists := enabled[id]; exists {
			enabled[id] = value
		}
	}
	return enabled
}
