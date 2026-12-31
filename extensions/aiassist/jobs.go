package aiassist

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"strings"

	"github.com/driver005/manja/pkg/extension"
)

type generateReplyPayload struct {
	WorkspaceID    string `json:"workspace_id"`
	ConversationID string `json:"conversation_id"`
	UserMessageID  string `json:"user_message_id"`
	Content        string `json:"content"`
}

// generateReply fulfills one durable reply job. It is idempotent: an existing
// assistant reply for the target user message is a no-op, and inserts use a
// partial unique index on reply_to as a second guard against duplicates.
func (h *handler) generateReply(ctx context.Context, job extension.Job) error {
	if strings.TrimSpace(job.WorkspaceID) == "" {
		return errors.New("aiassist reply job is missing workspace_id")
	}
	var payload generateReplyPayload
	if err := json.Unmarshal(job.Payload, &payload); err != nil {
		return fmt.Errorf("decode aiassist reply job payload: %w", err)
	}
	if payload.WorkspaceID != "" && payload.WorkspaceID != job.WorkspaceID {
		return errors.New("aiassist reply job workspace mismatch")
	}
	if strings.TrimSpace(payload.ConversationID) == "" || strings.TrimSpace(payload.UserMessageID) == "" {
		return errors.New("aiassist reply job payload is missing conversation_id or user_message_id")
	}

	_, messages, err := h.repo.GetConversationByID(ctx, job.WorkspaceID, payload.ConversationID)
	if errors.Is(err, ErrNotFound) {
		return nil
	}
	if err != nil {
		return err
	}
	var userMessage *Message
	for i := range messages {
		if messages[i].ID == payload.UserMessageID {
			if messages[i].Role != "user" {
				return errors.New("aiassist reply job target is not a user message")
			}
			userMessage = &messages[i]
			break
		}
	}
	if userMessage == nil {
		return nil
	}
	content := strings.TrimSpace(userMessage.Content)
	if content == "" {
		content = strings.TrimSpace(payload.Content)
	}
	if content == "" {
		return errors.New("aiassist reply job user message is empty")
	}

	exists, err := h.repo.ReplyExists(ctx, job.WorkspaceID, payload.UserMessageID)
	if err != nil {
		return err
	}
	if exists {
		return nil
	}
	reply, err := h.generateResponse(ctx, job.WorkspaceID, content)
	if err != nil {
		return err
	}
	if _, _, err := h.repo.AddReplyMessage(ctx, job.WorkspaceID, payload.ConversationID, payload.UserMessageID, reply); err != nil {
		return fmt.Errorf("store assistant reply: %w", err)
	}
	return nil
}

func (h *handler) generateResponse(ctx context.Context, workspaceID, content string) (string, error) {
	cfg, err := loadSettings(ctx, h.settings, workspaceID)
	if err != nil {
		return "", err
	}
	if cfg.Provider != providerOpenAI {
		return h.replyFor(ctx, workspaceID, content)
	}
	key, ok := h.apiKey(ctx, workspaceID)
	if !ok {
		return h.replyFor(ctx, workspaceID, content)
	}
	return generateProviderReply(ctx, h.httpClient, cfg, key, content)
}
