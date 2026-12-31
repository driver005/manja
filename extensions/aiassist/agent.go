package aiassist

import (
	"context"
	"fmt"
	"net/http"
	"strings"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

const maxAgentSteps = 10

// Agent is an autonomous AI agent configured for a workspace.
type Agent struct {
	ID           string    `json:"id"`
	WorkspaceID  string    `json:"workspace_id"`
	Name         string    `json:"name"`
	Description  string    `json:"description"`
	SystemPrompt string    `json:"system_prompt"`
	Tools        []string  `json:"tools"`
	MaxSteps     int       `json:"max_steps"`
	CreatedAt    time.Time `json:"created_at"`
	UpdatedAt    time.Time `json:"updated_at"`
}

// AgentStep records one tool invocation during an agent run.
type AgentStep struct {
	StepNumber int       `json:"step_number"`
	ToolName   string    `json:"tool_name"`
	ToolInput  string    `json:"tool_input"`
	ToolOutput string    `json:"tool_output"`
	Thought    string    `json:"thought"`
	CreatedAt  time.Time `json:"created_at"`
}

// AgentRun is one execution of an agent.
type AgentRun struct {
	ID          string      `json:"id"`
	AgentID     string      `json:"agent_id"`
	WorkspaceID string      `json:"workspace_id"`
	Input       string      `json:"input"`
	Output      string      `json:"output"`
	Steps       []AgentStep `json:"steps"`
	Status      string      `json:"status"`
	CreatedAt   time.Time   `json:"created_at"`
	CompletedAt time.Time   `json:"completed_at"`
}

// AIDeps provides runtime dependencies for agent execution.
type AIDeps struct {
	Records    extension.RecordService
	Settings   extension.SettingStore
	Secrets    extension.SecretStore
	HTTPClient *http.Client
	ActorID    string
	Now        func() time.Time
}

func (d *AIDeps) now() time.Time {
	if d != nil && d.Now != nil {
		return d.Now()
	}
	return time.Now().UTC()
}

// RunAgent executes an agent with a tool-use loop until a final answer or
// MaxSteps is reached.
func RunAgent(ctx context.Context, agent Agent, input string, deps AIDeps) (AgentRun, error) {
	if agent.MaxSteps <= 0 {
		agent.MaxSteps = 5
	}
	if agent.MaxSteps > maxAgentSteps {
		agent.MaxSteps = maxAgentSteps
	}
	now := deps.now()
	run := AgentRun{
		ID:          fmt.Sprintf("run-%d", now.UnixNano()),
		AgentID:     agent.ID,
		WorkspaceID: agent.WorkspaceID,
		Input:       input,
		Status:      "running",
		Steps:       []AgentStep{},
		CreatedAt:   now,
	}
	systemPrompt := strings.TrimSpace(agent.SystemPrompt)
	if systemPrompt == "" {
		systemPrompt = defaultSystemPrompt
	}
	messages := []chatMessage{
		{Role: "system", Content: systemPrompt},
		{Role: "user", Content: input},
	}
	tools := agentTools(agent.Tools)
	cfg, _ := loadSettings(ctx, deps.Settings, agent.WorkspaceID)
	apiKey, _ := deps.apiKey(ctx, agent.WorkspaceID)
	client := deps.HTTPClient
	if client == nil {
		client = newProviderHTTPClient()
	}
	executor := &ToolExecutor{Records: deps.Records, WorkspaceID: agent.WorkspaceID, ActorID: deps.ActorID}

	for step := 1; step <= agent.MaxSteps; step++ {
		if cfg.Provider != providerOpenAI || apiKey == "" {
			// Deterministic fallback: produce a final answer.
			reply, err := replyForText(ctx, deps.Records, agent.WorkspaceID, input)
			if err != nil {
				run.Status = "failed"
				run.CompletedAt = deps.now()
				return run, err
			}
			run.Output = reply
			run.Status = "completed"
			run.CompletedAt = deps.now()
			return run, nil
		}
		msg, err := callProvider(ctx, client, cfg, apiKey, messages, tools)
		if err != nil {
			run.Status = "failed"
			run.CompletedAt = deps.now()
			return run, err
		}
		if len(msg.ToolCalls) == 0 {
			reply := strings.TrimSpace(msg.Content)
			if reply == "" {
				reply = "No answer produced."
			}
			run.Output = reply
			run.Status = "completed"
			run.CompletedAt = deps.now()
			return run, nil
		}
		// Execute tools.
		messages = append(messages, msg)
		for _, tc := range msg.ToolCalls {
			args := tc.Function.Arguments
			output, terr := executor.Execute(ctx, tc.Function.Name, args)
			if terr != nil {
				output = "error: " + terr.Error()
			}
			stepRec := AgentStep{
				StepNumber: step,
				ToolName:   tc.Function.Name,
				ToolInput:  args,
				ToolOutput: output,
				Thought:    strings.TrimSpace(msg.Content),
				CreatedAt:  deps.now(),
			}
			run.Steps = append(run.Steps, stepRec)
			messages = append(messages, chatMessage{
				Role:       "tool",
				Content:    output,
				ToolCallID: tc.ID,
				Name:       tc.Function.Name,
			})
		}
	}
	// Reached max steps without final answer.
	run.Status = "failed"
	run.Output = "Reached maximum steps without a final answer."
	run.CompletedAt = deps.now()
	return run, nil
}

func (d *AIDeps) apiKey(ctx context.Context, workspaceID string) (string, bool) {
	if d == nil || d.Secrets == nil {
		return "", false
	}
	raw, found, err := d.Secrets.GetSecret(ctx, workspaceID, extensionID, secretAPIKey)
	if err != nil || !found {
		return "", false
	}
	key := strings.TrimSpace(string(raw))
	if key == "" {
		return "", false
	}
	return key, true
}

func agentTools(names []string) []ToolDefinition {
	all := ToolDefinitions()
	if len(names) == 0 {
		return all
	}
	set := map[string]bool{}
	for _, n := range names {
		set[strings.TrimSpace(n)] = true
	}
	out := []ToolDefinition{}
	for _, t := range all {
		if set[t.Function.Name] {
			out = append(out, t)
		}
	}
	if len(out) == 0 {
		return all
	}
	return out
}
