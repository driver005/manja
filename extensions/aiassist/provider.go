package aiassist

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"strings"
	"time"
)

const (
	providerTimeout         = 20 * time.Second
	maxProviderResponse     = 1 << 20
	maxProviderErrorSnippet = 512
	defaultSystemPrompt     = "You are a helpful CRM assistant. Answer questions about companies, people, and opportunities in this workspace. Do not invent records."
)

type chatMessage struct {
	Role       string     `json:"role"`
	Content    string     `json:"content,omitempty"`
	ToolCalls  []ToolCall `json:"tool_calls,omitempty"`
	ToolCallID string     `json:"tool_call_id,omitempty"`
	Name       string     `json:"name,omitempty"`
}

type chatCompletionRequest struct {
	Model       string           `json:"model"`
	Messages    []chatMessage    `json:"messages"`
	Tools       []ToolDefinition `json:"tools,omitempty"`
	ToolChoice  string           `json:"tool_choice,omitempty"`
	Temperature float64          `json:"temperature"`
}

type chatCompletionResponse struct {
	Choices []struct {
		Message chatMessage `json:"message"`
	} `json:"choices"`
}

func newProviderHTTPClient() *http.Client {
	return &http.Client{
		Timeout: providerTimeout,
		CheckRedirect: func(*http.Request, []*http.Request) error {
			return http.ErrUseLastResponse
		},
	}
}

// callProvider sends one chat completion request and returns the assistant message.
func callProvider(ctx context.Context, client *http.Client, cfg settingsConfig, apiKey string, messages []chatMessage, tools []ToolDefinition) (chatMessage, error) {
	if err := validateBaseURL(cfg.BaseURL); err != nil {
		return chatMessage{}, fmt.Errorf("invalid provider base URL: %w", err)
	}
	endpoint := strings.TrimRight(strings.TrimSpace(cfg.BaseURL), "/") + "/chat/completions"
	body, err := json.Marshal(chatCompletionRequest{
		Model:       cfg.Model,
		Messages:    messages,
		Tools:       tools,
		ToolChoice:  "auto",
		Temperature: 0.2,
	})
	if err != nil {
		return chatMessage{}, fmt.Errorf("encode AI provider request: %w", err)
	}

	requestCtx, cancel := context.WithTimeout(ctx, providerTimeout)
	defer cancel()
	request, err := http.NewRequestWithContext(requestCtx, http.MethodPost, endpoint, bytes.NewReader(body))
	if err != nil {
		return chatMessage{}, fmt.Errorf("build AI provider request: %w", err)
	}
	request.Header.Set("Authorization", "Bearer "+apiKey)
	request.Header.Set("Content-Type", "application/json")
	request.Header.Set("Accept", "application/json")
	request.Header.Set("User-Agent", "manja-aiassist/1.0")

	if client == nil {
		client = newProviderHTTPClient()
	}
	response, err := client.Do(request)
	if err != nil {
		return chatMessage{}, fmt.Errorf("call AI provider: %w", err)
	}
	defer response.Body.Close()

	if response.StatusCode < 200 || response.StatusCode >= 300 {
		snippet, _ := io.ReadAll(io.LimitReader(response.Body, maxProviderErrorSnippet))
		detail := strings.TrimSpace(string(snippet))
		if apiKey != "" {
			detail = strings.ReplaceAll(detail, apiKey, "[redacted]")
		}
		if detail != "" {
			return chatMessage{}, fmt.Errorf("AI provider returned HTTP %d: %s", response.StatusCode, detail)
		}
		return chatMessage{}, fmt.Errorf("AI provider returned HTTP %d", response.StatusCode)
	}

	raw, err := io.ReadAll(io.LimitReader(response.Body, maxProviderResponse+1))
	if err != nil {
		return chatMessage{}, fmt.Errorf("read AI provider response: %w", err)
	}
	if len(raw) > maxProviderResponse {
		return chatMessage{}, errors.New("AI provider response is too large")
	}
	var parsed chatCompletionResponse
	if err := json.Unmarshal(raw, &parsed); err != nil {
		return chatMessage{}, fmt.Errorf("decode AI provider response: %w", err)
	}
	if len(parsed.Choices) == 0 {
		return chatMessage{}, errors.New("AI provider response has no choices")
	}
	return parsed.Choices[0].Message, nil
}

// generateProviderReply is retained for callers/tests that use the simple API.
func generateProviderReply(ctx context.Context, client *http.Client, cfg settingsConfig, apiKey, content string) (string, error) {
	msg, err := callProvider(ctx, client, cfg, apiKey, []chatMessage{
		{Role: "system", Content: func() string {
			s := strings.TrimSpace(cfg.SystemPrompt)
			if s == "" {
				return defaultSystemPrompt
			}
			return s
		}()},
		{Role: "user", Content: content},
	}, nil)
	if err != nil {
		return "", err
	}
	reply := strings.TrimSpace(msg.Content)
	if reply == "" {
		return "", errors.New("AI provider returned an empty reply")
	}
	return reply, nil
}
