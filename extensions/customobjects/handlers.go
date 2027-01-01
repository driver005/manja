package customobjects

import (
	"bytes"
	"errors"
	"html/template"
	"log/slog"
	"net/http"
	"net/url"
	"strconv"
	"strings"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

type handlers struct {
	repo   Repository
	now    func() time.Time
	logger *slog.Logger
}

func newHandlers(repo Repository, now func() time.Time, logger *slog.Logger) *handlers {
	if now == nil {
		now = time.Now
	}
	if logger == nil {
		logger = slog.Default()
	}
	return &handlers{repo: repo, now: now, logger: logger}
}

type objectForm struct {
	Name string
	Slug string
}

type fieldForm struct {
	Name       string
	Type       string
	Options    string
	Required   bool
	ReadRoles  []string
	WriteRoles []string
}

type detailState struct {
	FieldForm    fieldForm
	FieldError   string
	RecordValues map[string]string
	RecordErrors map[string]string
	RecordError  string
}

type listView struct {
	CSRFToken       string
	CanManageSchema bool
	Objects         []Object
	Form            objectForm
	Error           string
}

type fieldInputView struct {
	Field   Field
	Value   string
	Checked bool
	Error   string
}

type recordCell struct {
	Value string
}

type recordRow struct {
	ID        string
	CreatedAt string
	UpdatedAt string
	Cells     []recordCell
	Title     string
}

type boardGroup struct {
	Key    string
	Label  string
	Rows   []recordRow
	Count  int
}

type detailView struct {
	CSRFToken       string
	Object          Object
	Fields          []Field
	SchemaFields    []Field
	CanManageSchema bool
	RecordRows      []recordRow
	FieldInputs     []fieldInputView
	FieldForm       fieldForm
	FieldError      string
	RecordError     string
	FieldTypes      []string
	FirstFieldID    string
	LastFieldID     string
	TotalRecords    int
	SearchQuery     string
	HasPagination   bool
	Page            int
	TotalPages      int
	PrevPage        int
	NextPage        int
	RecordSearch    string
	BoardMode       bool
	GroupBy         string
	GroupByOptions  []Field
	BoardGroups     []boardGroup
}

type errorView struct {
	Title   string
	Message string
	BackURL string
}

func requestInfoFrom(r *http.Request) (extension.RequestInfo, bool) {
	info, ok := extension.RequestInfoFromContext(r.Context())
	if !ok || info.WorkspaceID == "" {
		return extension.RequestInfo{}, false
	}
	return info, true
}

func formValue(r *http.Request, names ...string) string {
	for _, name := range names {
		if value := r.PostFormValue(name); value != "" {
			return value
		}
	}
	return ""
}

func executePage(name string, data any) (template.HTML, error) {
	var buf bytes.Buffer
	if err := pageTemplates.ExecuteTemplate(&buf, name, data); err != nil {
		return "", err
	}
	return template.HTML(buf.String()), nil
}

// statusOverrideWriter lets extension pages render with a validation error
// status even though the host page renderer always writes 200.
type statusOverrideWriter struct {
	http.ResponseWriter
	status int
	wrote  bool
}

func (w *statusOverrideWriter) WriteHeader(int) {
	if w.wrote {
		return
	}
	w.wrote = true
	w.ResponseWriter.WriteHeader(w.status)
}

func (w *statusOverrideWriter) Write(data []byte) (int, error) {
	if !w.wrote {
		w.WriteHeader(w.status)
	}
	return w.ResponseWriter.Write(data)
}

func (h *handlers) writePage(w http.ResponseWriter, r *http.Request, status int, page extension.Page) {
	if status == http.StatusOK {
		if err := extension.RenderPage(w, r, page); err != nil {
			http.Error(w, "could not render page", http.StatusInternalServerError)
		}
		return
	}
	sw := &statusOverrideWriter{ResponseWriter: w, status: status}
	if err := extension.RenderPage(sw, r, page); err != nil && !sw.wrote {
		http.Error(w, "could not render page", http.StatusInternalServerError)
	}
}

func (h *handlers) renderError(w http.ResponseWriter, r *http.Request, status int, title, message, backURL string) {
	body, err := executePage("error", errorView{Title: title, Message: message, BackURL: backURL})
	if err != nil {
		http.Error(w, message, status)
		return
	}
	h.writePage(w, r, status, extension.Page{
		Title: title, Active: extensionID, Body: body,
	})
}

func (h *handlers) parseForm(w http.ResponseWriter, r *http.Request) bool {
	if err := r.ParseForm(); err != nil {
		h.renderError(w, r, http.StatusBadRequest, "Invalid form", "The submitted form could not be read.", "")
		return false
	}
	return true
}

func redirectAfterPost(w http.ResponseWriter, r *http.Request, path, message string) {
	if message != "" {
		path += "?flash=" + url.QueryEscape(message)
	}
	http.Redirect(w, r, path, http.StatusSeeOther)
}

func (h *handlers) list(w http.ResponseWriter, r *http.Request) {
	info, ok := requestInfoFrom(r)
	if !ok {
		http.Error(w, "request context unavailable", http.StatusInternalServerError)
		return
	}
	h.renderList(w, r, info, objectForm{}, "", http.StatusOK)
}

func (h *handlers) renderList(w http.ResponseWriter, r *http.Request, info extension.RequestInfo, form objectForm, errMsg string, status int) {
	objects, err := h.repo.ListObjects(r.Context(), info.WorkspaceID)
	if err != nil {
		h.renderError(w, r, http.StatusInternalServerError, "Could not load objects", "The custom objects could not be loaded. Please try again.", "")
		return
	}
	body, err := executePage("list", listView{
		CSRFToken: info.CSRFToken, CanManageSchema: canManageSchema(info.Role),
		Objects: objects, Form: form, Error: errMsg,
	})
	if err != nil {
		h.renderError(w, r, http.StatusInternalServerError, "Could not render page", "The page could not be rendered.", "")
		return
	}
	h.writePage(w, r, status, extension.Page{
		Title: "Custom objects", Subtitle: "Define your own records and fields", Active: extensionID, Body: body,
	})
}

func (h *handlers) createObject(w http.ResponseWriter, r *http.Request) {
	if !h.parseForm(w, r) {
		return
	}
	info, ok := requestInfoFrom(r)
	if !ok {
		http.Error(w, "request context unavailable", http.StatusInternalServerError)
		return
	}
	if !canManageSchema(info.Role) {
		h.renderError(w, r, http.StatusForbidden, "Forbidden", "Only workspace owners and admins can manage custom objects.", "/ext/"+extensionID+"/")
		return
	}
	rawName := strings.TrimSpace(r.PostFormValue("name"))
	rawSlug := strings.TrimSpace(r.PostFormValue("slug"))
	form := objectForm{Name: rawName, Slug: rawSlug}
	name, slug, errMsg := validateObjectInput(rawName, rawSlug)
	if errMsg != "" {
		h.renderList(w, r, info, form, errMsg, http.StatusBadRequest)
		return
	}
	object, err := h.repo.CreateObject(r.Context(), info.WorkspaceID, name, slug)
	if err != nil {
		if errors.Is(err, ErrDuplicate) {
			h.renderList(w, r, info, form, "An object with that slug already exists.", http.StatusBadRequest)
			return
		}
		h.renderError(w, r, http.StatusInternalServerError, "Could not create object", "The object could not be created. Please try again.", "")
		return
	}
	redirectAfterPost(w, r, "/ext/"+extensionID+"/objects/"+object.ID, "Object created.")
}

func (h *handlers) detail(w http.ResponseWriter, r *http.Request) {
	info, ok := requestInfoFrom(r)
	if !ok {
		http.Error(w, "request context unavailable", http.StatusInternalServerError)
		return
	}
	h.renderDetail(w, r, info, r.PathValue("id"), detailState{}, http.StatusOK)
}

func buildRecordRows(fields []Field, records []Record) []recordRow {
	rows := make([]recordRow, 0, len(records))
	for _, record := range records {
		cells := make([]recordCell, 0, len(fields))
		title := record.ID
		for i, field := range fields {
			v := formatRecordValue(field, record.Data[field.FieldKey])
			cells = append(cells, recordCell{Value: v})
			if i == 0 && strings.TrimSpace(v) != "" {
				title = v
			}
		}
		rows = append(rows, recordRow{
			ID:        record.ID,
			CreatedAt: record.CreatedAt.UTC().Format("2006-01-02 15:04"),
			UpdatedAt: record.UpdatedAt.UTC().Format("2006-01-02 15:04"),
			Cells:     cells,
			Title:     title,
		})
	}
	return rows
}

func buildBoardGroups(fields []Field, records []Record, groupBy string) ([]boardGroup, string) {
	var groupField *Field
	for i := range fields {
		if fields[i].FieldKey == groupBy && (fields[i].FieldType == "select" || fields[i].FieldType == "checkbox") {
			groupField = &fields[i]
			break
		}
	}
	if groupField == nil {
		// pick first select/checkbox
		for i := range fields {
			if fields[i].FieldType == "select" || fields[i].FieldType == "checkbox" {
				groupField = &fields[i]
				break
			}
		}
	}
	if groupField == nil {
		return nil, ""
	}
	keys := []string{}
	labels := map[string]string{}
	if groupField.FieldType == "checkbox" {
		keys = []string{"true", "false"}
		labels["true"] = "Yes"
		labels["false"] = "No"
	} else {
		for _, opt := range groupField.Options {
			keys = append(keys, opt)
			labels[opt] = opt
		}
	}
	keys = append(keys, "__none__")
	labels["__none__"] = "No value"
	buckets := map[string][]Record{}
	for _, k := range keys {
		buckets[k] = []Record{}
	}
	for _, rec := range records {
		k := "__none__"
		if groupField.FieldType == "checkbox" {
			v, _ := rec.Data[groupField.FieldKey].(bool)
			if v { k = "true" } else { k = "false" }
		} else {
			v, _ := rec.Data[groupField.FieldKey].(string)
			v = strings.TrimSpace(v)
			if v != "" {
				k = v
				if _, ok := buckets[k]; !ok {
					keys = append([]string{k}, keys[:len(keys)-1]...)
					keys = append(keys, "__none__")
					buckets[k] = []Record{}
					labels[k] = v
				}
			}
		}
		buckets[k] = append(buckets[k], rec)
	}
	groups := make([]boardGroup, 0, len(keys))
	for _, k := range keys {
		rows := buildRecordRows(fields, buckets[k])
		groups = append(groups, boardGroup{Key: k, Label: labels[k], Rows: rows, Count: len(rows)})
	}
	return groups, groupField.FieldKey
}

func buildFieldInputs(fields []Field, values map[string]string, errs map[string]string, role string) []fieldInputView {
	inputs := make([]fieldInputView, 0, len(fields))
	for _, field := range fields {
		if !fieldWritableBy(field, role) {
			continue
		}
		value := ""
		if values != nil {
			value = values[field.FieldKey]
		}
		inputs = append(inputs, fieldInputView{
			Field:   field,
			Value:   value,
			Checked: field.FieldType == "checkbox" && value == "1",
			Error:   errs[field.FieldKey],
		})
	}
	return inputs
}

const detailPageSize = 20

func (h *handlers) renderDetail(w http.ResponseWriter, r *http.Request, info extension.RequestInfo, objectID string, state detailState, status int) {
	object, err := h.repo.GetObject(r.Context(), info.WorkspaceID, objectID)
	if err != nil {
		if errors.Is(err, ErrNotFound) {
			h.renderError(w, r, http.StatusNotFound, "Object not found", "The custom object may have been deleted, or it is not available in this workspace.", "/ext/"+extensionID+"/")
			return
		}
		h.renderError(w, r, http.StatusInternalServerError, "Could not load object", "The custom object could not be loaded. Please try again.", "")
		return
	}
	allFields, err := h.repo.ListFields(r.Context(), info.WorkspaceID, objectID)
	if err != nil {
		if errors.Is(err, ErrNotFound) {
			h.renderError(w, r, http.StatusNotFound, "Object not found", "The custom object may have been deleted, or it is not available in this workspace.", "/ext/"+extensionID+"/")
			return
		}
		h.renderError(w, r, http.StatusInternalServerError, "Could not load fields", "The object fields could not be loaded. Please try again.", "")
		return
	}
	fields := filterReadableFields(allFields, info.Role)
	records, err := h.repo.ListRecords(r.Context(), info.WorkspaceID, objectID)
	if err != nil {
		if errors.Is(err, ErrNotFound) {
			h.renderError(w, r, http.StatusNotFound, "Object not found", "The custom object may have been deleted, or it is not available in this workspace.", "/ext/"+extensionID+"/")
			return
		}
		h.renderError(w, r, http.StatusInternalServerError, "Could not load records", "The object records could not be loaded. Please try again.", "")
		return
	}
	query := strings.TrimSpace(r.URL.Query().Get("q"))
	viewMode := strings.TrimSpace(r.URL.Query().Get("view"))
	groupBy := strings.TrimSpace(r.URL.Query().Get("group_by"))
	filtered := records
	if query != "" {
		needle := strings.ToLower(query)
		filtered = make([]Record, 0, len(records))
		for _, record := range records {
			matched := false
			for _, field := range fields {
				if strings.Contains(strings.ToLower(formatRecordValue(field, record.Data[field.FieldKey])), needle) {
					matched = true
					break
				}
			}
			if !matched && strings.Contains(strings.ToLower(record.ID), needle) {
				matched = true
			}
			if matched {
				filtered = append(filtered, record)
			}
		}
	}
	boardMode := viewMode == "board"
	groupOptions := make([]Field, 0)
	for _, f := range fields {
		if f.FieldType == "select" || f.FieldType == "checkbox" {
			groupOptions = append(groupOptions, f)
		}
	}
	var boardGroups []boardGroup
	if boardMode {
		boardGroups, groupBy = buildBoardGroups(fields, filtered, groupBy)
		if len(boardGroups) == 0 {
			boardMode = false
		}
	}
	totalPages := (len(filtered) + detailPageSize - 1) / detailPageSize
	if totalPages < 1 {
		totalPages = 1
	}
	page := 1
	if rawPage := strings.TrimSpace(r.URL.Query().Get("page")); rawPage != "" {
		if n, convErr := strconv.Atoi(rawPage); convErr == nil && n > 0 {
			page = n
		}
	}
	if page > totalPages {
		page = totalPages
	}
	startIdx := (page - 1) * detailPageSize
	endIdx := startIdx + detailPageSize
	if startIdx > len(filtered) {
		startIdx = len(filtered)
	}
	if endIdx > len(filtered) {
		endIdx = len(filtered)
	}
	pageRecords := filtered
	if !boardMode {
		pageRecords = filtered[startIdx:endIdx]
	}

	if state.FieldForm.Type == "" {
		state.FieldForm.Type = "text"
	}
	firstFieldID := ""
	lastFieldID := ""
	if len(allFields) > 0 {
		firstFieldID = allFields[0].ID
		lastFieldID = allFields[len(allFields)-1].ID
	}
	view := detailView{
		CSRFToken:       info.CSRFToken,
		CanManageSchema: canManageSchema(info.Role),
		Object:          object,
		Fields:          fields,
		SchemaFields:    allFields,
		RecordRows:      buildRecordRows(fields, pageRecords),
		FieldInputs:     buildFieldInputs(allFields, state.RecordValues, state.RecordErrors, info.Role),
		FieldForm:       state.FieldForm,
		FieldError:      state.FieldError,
		RecordError:     state.RecordError,
		FieldTypes:      allowedFieldTypes,
		FirstFieldID:    firstFieldID,
		LastFieldID:     lastFieldID,
		TotalRecords:    len(filtered),
		SearchQuery:     query,
		HasPagination:   !boardMode && totalPages > 1,
		Page:            page,
		TotalPages:      totalPages,
		PrevPage:        page - 1,
		NextPage:        page + 1,
		BoardMode:       boardMode,
		GroupBy:         groupBy,
		GroupByOptions:  groupOptions,
		BoardGroups:     boardGroups,
	}
	body, err := executePage("detail", view)
	if err != nil {
		h.logger.Error("detail template error", "error", err)
		h.renderError(w, r, http.StatusInternalServerError, "Could not render page", "The page could not be rendered.", "")
		return
	}
	h.writePage(w, r, status, extension.Page{
		Title: object.Name, Subtitle: "Custom object", Active: extensionID, Body: body,
	})
}

func (h *handlers) createField(w http.ResponseWriter, r *http.Request) {
	if !h.parseForm(w, r) {
		return
	}
	info, ok := requestInfoFrom(r)
	if !ok {
		http.Error(w, "request context unavailable", http.StatusInternalServerError)
		return
	}
	if !canManageSchema(info.Role) {
		h.renderError(w, r, http.StatusForbidden, "Forbidden", "Only workspace owners and admins can manage fields.", "/ext/"+extensionID+"/objects/"+r.PathValue("id"))
		return
	}
	objectID := r.PathValue("id")
	if _, err := h.repo.GetObject(r.Context(), info.WorkspaceID, objectID); err != nil {
		if errors.Is(err, ErrNotFound) {
			h.renderError(w, r, http.StatusNotFound, "Object not found", "The custom object may have been deleted, or it is not available in this workspace.", "/ext/"+extensionID+"/")
			return
		}
		h.renderError(w, r, http.StatusInternalServerError, "Could not load object", "The custom object could not be loaded. Please try again.", "")
		return
	}
	rawName := formValue(r, "name", "label")
	rawType := formValue(r, "field_type", "type")
	rawOptions := r.PostFormValue("options")
	required := parseFormBool(r.PostForm["required"])
	form := fieldForm{
		Name: strings.TrimSpace(rawName), Type: strings.TrimSpace(rawType),
		Options: rawOptions, Required: required,
	}
	input, errMsg := validateFieldInput(rawName, rawType, rawOptions, required)
	if errMsg != "" {
		h.renderDetail(w, r, info, objectID, detailState{FieldForm: form, FieldError: errMsg}, http.StatusBadRequest)
		return
	}
	input.ReadRoles = parseRoleList(r.PostFormValue("read_roles"))
	input.WriteRoles = parseRoleList(r.PostFormValue("write_roles"))
	form.ReadRoles = input.ReadRoles
	form.WriteRoles = input.WriteRoles
	if !validFieldRoles(input.ReadRoles) || !validFieldRoles(input.WriteRoles) {
		h.renderDetail(w, r, info, objectID, detailState{
			FieldForm: form, FieldError: "Roles must be chosen from owner, admin, member.",
		}, http.StatusBadRequest)
		return
	}
	if _, err := h.repo.CreateField(r.Context(), info.WorkspaceID, objectID, input); err != nil {
		switch {
		case errors.Is(err, ErrDuplicate):
			h.renderDetail(w, r, info, objectID, detailState{
				FieldForm: form, FieldError: "A field with that key already exists.",
			}, http.StatusBadRequest)
		case errors.Is(err, ErrNotFound):
			h.renderError(w, r, http.StatusNotFound, "Object not found", "The custom object may have been deleted, or it is not available in this workspace.", "/ext/"+extensionID+"/")
		default:
			h.renderError(w, r, http.StatusInternalServerError, "Could not create field", "The field could not be created. Please try again.", "")
		}
		return
	}
	redirectAfterPost(w, r, "/ext/"+extensionID+"/objects/"+objectID, "Field added.")
}

func (h *handlers) createRecord(w http.ResponseWriter, r *http.Request) {
	if !h.parseForm(w, r) {
		return
	}
	info, ok := requestInfoFrom(r)
	if !ok {
		http.Error(w, "request context unavailable", http.StatusInternalServerError)
		return
	}
	objectID := r.PathValue("id")
	if _, err := h.repo.GetObject(r.Context(), info.WorkspaceID, objectID); err != nil {
		if errors.Is(err, ErrNotFound) {
			h.renderError(w, r, http.StatusNotFound, "Object not found", "The custom object may have been deleted, or it is not available in this workspace.", "/ext/"+extensionID+"/")
			return
		}
		h.renderError(w, r, http.StatusInternalServerError, "Could not load object", "The custom object could not be loaded. Please try again.", "")
		return
	}
	fields, err := h.repo.ListFields(r.Context(), info.WorkspaceID, objectID)
	if err != nil {
		h.renderError(w, r, http.StatusInternalServerError, "Could not load fields", "The object fields could not be loaded. Please try again.", "")
		return
	}
	for _, field := range fields {
		if !fieldWritableBy(field, info.Role) && len(r.PostForm[field.FieldKey]) > 0 {
			h.renderDetail(w, r, info, objectID, detailState{
				FieldForm:   fieldForm{Type: "text"},
				RecordError: "Field " + field.FieldKey + " cannot be written by your role.",
			}, http.StatusBadRequest)
			return
		}
	}
	data, errs, retained := validateRecord(filterWritableFields(fields, info.Role), r.PostForm)
	if len(errs) > 0 {
		h.renderDetail(w, r, info, objectID, detailState{
			FieldForm: fieldForm{Type: "text"}, RecordValues: retained,
			RecordErrors: errs, RecordError: "Please correct the highlighted errors.",
		}, http.StatusBadRequest)
		return
	}
	if _, err := h.repo.CreateRecord(r.Context(), info.WorkspaceID, objectID, data); err != nil {
		if errors.Is(err, ErrNotFound) {
			h.renderError(w, r, http.StatusNotFound, "Object not found", "The custom object may have been deleted, or it is not available in this workspace.", "/ext/"+extensionID+"/")
			return
		}
		h.renderError(w, r, http.StatusInternalServerError, "Could not create record", "The record could not be saved. Please try again.", "")
		return
	}
	redirectAfterPost(w, r, "/ext/"+extensionID+"/objects/"+objectID, "Record added.")
}

func (h *handlers) deleteRecord(w http.ResponseWriter, r *http.Request) {
	if !h.parseForm(w, r) {
		return
	}
	info, ok := requestInfoFrom(r)
	if !ok {
		http.Error(w, "request context unavailable", http.StatusInternalServerError)
		return
	}
	objectID := r.PathValue("id")
	recordID := r.PathValue("recordID")
	if err := h.repo.DeleteRecord(r.Context(), info.WorkspaceID, objectID, recordID); err != nil {
		if errors.Is(err, ErrNotFound) {
			h.renderError(w, r, http.StatusNotFound, "Record not found", "The record may have been deleted, or it does not belong to this object in this workspace.", "/ext/"+extensionID+"/")
			return
		}
		h.renderError(w, r, http.StatusInternalServerError, "Could not delete record", "The record could not be deleted. Please try again.", "")
		return
	}
	redirectAfterPost(w, r, "/ext/"+extensionID+"/objects/"+objectID, "Record deleted.")
}

func (h *handlers) deleteField(w http.ResponseWriter, r *http.Request) {
	if !h.parseForm(w, r) {
		return
	}
	info, ok := requestInfoFrom(r)
	if !ok {
		http.Error(w, "request context unavailable", http.StatusInternalServerError)
		return
	}
	objectID := r.PathValue("id")
	if !canManageSchema(info.Role) {
		h.renderError(w, r, http.StatusForbidden, "Forbidden", "Only workspace owners and admins can delete fields.", "/ext/"+extensionID+"/objects/"+objectID)
		return
	}
	fieldID := r.PathValue("fieldID")
	if err := h.repo.DeleteField(r.Context(), info.WorkspaceID, objectID, fieldID); err != nil {
		if errors.Is(err, ErrNotFound) {
			h.renderError(w, r, http.StatusNotFound, "Field not found", "The field may have been deleted, or it does not belong to this object in this workspace.", "/ext/"+extensionID+"/")
			return
		}
		h.renderError(w, r, http.StatusInternalServerError, "Could not delete field", "The field could not be deleted. Please try again.", "")
		return
	}
	redirectAfterPost(w, r, "/ext/"+extensionID+"/objects/"+objectID, "Field deleted.")
}

func (h *handlers) deleteObject(w http.ResponseWriter, r *http.Request) {
	if !h.parseForm(w, r) {
		return
	}
	info, ok := requestInfoFrom(r)
	if !ok {
		http.Error(w, "request context unavailable", http.StatusInternalServerError)
		return
	}
	objectID := r.PathValue("id")
	if !canManageSchema(info.Role) {
		h.renderError(w, r, http.StatusForbidden, "Forbidden", "Only workspace owners and admins can delete custom objects.", "/ext/"+extensionID+"/")
		return
	}
	if err := h.repo.DeleteObject(r.Context(), info.WorkspaceID, objectID); err != nil {
		if errors.Is(err, ErrNotFound) {
			h.renderError(w, r, http.StatusNotFound, "Object not found", "The custom object may have been deleted, or it is not available in this workspace.", "/ext/"+extensionID+"/")
			return
		}
		h.renderError(w, r, http.StatusInternalServerError, "Could not delete object", "The object could not be deleted. Please try again.", "")
		return
	}
	redirectAfterPost(w, r, "/ext/"+extensionID+"/", "Object deleted.")
}
