package aiassist

import (
	"context"
	"encoding/json"
	"fmt"
	"strings"

	"github.com/driver005/manja/pkg/extension"
)

// ToolDefinition is an OpenAI function-calling tool schema.
type ToolDefinition struct {
	Type     string       `json:"type"`
	Function ToolFunction `json:"function"`
}

type ToolFunction struct {
	Name        string         `json:"name"`
	Description string         `json:"description"`
	Parameters  map[string]any `json:"parameters"`
}

// ToolCall is one tool invocation requested by the model.
type ToolCall struct {
	ID       string `json:"id"`
	Type     string `json:"type"`
	Function struct {
		Name      string `json:"name"`
		Arguments string `json:"arguments"`
	} `json:"function"`
}

// ToolDefinitions returns the schemas advertised to the provider.
func ToolDefinitions() []ToolDefinition {
	return []ToolDefinition{
		{
			Type: "function",
			Function: ToolFunction{
				Name:        "search_records",
				Description: "Search companies, people, or opportunities by name.",
				Parameters: map[string]any{
					"type": "object",
					"properties": map[string]any{
						"query": map[string]any{"type": "string", "description": "Search text."},
						"kind":  map[string]any{"type": "string", "enum": []string{"company", "person", "opportunity"}, "description": "Record kind."},
					},
					"required": []string{"query", "kind"},
				},
			},
		},
		{
			Type: "function",
			Function: ToolFunction{
				Name:        "get_record",
				Description: "Get a specific record by ID and kind.",
				Parameters: map[string]any{
					"type": "object",
					"properties": map[string]any{
						"id":   map[string]any{"type": "string"},
						"kind": map[string]any{"type": "string", "enum": []string{"company", "person", "opportunity"}},
					},
					"required": []string{"id", "kind"},
				},
			},
		},
		{
			Type: "function",
			Function: ToolFunction{
				Name:        "count_records",
				Description: "Count records by kind.",
				Parameters: map[string]any{
					"type": "object",
					"properties": map[string]any{
						"kind": map[string]any{"type": "string", "enum": []string{"company", "person", "opportunity"}},
					},
					"required": []string{"kind"},
				},
			},
		},
		{
			Type: "function",
			Function: ToolFunction{
				Name:        "list_open_opportunities",
				Description: "List open opportunities with amounts.",
				Parameters: map[string]any{
					"type":       "object",
					"properties": map[string]any{},
				},
			},
		},
		{
			Type: "function",
			Function: ToolFunction{
				Name:        "create_note",
				Description: "Create a note on a record.",
				Parameters: map[string]any{
					"type": "object",
					"properties": map[string]any{
						"record_id": map[string]any{"type": "string"},
						"kind":      map[string]any{"type": "string", "enum": []string{"company", "person", "opportunity"}},
						"body":      map[string]any{"type": "string"},
					},
					"required": []string{"record_id", "kind", "body"},
				},
			},
		},
		{
			Type: "function",
			Function: ToolFunction{
				Name:        "create_task",
				Description: "Create a task linked to a record.",
				Parameters: map[string]any{
					"type": "object",
					"properties": map[string]any{
						"title":       map[string]any{"type": "string"},
						"description": map[string]any{"type": "string"},
						"record_id":   map[string]any{"type": "string"},
						"kind":        map[string]any{"type": "string", "enum": []string{"company", "person", "opportunity"}},
					},
					"required": []string{"title"},
				},
			},
		},
	}
}

// ToolExecutor runs a named tool against the record service.
type ToolExecutor struct {
	Records     extension.RecordService
	WorkspaceID string
	ActorID     string
}

func (e *ToolExecutor) Execute(ctx context.Context, name, argsJSON string) (string, error) {
	var args map[string]any
	if strings.TrimSpace(argsJSON) != "" {
		if err := json.Unmarshal([]byte(argsJSON), &args); err != nil {
			return "", fmt.Errorf("invalid tool arguments: %w", err)
		}
	} else {
		args = map[string]any{}
	}
	switch name {
	case "search_records":
		kind := toRecordKind(stringArg(args, "kind"))
		query := stringArg(args, "query")
		records, err := e.Records.ListRecords(ctx, e.WorkspaceID, kind, extension.RecordFilter{Search: query})
		if err != nil {
			return "", err
		}
		return marshalRecords(records), nil
	case "get_record":
		kind := toRecordKind(stringArg(args, "kind"))
		id := stringArg(args, "id")
		rec, err := e.Records.GetRecord(ctx, e.WorkspaceID, kind, id)
		if err != nil {
			return "", err
		}
		raw, _ := json.Marshal(rec)
		return string(raw), nil
	case "count_records":
		kind := toRecordKind(stringArg(args, "kind"))
		records, err := e.Records.ListRecords(ctx, e.WorkspaceID, kind, extension.RecordFilter{})
		if err != nil {
			return "", err
		}
		raw, _ := json.Marshal(map[string]any{"kind": kind, "count": len(records)})
		return string(raw), nil
	case "list_open_opportunities":
		records, err := e.Records.ListRecords(ctx, e.WorkspaceID, extension.RecordOpportunity, extension.RecordFilter{Status: "open"})
		if err != nil {
			return "", err
		}
		return marshalRecords(records), nil
	case "create_note":
		kind := toRecordKind(stringArg(args, "kind"))
		id := stringArg(args, "record_id")
		body := stringArg(args, "body")
		key := "aiassist:note:" + id + ":" + body
		if err := e.Records.AddRecordNoteOnce(ctx, e.WorkspaceID, e.ActorID, kind, id, body, key); err != nil {
			return "", err
		}
		raw, _ := json.Marshal(map[string]any{"ok": true})
		return string(raw), nil
	case "create_task":
		title := stringArg(args, "title")
		desc := stringArg(args, "description")
		relatedType := ""
		relatedID := ""
		if k := stringArg(args, "kind"); k != "" {
			relatedType = string(k)
		}
		if id := stringArg(args, "record_id"); id != "" {
			relatedID = id
		}
		taskID, err := e.Records.CreateTask(ctx, e.WorkspaceID, e.ActorID, extension.TaskInput{
			Title:       title,
			Description: desc,
			RelatedType: relatedType,
			RelatedID:   relatedID,
		})
		if err != nil {
			return "", err
		}
		raw, _ := json.Marshal(map[string]any{"task_id": taskID})
		return string(raw), nil
	default:
		return "", fmt.Errorf("unknown tool %q", name)
	}
}

func stringArg(args map[string]any, key string) string {
	if v, ok := args[key]; ok && v != nil {
		switch t := v.(type) {
		case string:
			return t
		default:
			return fmt.Sprint(t)
		}
	}
	return ""
}

func toRecordKind(s string) extension.RecordKind {
	switch strings.ToLower(strings.TrimSpace(s)) {
	case "company", "companies":
		return extension.RecordCompany
	case "person", "people":
		return extension.RecordPerson
	case "opportunity", "opportunities":
		return extension.RecordOpportunity
	default:
		// allow already-kind values
		return extension.RecordKind(s)
	}
}

func marshalRecords(records []extension.Record) string {
	raw, _ := json.Marshal(records)
	return string(raw)
}
