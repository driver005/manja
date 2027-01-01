package customobjects

import (
	"errors"
	"net/http"

	"github.com/driver005/manja/pkg/extension"
)

type recordDetailView struct {
	CSRFToken string
	CanWrite  bool
	Object    Object
	Record    Record
	Fields    []Field
	Values    map[string]string
}

type recordEditView struct {
	CSRFToken   string
	Object      Object
	Record      Record
	FieldInputs []fieldInputView
	FieldError  string
}

var errNoRequestInfo = errors.New("request context unavailable")

func (h *handlers) updateObject(w http.ResponseWriter, r *http.Request) {
	if !h.parseForm(w, r) {
		return
	}
	info, ok := requestInfoFrom(r)
	if !ok {
		http.Error(w, "request context unavailable", http.StatusInternalServerError)
		return
	}
	objectID := r.PathValue("id")
	backURL := "/ext/" + extensionID + "/objects/" + objectID
	if !canManageSchema(info.Role) {
		h.renderError(w, r, http.StatusForbidden, "Forbidden", "Only workspace owners and admins can edit custom objects.", backURL)
		return
	}
	name, slug, errMsg := validateObjectInput(r.PostFormValue("name"), r.PostFormValue("slug"))
	if errMsg != "" {
		h.renderError(w, r, http.StatusBadRequest, "Invalid object", errMsg, backURL)
		return
	}
	if _, err := h.repo.UpdateObject(r.Context(), info.WorkspaceID, objectID, name, slug); err != nil {
		switch {
		case errors.Is(err, ErrDuplicate):
			h.renderError(w, r, http.StatusBadRequest, "Duplicate slug", "An object with that slug already exists.", backURL)
		case errors.Is(err, ErrNotFound):
			h.renderError(w, r, http.StatusNotFound, "Object not found", "The custom object may have been deleted.", "/ext/"+extensionID+"/")
		default:
			h.renderError(w, r, http.StatusInternalServerError, "Could not update object", "The object could not be updated. Please try again.", backURL)
		}
		return
	}
	redirectAfterPost(w, r, backURL, "Object updated.")
}

func (h *handlers) updateField(w http.ResponseWriter, r *http.Request) {
	if !h.parseForm(w, r) {
		return
	}
	info, ok := requestInfoFrom(r)
	if !ok {
		http.Error(w, "request context unavailable", http.StatusInternalServerError)
		return
	}
	objectID := r.PathValue("id")
	fieldID := r.PathValue("fieldID")
	backURL := "/ext/" + extensionID + "/objects/" + objectID
	if !canManageSchema(info.Role) {
		h.renderError(w, r, http.StatusForbidden, "Forbidden", "Only workspace owners and admins can edit fields.", backURL)
		return
	}
	fields, err := h.repo.ListFields(r.Context(), info.WorkspaceID, objectID)
	if err != nil {
		h.renderError(w, r, http.StatusInternalServerError, "Could not load fields", "The object fields could not be loaded.", backURL)
		return
	}
	var existing *Field
	for i := range fields {
		if fields[i].ID == fieldID {
			existing = &fields[i]
			break
		}
	}
	if existing == nil {
		h.renderError(w, r, http.StatusNotFound, "Field not found", "The field may have been deleted.", backURL)
		return
	}
	rawOptions := r.PostFormValue("options")
	required := parseFormBool(r.PostForm["required"])
	input, errMsg := validateFieldInput(r.PostFormValue("name"), existing.FieldType, rawOptions, required)
	if errMsg != "" {
		h.renderError(w, r, http.StatusBadRequest, "Invalid field", errMsg, backURL)
		return
	}
	input.FieldKey = existing.FieldKey
	input.Type = existing.FieldType
	if _, present := r.PostForm["read_roles"]; present {
		input.ReadRoles = parseRoleList(r.PostFormValue("read_roles"))
	} else {
		input.ReadRoles = append([]string{}, existing.ReadRoles...)
	}
	if _, present := r.PostForm["write_roles"]; present {
		input.WriteRoles = parseRoleList(r.PostFormValue("write_roles"))
	} else {
		input.WriteRoles = append([]string{}, existing.WriteRoles...)
	}
	if !validFieldRoles(input.ReadRoles) || !validFieldRoles(input.WriteRoles) {
		h.renderError(w, r, http.StatusBadRequest, "Invalid field roles", "Roles must be chosen from owner, admin, member.", backURL)
		return
	}
	if _, err := h.repo.UpdateField(r.Context(), info.WorkspaceID, objectID, fieldID, input); err != nil {
		if errors.Is(err, ErrNotFound) {
			h.renderError(w, r, http.StatusNotFound, "Field not found", "The field may have been deleted.", backURL)
			return
		}
		h.renderError(w, r, http.StatusInternalServerError, "Could not update field", "The field could not be updated.", backURL)
		return
	}
	redirectAfterPost(w, r, backURL, "Field updated.")
}

func (h *handlers) moveField(w http.ResponseWriter, r *http.Request) {
	if !h.parseForm(w, r) {
		return
	}
	info, ok := requestInfoFrom(r)
	if !ok {
		http.Error(w, "request context unavailable", http.StatusInternalServerError)
		return
	}
	objectID := r.PathValue("id")
	backURL := "/ext/" + extensionID + "/objects/" + objectID
	if !canManageSchema(info.Role) {
		h.renderError(w, r, http.StatusForbidden, "Forbidden", "Only workspace owners and admins can reorder fields.", backURL)
		return
	}
	direction := r.PostFormValue("direction")
	if direction != "up" && direction != "down" {
		h.renderError(w, r, http.StatusBadRequest, "Invalid direction", "Direction must be up or down.", backURL)
		return
	}
	if err := h.repo.MoveField(r.Context(), info.WorkspaceID, objectID, r.PathValue("fieldID"), direction); err != nil {
		if errors.Is(err, ErrNotFound) {
			h.renderError(w, r, http.StatusNotFound, "Field not found", "The field may have been deleted.", backURL)
			return
		}
		h.renderError(w, r, http.StatusInternalServerError, "Could not move field", "The field order could not be saved.", backURL)
		return
	}
	redirectAfterPost(w, r, backURL, "Field order updated.")
}

func recordFormValues(fields []Field, data map[string]any) map[string]string {
	values := make(map[string]string, len(fields))
	for _, field := range fields {
		raw := data[field.FieldKey]
		if field.FieldType == "checkbox" {
			if checked, ok := raw.(bool); ok && checked {
				values[field.FieldKey] = "1"
			} else {
				values[field.FieldKey] = "0"
			}
			continue
		}
		values[field.FieldKey] = formatRecordValue(field, raw)
	}
	return values
}

func (h *handlers) loadRecordContext(r *http.Request) (string, string, Object, []Field, Record, error) {
	info, ok := requestInfoFrom(r)
	if !ok {
		return "", "", Object{}, nil, Record{}, errNoRequestInfo
	}
	workspaceID := info.WorkspaceID
	objectID := r.PathValue("id")
	recordID := r.PathValue("recordID")
	object, err := h.repo.GetObject(r.Context(), workspaceID, objectID)
	if err != nil {
		return workspaceID, objectID, Object{}, nil, Record{}, err
	}
	fields, err := h.repo.ListFields(r.Context(), workspaceID, objectID)
	if err != nil {
		return workspaceID, objectID, Object{}, nil, Record{}, err
	}
	record, err := h.repo.GetRecord(r.Context(), workspaceID, objectID, recordID)
	if err != nil {
		return workspaceID, objectID, Object{}, nil, Record{}, err
	}
	return workspaceID, objectID, object, fields, record, nil
}

func (h *handlers) renderRecordError(w http.ResponseWriter, r *http.Request, objectID string, err error, action string) {
	backURL := "/ext/" + extensionID + "/objects/" + objectID
	switch {
	case errors.Is(err, errNoRequestInfo):
		http.Error(w, "request context unavailable", http.StatusInternalServerError)
	case errors.Is(err, ErrNotFound):
		h.renderError(w, r, http.StatusNotFound, "Not found", "The custom object or record may have been deleted.", backURL)
	default:
		h.renderError(w, r, http.StatusInternalServerError, "Could not load data", "The "+action+" data could not be loaded. Please try again.", backURL)
	}
}

func (h *handlers) recordDetail(w http.ResponseWriter, r *http.Request) {
	_, _, object, allFields, record, err := h.loadRecordContext(r)
	if err != nil {
		h.renderRecordError(w, r, r.PathValue("id"), err, "record")
		return
	}
	info, _ := requestInfoFrom(r)
	fields := filterReadableFields(allFields, info.Role)
	values := make(map[string]string, len(fields))
	canWrite := false
	for _, field := range fields {
		values[field.FieldKey] = formatRecordValue(field, record.Data[field.FieldKey])
		if fieldWritableBy(field, info.Role) {
			canWrite = true
		}
	}
	body, err := executePage("record_detail", recordDetailView{
		CSRFToken: info.CSRFToken, CanWrite: canWrite, Object: object,
		Record: record, Fields: fields, Values: values,
	})
	if err != nil {
		h.logger.Error("record detail template error", "error", err)
		h.renderError(w, r, http.StatusInternalServerError, "Could not render page", "The page could not be rendered.", "")
		return
	}
	h.writePage(w, r, http.StatusOK, extension.Page{
		Title: object.Name + " record", Subtitle: "Record detail", Active: extensionID, Body: body,
	})
}

func (h *handlers) renderRecordEdit(w http.ResponseWriter, r *http.Request, infoRole, csrfToken string, object Object, record Record, allFields []Field, values map[string]string, errs map[string]string, errMsg string, status int) {
	body, err := executePage("record_edit", recordEditView{
		CSRFToken: csrfToken, Object: object, Record: record,
		FieldInputs: buildFieldInputs(allFields, values, errs, infoRole),
		FieldError:  errMsg,
	})
	if err != nil {
		h.logger.Error("record edit template error", "error", err)
		h.renderError(w, r, http.StatusInternalServerError, "Could not render page", "The page could not be rendered.", "")
		return
	}
	h.writePage(w, r, status, extension.Page{
		Title: "Edit " + object.Name, Subtitle: "Edit record", Active: extensionID, Body: body,
	})
}

func (h *handlers) recordEdit(w http.ResponseWriter, r *http.Request) {
	_, _, object, allFields, record, err := h.loadRecordContext(r)
	if err != nil {
		h.renderRecordError(w, r, r.PathValue("id"), err, "record")
		return
	}
	info, _ := requestInfoFrom(r)
	writable := filterWritableFields(allFields, info.Role)
	h.renderRecordEdit(w, r, info.Role, info.CSRFToken, object, record, allFields, recordFormValues(writable, record.Data), nil, "", http.StatusOK)
}

func (h *handlers) updateRecord(w http.ResponseWriter, r *http.Request) {
	if !h.parseForm(w, r) {
		return
	}
	_, objectID, object, allFields, existing, err := h.loadRecordContext(r)
	if err != nil {
		h.renderRecordError(w, r, r.PathValue("id"), err, "record")
		return
	}
	info, _ := requestInfoFrom(r)
	for _, field := range allFields {
		if !fieldWritableBy(field, info.Role) && len(r.PostForm[field.FieldKey]) > 0 {
			h.renderRecordEdit(w, r, info.Role, info.CSRFToken, object, existing, allFields,
				recordFormValues(filterWritableFields(allFields, info.Role), existing.Data), nil,
				"Field "+field.FieldKey+" cannot be written by your role.", http.StatusBadRequest)
			return
		}
	}
	writable := filterWritableFields(allFields, info.Role)
	data, errs, retained := validateRecord(writable, r.PostForm)
	if len(errs) > 0 {
		h.renderRecordEdit(w, r, info.Role, info.CSRFToken, object, existing, allFields, retained, errs,
			"Please correct the highlighted errors.", http.StatusBadRequest)
		return
	}
	merged := make(map[string]any, len(existing.Data)+len(data))
	for key, value := range existing.Data {
		merged[key] = value
	}
	for key, value := range data {
		merged[key] = value
	}
	updated, err := h.repo.UpdateRecord(r.Context(), info.WorkspaceID, objectID, existing.ID, merged)
	if err != nil {
		h.renderError(w, r, http.StatusInternalServerError, "Could not update record", "The record could not be saved.", "/ext/"+extensionID+"/objects/"+objectID)
		return
	}
	redirectAfterPost(w, r, "/ext/"+extensionID+"/objects/"+objectID+"/records/"+updated.ID, "Record updated.")
}
