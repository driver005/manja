package websocket

import (
	"encoding/json"
	"testing"
)

func TestEventMarshalRoundTrip(t *testing.T) {
	e := NewEvent(EventRecordCreated, "ws1", map[string]int{"count": 3})
	b, err := MarshalEvent(e)
	if err != nil {
		t.Fatal(err)
	}
	got, err := UnmarshalEvent(b)
	if err != nil {
		t.Fatal(err)
	}
	if got.Type != EventRecordCreated {
		t.Fatalf("type %s", got.Type)
	}
	if got.WorkspaceID != "ws1" {
		t.Fatalf("ws %s", got.WorkspaceID)
	}
	// payload unmarshals as map[string]interface{}
	p, _ := got.Payload.(map[string]interface{})
	if p["count"].(float64) != 3 {
		t.Fatalf("payload %+v", got.Payload)
	}
	// ensure valid JSON
	var raw map[string]any
	if err := json.Unmarshal(b, &raw); err != nil {
		t.Fatal(err)
	}
}

func TestEventConstants(t *testing.T) {
	types := []string{EventRecordUpdated, EventRecordCreated, EventRecordDeleted, EventNoteAdded, EventTaskCreated, EventTaskCompleted, EventUserPresence, EventTyping}
	seen := map[string]bool{}
	for _, ty := range types {
		if seen[ty] {
			t.Fatalf("duplicate %s", ty)
		}
		seen[ty] = true
	}
}
