package apitokens

import (
	"context"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/driver005/manja/pkg/extension"
)

type recordingCustomObjects struct {
	*fakeCustomObjects
	seen []extension.RequestInfo
}

func (r *recordingCustomObjects) capture(ctx context.Context) {
	info, ok := extension.RequestInfoFromContext(ctx)
	if !ok {
		r.seen = append(r.seen, extension.RequestInfo{})
		return
	}
	r.seen = append(r.seen, info)
}

func (r *recordingCustomObjects) ListCustomObjects(ctx context.Context, ws string) ([]extension.CustomObject, error) {
	r.capture(ctx)
	return r.fakeCustomObjects.ListCustomObjects(ctx, ws)
}

func (r *recordingCustomObjects) ListCustomObjectRecords(ctx context.Context, ws, obj string, limit int) ([]extension.CustomObjectRecord, error) {
	r.capture(ctx)
	return r.fakeCustomObjects.ListCustomObjectRecords(ctx, ws, obj, limit)
}

func (r *recordingCustomObjects) GetCustomObjectRecord(ctx context.Context, ws, obj, id string) (extension.CustomObjectRecord, error) {
	r.capture(ctx)
	return r.fakeCustomObjects.GetCustomObjectRecord(ctx, ws, obj, id)
}

func (r *recordingCustomObjects) CreateCustomObjectRecord(ctx context.Context, ws, obj string, data map[string]any) (extension.CustomObjectRecord, error) {
	r.capture(ctx)
	return r.fakeCustomObjects.CreateCustomObjectRecord(ctx, ws, obj, data)
}

func (r *recordingCustomObjects) UpdateCustomObjectRecord(ctx context.Context, ws, obj, id string, data map[string]any) (extension.CustomObjectRecord, error) {
	r.capture(ctx)
	return r.fakeCustomObjects.UpdateCustomObjectRecord(ctx, ws, obj, id, data)
}

func (r *recordingCustomObjects) DeleteCustomObjectRecord(ctx context.Context, ws, obj, id string) error {
	r.capture(ctx)
	return r.fakeCustomObjects.DeleteCustomObjectRecord(ctx, ws, obj, id)
}

func TestCustomObjectHandlersPropagateTokenUserInRequestInfo(t *testing.T) {
	store := newFakeTokenStore()
	records := newFakeRecords()
	enablement := &fakeEnablement{enabled: map[string]bool{"ws-1": true}}
	raw, token := seedToken(t, store, "ws-1", "user-42", []string{"read", "write"})
	p := newTestPlugin(store, records, enablement)
	recorder := &recordingCustomObjects{fakeCustomObjects: newFakeCustomObjects()}
	recorder.addObject("ws-1", extension.CustomObject{
		ID: "obj-1", Name: "Ticket", Slug: "ticket",
		Fields: []extension.CustomObjectField{{ID: "f1", ObjectID: "obj-1", Name: "Title", Key: "title", Type: "text"}},
	})
	p.deps.CustomObjects = recorder

	call := func(h http.HandlerFunc, method, target string, pv map[string]string, body string) int {
		req := httptest.NewRequest(method, target, strings.NewReader(body))
		if body != "" {
			req.Header.Set("Content-Type", "application/json")
		}
		req.Header.Set("Authorization", "Bearer "+raw)
		for k, v := range pv {
			req.SetPathValue(k, v)
		}
		rec := httptest.NewRecorder()
		h(rec, req)
		return rec.Code
	}

	if code := call(p.handleListCustomObjects(http.MethodGet), http.MethodGet, "/ext/api/v1/custom-objects", nil, ""); code != http.StatusOK {
		t.Fatalf("list status %d", code)
	}
	if code := call(p.handleListCustomObjectRecords(http.MethodGet), http.MethodGet, "/ext/api/v1/custom-objects/ticket/records", map[string]string{"slug": "ticket"}, ""); code != http.StatusOK {
		t.Fatalf("list records status %d", code)
	}
	if code := call(p.handleCreateCustomObjectRecord(http.MethodPost), http.MethodPost, "/ext/api/v1/custom-objects/ticket/records", map[string]string{"slug": "ticket"}, `{"title":"Hi"}`); code != http.StatusCreated {
		t.Fatalf("create status %d", code)
	}
	created, _ := recorder.fakeCustomObjects.ListCustomObjectRecords(context.Background(), "ws-1", "ticket", 1)
	if len(created) != 1 {
		t.Fatalf("expected created record")
	}
	rid := created[0].ID
	pv := map[string]string{"slug": "ticket", "recordID": rid}
	if code := call(p.handleGetCustomObjectRecord(http.MethodGet), http.MethodGet, "/x", pv, ""); code != http.StatusOK {
		t.Fatalf("get status %d", code)
	}
	if code := call(p.handleUpdateCustomObjectRecord(http.MethodPatch), http.MethodPatch, "/x", pv, `{"title":"Bye"}`); code != http.StatusOK {
		t.Fatalf("update status %d", code)
	}
	if code := call(p.handleDeleteCustomObjectRecord(http.MethodDelete), http.MethodDelete, "/x", pv, ""); code != http.StatusNoContent {
		t.Fatalf("delete status %d", code)
	}

	if len(recorder.seen) != 6 {
		t.Fatalf("expected 6 captured contexts, got %d", len(recorder.seen))
	}
	for i, info := range recorder.seen {
		if info.WorkspaceID != token.WorkspaceID || info.UserID != "user-42" {
			t.Fatalf("call %d missing token identity in RequestInfo: %#v", i, info)
		}
	}
}
