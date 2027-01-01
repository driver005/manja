package customobjects

import (
	"context"
	"net/http"
	"net/http/httptest"
	"net/url"
	"strings"
	"testing"
)

func TestMemberRecordDetailAndEditRespectFieldRoles(t *testing.T) {
	h, repo, objectID := newPermissionTestEnv(t)
	// Admin creates record with secret value so member cannot read it.
	adminReq := testRequestWithRole(http.MethodPost, "/ext/custom-objects/objects/"+objectID+"/records", url.Values{
		"public": {"p0"}, "secret": {"topsecretvalue"},
	}, "ws-1", "admin")
	adminReq.SetPathValue("id", objectID)
	adminRec := httptest.NewRecorder()
	h.createRecord(adminRec, adminReq)
	if adminRec.Code != http.StatusSeeOther {
		t.Fatalf("admin seed status = %d body=%s", adminRec.Code, adminRec.Body.String())
	}
	records, err := repo.ListRecords(context.Background(), "ws-1", objectID)
	if err != nil || len(records) != 1 {
		t.Fatalf("seed list: %v len=%d", err, len(records))
	}
	recordID := records[0].ID
	base := "/ext/custom-objects/objects/" + objectID + "/records/" + recordID

	// Member detail: sees public, not secret, has Edit link.
	detailReq := testRequestWithRole(http.MethodGet, base, nil, "ws-1", "member")
	detailReq.SetPathValue("id", objectID)
	detailReq.SetPathValue("recordID", recordID)
	detailRec := httptest.NewRecorder()
	h.recordDetail(detailRec, detailReq)
	if detailRec.Code != http.StatusOK {
		t.Fatalf("member detail status = %d", detailRec.Code)
	}
	if strings.Contains(detailRec.Body.String(), "topsecretvalue") {
		t.Fatalf("member detail leaked secret value")
	}
	if !strings.Contains(detailRec.Body.String(), "/edit") {
		t.Fatalf("member with writable fields should see edit link")
	}

	// Member edit: public + member_only inputs present, secret absent.
	editReq := testRequestWithRole(http.MethodGet, base+"/edit", nil, "ws-1", "member")
	editReq.SetPathValue("id", objectID)
	editReq.SetPathValue("recordID", recordID)
	editRec := httptest.NewRecorder()
	h.recordEdit(editRec, editReq)
	if editRec.Code != http.StatusOK {
		t.Fatalf("member edit status = %d", editRec.Code)
	}
	editBody := editRec.Body.String()
	if !strings.Contains(editBody, `name="public"`) || !strings.Contains(editBody, `name="member_only"`) {
		t.Fatalf("member edit should include writable fields")
	}
	if strings.Contains(editBody, `name="secret"`) {
		t.Fatalf("member edit must not include secret input")
	}

	// Member updates public + member_only: secret value must be preserved.
	updReq := testRequestWithRole(http.MethodPost, base+"/update", url.Values{
		"public": {"p1"}, "member_only": {"m1"},
	}, "ws-1", "member")
	updReq.SetPathValue("id", objectID)
	updReq.SetPathValue("recordID", recordID)
	updRec := httptest.NewRecorder()
	h.updateRecord(updRec, updReq)
	if updRec.Code != http.StatusSeeOther {
		t.Fatalf("member update status = %d body=%s", updRec.Code, updRec.Body.String())
	}
	stored, err := repo.GetRecord(context.Background(), "ws-1", objectID, recordID)
	if err != nil {
		t.Fatalf("get updated: %v", err)
	}
	if stored.Data["public"] != "p1" || stored.Data["member_only"] != "m1" || stored.Data["secret"] != "topsecretvalue" {
		t.Fatalf("stored data wrong after member update: %#v", stored.Data)
	}

	// Member attempts to tamper with non-writable secret: 400, value untouched.
	badReq := testRequestWithRole(http.MethodPost, base+"/update", url.Values{
		"public": {"p2"}, "secret": {"hacked"},
	}, "ws-1", "member")
	badReq.SetPathValue("id", objectID)
	badReq.SetPathValue("recordID", recordID)
	badRec := httptest.NewRecorder()
	h.updateRecord(badRec, badReq)
	if badRec.Code != http.StatusBadRequest {
		t.Fatalf("expected 400 for non-writable field tamper, got %d", badRec.Code)
	}
	stored, _ = repo.GetRecord(context.Background(), "ws-1", objectID, recordID)
	if stored.Data["secret"] != "topsecretvalue" || stored.Data["public"] != "p1" {
		t.Fatalf("tampered update modified data: %#v", stored.Data)
	}
}

func TestMemberCannotManageSchemaAndRoleValidation(t *testing.T) {
	h, repo, objectID := newPermissionTestEnv(t)
	fields, err := repo.ListFields(context.Background(), "ws-1", objectID)
	if err != nil || len(fields) == 0 {
		t.Fatalf("list fields: %v", err)
	}
	fieldID := fields[0].ID
	base := "/ext/custom-objects/objects/" + objectID

	cases := []struct {
		method, path string
		form         url.Values
		call         func(http.ResponseWriter, *http.Request)
		pathVals     map[string]string
	}{
		{http.MethodPost, base + "/update", url.Values{"name": {"New"}, "slug": {"new"}}, h.updateObject, map[string]string{"id": objectID}},
		{http.MethodPost, base + "/delete", url.Values{}, h.deleteObject, map[string]string{"id": objectID}},
		{http.MethodPost, base + "/fields", url.Values{"name": {"Extra"}, "type": {"text"}}, h.createField, map[string]string{"id": objectID}},
		{http.MethodPost, base + "/fields/" + fieldID + "/update", url.Values{"name": {"Renamed"}}, h.updateField, map[string]string{"id": objectID, "fieldID": fieldID}},
		{http.MethodPost, base + "/fields/" + fieldID + "/move", url.Values{"direction": {"up"}}, h.moveField, map[string]string{"id": objectID, "fieldID": fieldID}},
		{http.MethodPost, base + "/fields/" + fieldID + "/delete", url.Values{}, h.deleteField, map[string]string{"id": objectID, "fieldID": fieldID}},
	}
	for _, tc := range cases {
		req := testRequestWithRole(tc.method, tc.path, tc.form, "ws-1", "member")
		for k, v := range tc.pathVals {
			req.SetPathValue(k, v)
		}
		rec := httptest.NewRecorder()
		tc.call(rec, req)
		if rec.Code != http.StatusForbidden {
			t.Fatalf("member %s %s: got %d, want 403", tc.method, tc.path, rec.Code)
		}
	}

	// Member detail page hides schema management controls.
	listReq := testRequestWithRole(http.MethodGet, base, nil, "ws-1", "member")
	listReq.SetPathValue("id", objectID)
	listRec := httptest.NewRecorder()
	h.detail(listRec, listReq)
	body := listRec.Body.String()
	if strings.Contains(body, `id="edit-object-form"`) || strings.Contains(body, `action="`+base+`/fields"`) || strings.Contains(body, `id="edit-field-`) {
		t.Fatalf("member detail should hide schema edit forms")
	}

	// Owner invalid role names rejected on create and update.
	badCreate := testRequestWithRole(http.MethodPost, base+"/fields", url.Values{
		"name": {"BadRoles"}, "type": {"text"}, "read_roles": {"superuser"},
	}, "ws-1", "owner")
	badCreate.SetPathValue("id", objectID)
	badRec := httptest.NewRecorder()
	h.createField(badRec, badCreate)
	if badRec.Code != http.StatusBadRequest {
		t.Fatalf("invalid read_roles should return 400, got %d", badRec.Code)
	}

	// Field update without role fields preserves existing roles.
	upd := testRequestWithRole(http.MethodPost, base+"/fields/"+fields[1].ID+"/update", url.Values{
		"name": {"SecretRenamed"},
	}, "ws-1", "owner")
	upd.SetPathValue("id", objectID)
	upd.SetPathValue("fieldID", fields[1].ID)
	updRec := httptest.NewRecorder()
	h.updateField(updRec, upd)
	if updRec.Code != http.StatusSeeOther {
		t.Fatalf("update field status = %d body=%s", updRec.Code, updRec.Body.String())
	}
	after, _ := repo.ListFields(context.Background(), "ws-1", objectID)
	for _, f := range after {
		if f.ID == fields[1].ID {
			if f.Name != "SecretRenamed" || strings.Join(f.ReadRoles, ",") != "admin" || strings.Join(f.WriteRoles, ",") != "admin" {
				t.Fatalf("field roles not preserved on partial update: %#v", f)
			}
		}
	}
}
