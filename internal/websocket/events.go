package websocket

import (
	"encoding/json"
	"time"
)

// Event types broadcast over WebSocket.
const (
	EventRecordUpdated = "record.updated"
	EventRecordCreated = "record.created"
	EventRecordDeleted = "record.deleted"
	EventNoteAdded     = "note.added"
	EventTaskCreated   = "task.created"
	EventTaskCompleted = "task.completed"
	EventUserPresence  = "user.presence"
	EventTyping        = "typing"
)

// Event is the wire format for WebSocket messages.
type Event struct {
	Type        string    `json:"type"`
	WorkspaceID string    `json:"workspace_id,omitempty"`
	Payload     any       `json:"payload,omitempty"`
	Timestamp   time.Time `json:"timestamp"`
}

// NewEvent builds an event stamped with the current time.
func NewEvent(typ, workspaceID string, payload any) Event {
	return Event{
		Type:        typ,
		WorkspaceID: workspaceID,
		Payload:     payload,
		Timestamp:   time.Now().UTC(),
	}
}

// MarshalEvent serializes an event to JSON.
func MarshalEvent(e Event) ([]byte, error) {
	return json.Marshal(e)
}

// UnmarshalEvent parses a JSON event.
func UnmarshalEvent(b []byte) (Event, error) {
	var e Event
	err := json.Unmarshal(b, &e)
	return e, err
}
