package apitokens

import (
	"context"
	"encoding/json"
	"errors"
	"io"
	"mime"
	"net/http"
	"strconv"
	"strings"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

const (
	maxBodyBytes    = 1 << 20
	defaultListSize = 50
	maxNoteBodyLen  = 10000
	maxKeyLen       = 200
)

type noteRequest struct {
	Kind           string `json:"kind"`
	ID             string `json:"id"`
	Body           string `json:"body"`
	IdempotencyKey string `json:"idempotency_key"`
}

type noteInput struct {
	Kind           extension.RecordKind
	ID             string
	Body           string
	IdempotencyKey string
	ExplicitKey    bool
}

type taskRequest struct {
	Title       string `json:"title"`
	Description string `json:"description"`
	DueDate     string `json:"due_date"`
	RelatedType string `json:"related_type"`
	RelatedID   string `json:"related_id"`
}

func parseRecordKind(raw string) (extension.RecordKind, bool) {
	switch strings.ToLower(strings.TrimSpace(raw)) {
	case "company", "companies":
		return extension.RecordCompany, true
	case "person", "people":
		return extension.RecordPerson, true
	case "opportunity", "opportunities":
		return extension.RecordOpportunity, true
	default:
		return "", false
	}
}

func validateNoteRequest(req noteRequest, headerKey string) (noteInput, error) {
	kind, ok := parseRecordKind(req.Kind)
	if !ok {
		return noteInput{}, errors.New("kind must be company, person, or opportunity")
	}
	id := strings.TrimSpace(req.ID)
	if id == "" {
		return noteInput{}, errors.New("id is required")
	}
	if len([]rune(id)) > 200 {
		return noteInput{}, errors.New("id is too long")
	}
	body := strings.TrimSpace(req.Body)
	if body == "" {
		return noteInput{}, errors.New("body is required")
	}
	if len([]rune(body)) > maxNoteBodyLen {
		return noteInput{}, errors.New("body is too long")
	}
	key := strings.TrimSpace(req.IdempotencyKey)
	if key == "" {
		key = strings.TrimSpace(headerKey)
	}
	explicit := key != ""
	if len([]rune(key)) > maxKeyLen {
		return noteInput{}, errors.New("idempotency_key is too long")
	}
	return noteInput{
		Kind:           kind,
		ID:             id,
		Body:           body,
		IdempotencyKey: key,
		ExplicitKey:    explicit,
	}, nil
}

func parseDueDate(raw string) (*time.Time, error) {
	raw = strings.TrimSpace(raw)
	if raw == "" {
		return nil, nil
	}
	parsed, err := time.Parse("2006-01-02", raw)
	if err != nil {
		return nil, errors.New("due_date must be formatted YYYY-MM-DD")
	}
	date := time.Date(parsed.Year(), parsed.Month(), parsed.Day(), 0, 0, 0, 0, time.UTC)
	return &date, nil
}

func validateTaskRequest(req taskRequest) (extension.TaskInput, error) {
	title := strings.TrimSpace(req.Title)
	if title == "" {
		return extension.TaskInput{}, errors.New("title is required")
	}
	if len([]rune(title)) > 200 {
		return extension.TaskInput{}, errors.New("title is too long")
	}
	description := strings.TrimSpace(req.Description)
	if len([]rune(description)) > 2000 {
		return extension.TaskInput{}, errors.New("description is too long")
	}
	dueDate, err := parseDueDate(req.DueDate)
	if err != nil {
		return extension.TaskInput{}, err
	}
	relatedType := strings.ToLower(strings.TrimSpace(req.RelatedType))
	relatedID := strings.TrimSpace(req.RelatedID)
	if relatedType != "" || relatedID != "" {
		if relatedType == "" {
			return extension.TaskInput{}, errors.New("related_type is required when related_id is set")
		}
		if relatedID == "" {
			return extension.TaskInput{}, errors.New("related_id is required when related_type is set")
		}
		if _, ok := parseRecordKind(relatedType); !ok {
			return extension.TaskInput{}, errors.New("related_type must be company, person, or opportunity")
		}
		if len([]rune(relatedID)) > 200 {
			return extension.TaskInput{}, errors.New("related_id is too long")
		}
	}
	return extension.TaskInput{
		Title:       title,
		Description: description,
		DueDate:     dueDate,
		RelatedType: relatedType,
		RelatedID:   relatedID,
	}, nil
}

func decodeJSONBody(w http.ResponseWriter, r *http.Request, dst any) error {
	contentType := r.Header.Get("Content-Type")
	mediaType, _, err := mime.ParseMediaType(contentType)
	if err != nil || !strings.EqualFold(mediaType, "application/json") {
		return errors.New("content-type must be application/json")
	}
	r.Body = http.MaxBytesReader(w, r.Body, maxBodyBytes)
	decoder := json.NewDecoder(r.Body)
	if err := decoder.Decode(dst); err != nil {
		var maxErr *http.MaxBytesError
		if errors.As(err, &maxErr) {
			return errors.New("request body too large")
		}
		return errors.New("invalid JSON body")
	}
	if err := decoder.Decode(&struct{}{}); err != io.EOF {
		var maxErr *http.MaxBytesError
		if errors.As(err, &maxErr) {
			return errors.New("request body too large")
		}
		return errors.New("invalid JSON body")
	}
	return nil
}

func writeJSON(w http.ResponseWriter, status int, value any) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.Header().Set("Cache-Control", "no-store")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(value)
}

func writeAPIError(w http.ResponseWriter, status int, message string) {
	writeJSON(w, status, map[string]string{"error": message})
}

func (p *plugin) publicRoute(next http.HandlerFunc) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Cache-Control", "no-store")
		next(w, r)
	}
}

func requireMethod(w http.ResponseWriter, r *http.Request, method string) bool {
	if r.Method == method {
		return true
	}
	w.Header().Set("Allow", method)
	writeAPIError(w, http.StatusMethodNotAllowed, "method not allowed")
	return false
}

func bearerToken(r *http.Request) (string, bool) {
	parts := strings.Fields(r.Header.Get("Authorization"))
	if len(parts) != 2 || !strings.EqualFold(parts[0], "Bearer") || parts[1] == "" {
		return "", false
	}
	return parts[1], true
}

func isNotFound(err error) bool {
	return err != nil && strings.Contains(strings.ToLower(err.Error()), "not found")
}

// authenticate resolves a bearer token, touches its last-used timestamp, checks
// workspace enablement, and verifies the required scope. It writes the error
// response itself when authentication or authorization fails.
func (p *plugin) authenticate(w http.ResponseWriter, r *http.Request, requiredScope string) (Token, bool) {
	raw, ok := bearerToken(r)
	if !ok {
		w.Header().Set("WWW-Authenticate", `Bearer realm="manja"`)
		writeAPIError(w, http.StatusUnauthorized, "missing or invalid bearer token")
		return Token{}, false
	}
	token, err := p.store.LookupActiveToken(r.Context(), HashToken(raw))
	if errors.Is(err, ErrTokenNotFound) {
		w.Header().Set("WWW-Authenticate", `Bearer realm="manja"`)
		writeAPIError(w, http.StatusUnauthorized, "invalid or revoked bearer token")
		return Token{}, false
	}
	if err != nil {
		writeAPIError(w, http.StatusInternalServerError, "could not verify token")
		return Token{}, false
	}
	if token.RevokedAt != nil {
		w.Header().Set("WWW-Authenticate", `Bearer realm="manja"`)
		writeAPIError(w, http.StatusUnauthorized, "invalid or revoked bearer token")
		return Token{}, false
	}
	if err := p.store.TouchToken(r.Context(), token.ID, p.now().UTC()); err != nil {
		writeAPIError(w, http.StatusInternalServerError, "could not update token usage")
		return Token{}, false
	}
	enabled, err := p.deps.Enablement.ExtensionEnabled(r.Context(), token.WorkspaceID, extensionID, false)
	if err != nil {
		writeAPIError(w, http.StatusInternalServerError, "could not verify workspace access")
		return Token{}, false
	}
	if !enabled {
		writeAPIError(w, http.StatusNotFound, "not found")
		return Token{}, false
	}
	if !HasScope(token.Scopes, requiredScope) {
		writeAPIError(w, http.StatusForbidden, "token lacks the required "+requiredScope+" scope")
		return Token{}, false
	}
	return token, true
}

func (p *plugin) handleList(kind extension.RecordKind, method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "read")
		if !ok {
			return
		}
		query := r.URL.Query()
		search := strings.TrimSpace(query.Get("search"))
		limit := defaultListSize
		if values, present := query["limit"]; present {
			raw := ""
			if len(values) > 0 {
				raw = strings.TrimSpace(values[0])
			}
			parsed, err := strconv.Atoi(raw)
			if err != nil || parsed <= 0 {
				writeAPIError(w, http.StatusBadRequest, "limit must be a positive integer")
				return
			}
			limit = parsed
		}
		records, err := p.deps.Records.ListRecords(r.Context(), token.WorkspaceID, kind, extension.RecordFilter{
			Search: search,
			Limit:  limit,
		})
		if err != nil {
			writeAPIError(w, http.StatusInternalServerError, "could not list records")
			return
		}
		if records == nil {
			records = []extension.Record{}
		}
		writeJSON(w, http.StatusOK, map[string]any{"data": records})
	})
}

func detailPathParams(r *http.Request) (string, string) {
	kind, id := r.PathValue("kind"), r.PathValue("id")
	if kind != "" && id != "" {
		return kind, id
	}
	segments := strings.Split(strings.Trim(r.URL.Path, "/"), "/")
	for i := 0; i+2 < len(segments); i++ {
		if segments[i] == "v1" {
			return segments[i+1], segments[i+2]
		}
	}
	return kind, id
}

func (p *plugin) handleGetRecord(method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "read")
		if !ok {
			return
		}
		rawKind, rawID := detailPathParams(r)
		kind, ok := parseRecordKind(rawKind)
		if !ok {
			writeAPIError(w, http.StatusNotFound, "not found")
			return
		}
		id := strings.TrimSpace(rawID)
		if id == "" {
			writeAPIError(w, http.StatusNotFound, "not found")
			return
		}
		record, err := p.deps.Records.GetRecord(r.Context(), token.WorkspaceID, kind, id)
		if err != nil {
			writeAPIError(w, http.StatusNotFound, "not found")
			return
		}
		writeJSON(w, http.StatusOK, record)
	})
}

func (p *plugin) handleCreateNote(method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "write")
		if !ok {
			return
		}
		var req noteRequest
		if err := decodeJSONBody(w, r, &req); err != nil {
			writeAPIError(w, http.StatusBadRequest, err.Error())
			return
		}
		input, err := validateNoteRequest(req, r.Header.Get("Idempotency-Key"))
		if err != nil {
			writeAPIError(w, http.StatusBadRequest, err.Error())
			return
		}
		key := input.IdempotencyKey
		if key == "" {
			key = "api:" + token.ID + ":" + strconv.FormatInt(p.now().UnixNano(), 10)
		}
		if err := p.deps.Records.AddRecordNoteOnce(
			r.Context(), token.WorkspaceID, token.UserID, input.Kind, input.ID, input.Body, key,
		); err != nil {
			if isNotFound(err) {
				writeAPIError(w, http.StatusNotFound, "record not found")
				return
			}
			writeAPIError(w, http.StatusInternalServerError, "could not add note")
			return
		}
		status := http.StatusCreated
		if input.ExplicitKey {
			status = http.StatusOK
		}
		writeJSON(w, status, map[string]string{"status": "ok"})
	})
}

func (p *plugin) handleCreateTask(method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "write")
		if !ok {
			return
		}
		var req taskRequest
		if err := decodeJSONBody(w, r, &req); err != nil {
			writeAPIError(w, http.StatusBadRequest, err.Error())
			return
		}
		input, err := validateTaskRequest(req)
		if err != nil {
			writeAPIError(w, http.StatusBadRequest, err.Error())
			return
		}
		id, err := p.deps.Records.CreateTask(r.Context(), token.WorkspaceID, token.UserID, input)
		if err != nil {
			if isNotFound(err) {
				writeAPIError(w, http.StatusNotFound, "related record not found")
				return
			}
			writeAPIError(w, http.StatusInternalServerError, "could not create task")
			return
		}
		writeJSON(w, http.StatusCreated, map[string]string{"id": id})
	})
}

func (p *plugin) handleListNotes(method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "read")
		if !ok {
			return
		}
		if p.deps.Activities == nil {
			writeAPIError(w, http.StatusNotImplemented, "activity service unavailable")
			return
		}
		limit := parseLimit(r, 50, 100)
		offset := parseOffset(r)
		notes, total, err := p.deps.Activities.ListNotes(r.Context(), token.WorkspaceID, extension.NoteFilter{
			CompanyID:     r.URL.Query().Get("company_id"),
			PersonID:      r.URL.Query().Get("person_id"),
			OpportunityID: r.URL.Query().Get("opportunity_id"),
			Search:        r.URL.Query().Get("search"),
			Limit:         limit,
			Offset:        offset,
		})
		if err != nil {
			writeAPIError(w, http.StatusInternalServerError, "could not list notes")
			return
		}
		result := make([]extension.NoteRecord, len(notes))
		for i, n := range notes {
			result[i] = n
		}
		writeJSON(w, http.StatusOK, map[string]any{
			"data": result,
			"meta": map[string]int{
				"limit":  limit,
				"offset": offset,
				"count":  total,
			},
		})
	})
}

func (p *plugin) handleListTasks(method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "read")
		if !ok {
			return
		}
		if p.deps.Activities == nil {
			writeAPIError(w, http.StatusNotImplemented, "activity service unavailable")
			return
		}
		limit := parseLimit(r, 50, 100)
		offset := parseOffset(r)
		tasks, total, err := p.deps.Activities.ListTasks(r.Context(), token.WorkspaceID, extension.TaskFilter{
			Status:      r.URL.Query().Get("status"),
			Search:      r.URL.Query().Get("search"),
			RelatedType: r.URL.Query().Get("related_type"),
			RelatedID:   r.URL.Query().Get("related_id"),
			Limit:       limit,
			Offset:      offset,
		})
		if err != nil {
			writeAPIError(w, http.StatusInternalServerError, "could not list tasks")
			return
		}
		result := make([]extension.TaskRecord, len(tasks))
		for i, t := range tasks {
			result[i] = t
		}
		writeJSON(w, http.StatusOK, map[string]any{
			"data": result,
			"meta": map[string]int{
				"limit":  limit,
				"offset": offset,
				"count":  total,
			},
		})
	})
}

// JSON response shapes for the public API:
//   - core record lists: {"data": [...]}
//   - core record detail/update: the record object itself
//   - custom object lists/records: {"data": ...} (array for lists, object for single)
//   - mutations without a body: 202/201 JSON or 204 No Content
//   - errors: {"error": "message"} with an appropriate HTTP status

func pathRecordID(r *http.Request) string {
	if id := strings.TrimSpace(r.PathValue("id")); id != "" {
		return id
	}
	segments := strings.Split(strings.Trim(r.URL.Path, "/"), "/")
	for i := 0; i+2 < len(segments); i++ {
		if segments[i] == "v1" {
			return strings.TrimSpace(segments[i+2])
		}
	}
	return ""
}

func customObjectPathParams(r *http.Request) (string, string) {
	slug := strings.TrimSpace(r.PathValue("slug"))
	recordID := strings.TrimSpace(r.PathValue("recordID"))
	if slug != "" && recordID != "" {
		return slug, recordID
	}
	segments := strings.Split(strings.Trim(r.URL.Path, "/"), "/")
	for i := 0; i < len(segments); i++ {
		if segments[i] != "custom-objects" {
			continue
		}
		if slug == "" && i+1 < len(segments) {
			slug = strings.TrimSpace(segments[i+1])
		}
		if recordID == "" && i+3 < len(segments) && segments[i+2] == "records" {
			recordID = strings.TrimSpace(segments[i+3])
		}
		break
	}
	return slug, recordID
}

func detailError(err error, sentinel error) string {
	message := err.Error()
	prefix := sentinel.Error() + ": "
	if strings.HasPrefix(message, prefix) {
		message = strings.TrimSpace(strings.TrimPrefix(message, prefix))
	}
	if message == "" {
		return sentinel.Error()
	}
	return message
}

func writeMutationError(w http.ResponseWriter, err error, fallback string) {
	if errors.Is(err, extension.ErrInvalidInput) {
		writeAPIError(w, http.StatusBadRequest, detailError(err, extension.ErrInvalidInput))
		return
	}
	if errors.Is(err, extension.ErrNotFound) || isNotFound(err) {
		writeAPIError(w, http.StatusNotFound, "not found")
		return
	}
	writeAPIError(w, http.StatusInternalServerError, fallback)
}

func writeCustomObjectError(w http.ResponseWriter, err error, fallback string) {
	if errors.Is(err, extension.ErrInvalidInput) {
		writeAPIError(w, http.StatusBadRequest, detailError(err, extension.ErrInvalidInput))
		return
	}
	if errors.Is(err, extension.ErrNotFound) || isNotFound(err) {
		message := detailError(err, extension.ErrNotFound)
		if message == extension.ErrNotFound.Error() {
			message = "custom object not found"
		}
		writeAPIError(w, http.StatusNotFound, message)
		return
	}
	writeAPIError(w, http.StatusInternalServerError, fallback)
}

func decodeJSONObject(w http.ResponseWriter, r *http.Request) (map[string]any, bool) {
	var body map[string]any
	if err := decodeJSONBody(w, r, &body); err != nil {
		writeAPIError(w, http.StatusBadRequest, err.Error())
		return nil, false
	}
	if body == nil {
		writeAPIError(w, http.StatusBadRequest, "request body must be a JSON object")
		return nil, false
	}
	return body, true
}

func parseLimit(r *http.Request, defaultVal, maxVal int) int {
	query := r.URL.Query()
	values, present := query["limit"]
	if !present {
		return defaultVal
	}
	raw := ""
	if len(values) > 0 {
		raw = strings.TrimSpace(values[0])
	}
	parsed, err := strconv.Atoi(raw)
	if err != nil || parsed <= 0 {
		return defaultVal
	}
	if parsed > maxVal {
		return maxVal
	}
	return parsed
}

func parseOffset(r *http.Request) int {
	query := r.URL.Query()
	values, present := query["offset"]
	if !present {
		return 0
	}
	raw := ""
	if len(values) > 0 {
		raw = strings.TrimSpace(values[0])
	}
	parsed, err := strconv.Atoi(raw)
	if err != nil || parsed < 0 {
		return 0
	}
	return parsed
}

func parseLimitQuery(r *http.Request) (int, error) {
	query := r.URL.Query()
	values, present := query["limit"]
	if !present {
		return defaultListSize, nil
	}
	raw := ""
	if len(values) > 0 {
		raw = strings.TrimSpace(values[0])
	}
	parsed, err := strconv.Atoi(raw)
	if err != nil || parsed <= 0 {
		return 0, errors.New("limit must be a positive integer")
	}
	return parsed, nil
}

func (p *plugin) handleUpdateRecord(kind extension.RecordKind, method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "write")
		if !ok {
			return
		}
		if p.deps.RecordWriter == nil {
			writeAPIError(w, http.StatusNotImplemented, "record updates are not available")
			return
		}
		id := pathRecordID(r)
		if id == "" {
			writeAPIError(w, http.StatusNotFound, "not found")
			return
		}
		body, ok := decodeJSONObject(w, r)
		if !ok {
			return
		}
		record, err := p.deps.RecordWriter.UpdateRecord(r.Context(), token.WorkspaceID, token.UserID, kind, id, body)
		if err != nil {
			writeMutationError(w, err, "could not update record")
			return
		}
		writeJSON(w, http.StatusOK, record)
	})
}

func (p *plugin) handleDeleteRecord(kind extension.RecordKind, method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "write")
		if !ok {
			return
		}
		if p.deps.RecordWriter == nil {
			writeAPIError(w, http.StatusNotImplemented, "record updates are not available")
			return
		}
		id := pathRecordID(r)
		if id == "" {
			writeAPIError(w, http.StatusNotFound, "not found")
			return
		}
		if err := p.deps.RecordWriter.DeleteRecord(r.Context(), token.WorkspaceID, token.UserID, kind, id); err != nil {
			writeMutationError(w, err, "could not delete record")
			return
		}
		w.WriteHeader(http.StatusNoContent)
	})
}

func customObjectRequestContext(r *http.Request, token Token) context.Context {
	return extension.WithRequestInfo(r.Context(), extension.RequestInfo{
		WorkspaceID: token.WorkspaceID, UserID: token.UserID, Path: r.URL.Path,
	})
}

func (p *plugin) handleListCustomObjects(method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "read")
		if !ok {
			return
		}
		if p.deps.CustomObjects == nil {
			writeAPIError(w, http.StatusNotImplemented, "custom objects are not available")
			return
		}
		objects, err := p.deps.CustomObjects.ListCustomObjects(customObjectRequestContext(r, token), token.WorkspaceID)
		if err != nil {
			writeCustomObjectError(w, err, "could not list custom objects")
			return
		}
		if objects == nil {
			objects = []extension.CustomObject{}
		}
		writeJSON(w, http.StatusOK, map[string]any{"data": objects})
	})
}

func (p *plugin) handleListCustomObjectRecords(method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "read")
		if !ok {
			return
		}
		if p.deps.CustomObjects == nil {
			writeAPIError(w, http.StatusNotImplemented, "custom objects are not available")
			return
		}
		slug, _ := customObjectPathParams(r)
		if slug == "" {
			writeAPIError(w, http.StatusNotFound, "custom object not found")
			return
		}
		limit, err := parseLimitQuery(r)
		if err != nil {
			writeAPIError(w, http.StatusBadRequest, err.Error())
			return
		}
		records, err := p.deps.CustomObjects.ListCustomObjectRecords(customObjectRequestContext(r, token), token.WorkspaceID, slug, limit)
		if err != nil {
			writeCustomObjectError(w, err, "could not list custom object records")
			return
		}
		if records == nil {
			records = []extension.CustomObjectRecord{}
		}
		writeJSON(w, http.StatusOK, map[string]any{"data": records})
	})
}

func (p *plugin) handleCreateCustomObjectRecord(method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "write")
		if !ok {
			return
		}
		if p.deps.CustomObjects == nil {
			writeAPIError(w, http.StatusNotImplemented, "custom objects are not available")
			return
		}
		slug, _ := customObjectPathParams(r)
		if slug == "" {
			writeAPIError(w, http.StatusNotFound, "custom object not found")
			return
		}
		body, ok := decodeJSONObject(w, r)
		if !ok {
			return
		}
		record, err := p.deps.CustomObjects.CreateCustomObjectRecord(customObjectRequestContext(r, token), token.WorkspaceID, slug, body)
		if err != nil {
			writeCustomObjectError(w, err, "could not create custom object record")
			return
		}
		writeJSON(w, http.StatusCreated, record)
	})
}

func (p *plugin) handleGetCustomObjectRecord(method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "read")
		if !ok {
			return
		}
		if p.deps.CustomObjects == nil {
			writeAPIError(w, http.StatusNotImplemented, "custom objects are not available")
			return
		}
		slug, recordID := customObjectPathParams(r)
		if slug == "" {
			writeAPIError(w, http.StatusNotFound, "custom object not found")
			return
		}
		if recordID == "" {
			writeAPIError(w, http.StatusNotFound, "record not found")
			return
		}
		record, err := p.deps.CustomObjects.GetCustomObjectRecord(customObjectRequestContext(r, token), token.WorkspaceID, slug, recordID)
		if err != nil {
			writeCustomObjectError(w, err, "could not load custom object record")
			return
		}
		writeJSON(w, http.StatusOK, record)
	})
}

func (p *plugin) handleUpdateCustomObjectRecord(method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "write")
		if !ok {
			return
		}
		if p.deps.CustomObjects == nil {
			writeAPIError(w, http.StatusNotImplemented, "custom objects are not available")
			return
		}
		slug, recordID := customObjectPathParams(r)
		if slug == "" {
			writeAPIError(w, http.StatusNotFound, "custom object not found")
			return
		}
		if recordID == "" {
			writeAPIError(w, http.StatusNotFound, "record not found")
			return
		}
		body, ok := decodeJSONObject(w, r)
		if !ok {
			return
		}
		record, err := p.deps.CustomObjects.UpdateCustomObjectRecord(customObjectRequestContext(r, token), token.WorkspaceID, slug, recordID, body)
		if err != nil {
			writeCustomObjectError(w, err, "could not update custom object record")
			return
		}
		writeJSON(w, http.StatusOK, record)
	})
}

func (p *plugin) handleDeleteCustomObjectRecord(method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "write")
		if !ok {
			return
		}
		if p.deps.CustomObjects == nil {
			writeAPIError(w, http.StatusNotImplemented, "custom objects are not available")
			return
		}
		slug, recordID := customObjectPathParams(r)
		if slug == "" {
			writeAPIError(w, http.StatusNotFound, "custom object not found")
			return
		}
		if recordID == "" {
			writeAPIError(w, http.StatusNotFound, "record not found")
			return
		}
		if err := p.deps.CustomObjects.DeleteCustomObjectRecord(customObjectRequestContext(r, token), token.WorkspaceID, slug, recordID); err != nil {
			writeCustomObjectError(w, err, "could not delete custom object record")
			return
		}
		w.WriteHeader(http.StatusNoContent)
	})
}

func (p *plugin) handleGetNote(method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "read")
		if !ok {
			return
		}
		if p.deps.Activities == nil {
			writeAPIError(w, http.StatusNotImplemented, "activity service unavailable")
			return
		}
		id := strings.TrimSpace(r.PathValue("id"))
		if id == "" {
			writeAPIError(w, http.StatusNotFound, "not found")
			return
		}
		note, err := p.deps.Activities.GetNote(r.Context(), token.WorkspaceID, id)
		if err != nil {
			writeAPIError(w, http.StatusNotFound, "not found")
			return
		}
		writeJSON(w, http.StatusOK, note)
	})
}

func (p *plugin) handleGetTask(method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "read")
		if !ok {
			return
		}
		if p.deps.Activities == nil {
			writeAPIError(w, http.StatusNotImplemented, "activity service unavailable")
			return
		}
		id := strings.TrimSpace(r.PathValue("id"))
		if id == "" {
			writeAPIError(w, http.StatusNotFound, "not found")
			return
		}
		task, err := p.deps.Activities.GetTask(r.Context(), token.WorkspaceID, id)
		if err != nil {
			writeAPIError(w, http.StatusNotFound, "not found")
			return
		}
		writeJSON(w, http.StatusOK, task)
	})
}

func (p *plugin) handleUpdateNote(method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "write")
		if !ok {
			return
		}
		if p.deps.Activities == nil {
			writeAPIError(w, http.StatusNotImplemented, "activity service unavailable")
			return
		}
		id := strings.TrimSpace(r.PathValue("id"))
		if id == "" {
			writeAPIError(w, http.StatusNotFound, "not found")
			return
		}
		body, ok := decodeJSONObject(w, r)
		if !ok {
			return
		}
		note, err := p.deps.Activities.UpdateNote(r.Context(), token.WorkspaceID, token.UserID, id, body)
		if err != nil {
			if isNotFound(err) {
				writeAPIError(w, http.StatusNotFound, "not found")
				return
			}
			writeAPIError(w, http.StatusBadRequest, err.Error())
			return
		}
		writeJSON(w, http.StatusOK, note)
	})
}

func (p *plugin) handleDeleteNote(method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "write")
		if !ok {
			return
		}
		if p.deps.Activities == nil {
			writeAPIError(w, http.StatusNotImplemented, "activity service unavailable")
			return
		}
		id := strings.TrimSpace(r.PathValue("id"))
		if id == "" {
			writeAPIError(w, http.StatusNotFound, "not found")
			return
		}
		if err := p.deps.Activities.DeleteNote(r.Context(), token.WorkspaceID, token.UserID, id); err != nil {
			if isNotFound(err) {
				writeAPIError(w, http.StatusNotFound, "not found")
				return
			}
			writeAPIError(w, http.StatusInternalServerError, "could not delete note")
			return
		}
		w.WriteHeader(http.StatusNoContent)
	})
}

func (p *plugin) handleUpdateTask(method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "write")
		if !ok {
			return
		}
		if p.deps.Activities == nil {
			writeAPIError(w, http.StatusNotImplemented, "activity service unavailable")
			return
		}
		id := strings.TrimSpace(r.PathValue("id"))
		if id == "" {
			writeAPIError(w, http.StatusNotFound, "not found")
			return
		}
		body, ok := decodeJSONObject(w, r)
		if !ok {
			return
		}
		task, err := p.deps.Activities.UpdateTask(r.Context(), token.WorkspaceID, token.UserID, id, body)
		if err != nil {
			if isNotFound(err) {
				writeAPIError(w, http.StatusNotFound, "not found")
				return
			}
			writeAPIError(w, http.StatusBadRequest, err.Error())
			return
		}
		writeJSON(w, http.StatusOK, task)
	})
}

func (p *plugin) handleDeleteTask(method string) http.HandlerFunc {
	return p.publicRoute(func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(w, r, method) {
			return
		}
		token, ok := p.authenticate(w, r, "write")
		if !ok {
			return
		}
		if p.deps.Activities == nil {
			writeAPIError(w, http.StatusNotImplemented, "activity service unavailable")
			return
		}
		id := strings.TrimSpace(r.PathValue("id"))
		if id == "" {
			writeAPIError(w, http.StatusNotFound, "not found")
			return
		}
		if err := p.deps.Activities.DeleteTask(r.Context(), token.WorkspaceID, token.UserID, id); err != nil {
			if isNotFound(err) {
				writeAPIError(w, http.StatusNotFound, "not found")
				return
			}
			writeAPIError(w, http.StatusInternalServerError, "could not delete task")
			return
		}
		w.WriteHeader(http.StatusNoContent)
	})
}
