package web

import (
	"net"
	"bytes"
	"context"
	"crypto/hmac"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"os"
	"strconv"
	"strings"
	"time"

	"github.com/driver005/manja/internal/store"
)

// SlackTeamsPage view data.
type slackTeamsViewData = SlackTeamsPage

func (s *Server) slackTeamsIndex(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	configs, err := s.store.ListSlackTeamsConfigs(r.Context(), auth.Identity.Workspace.ID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	data := SlackTeamsPage{
		Page:                   s.page(r, "Integrations", "settings"),
		Configs:                configs,
		NotifyOnNewCompany:     true,
		NotifyOnNewPerson:      true,
		NotifyOnNewOpportunity: true,
		NotifyOnStageChange:    true,
		NotifyOnTaskDue:        true,
	}
	s.render(w, r, http.StatusOK, "slack_teams", data)
}

func (s *Server) slackTeamsCreate(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID

	providerType := strings.TrimSpace(r.PostFormValue("provider_type"))
	name := strings.TrimSpace(r.PostFormValue("name"))
	webhookURL := strings.TrimSpace(r.PostFormValue("webhook_url"))
	botToken := strings.TrimSpace(r.PostFormValue("bot_token"))
	channelID := strings.TrimSpace(r.PostFormValue("channel_id"))
	enabled := r.PostFormValue("enabled") == "on"
	if providerType != "slack" && providerType != "teams" {
		redirectFlash(w, r, "/settings/integrations", "Invalid provider type.")
		return
	}
	if name == "" || webhookURL == "" {
		redirectFlash(w, r, "/settings/integrations", "Name and webhook URL are required.")
		return
	}

	cfg := store.SlackTeamsConfig{
		WorkspaceID:            workspaceID,
		ProviderType:           providerType,
		Name:                   name,
		Enabled:                enabled,
		WebhookURL:             webhookURL,
		BotToken:               botToken,
		ChannelID:              channelID,
		NotifyOnNewCompany:     r.PostFormValue("notify_on_new_company") == "on",
		NotifyOnNewPerson:      r.PostFormValue("notify_on_new_person") == "on",
		NotifyOnNewOpportunity: r.PostFormValue("notify_on_new_opportunity") == "on",
		NotifyOnStageChange:    r.PostFormValue("notify_on_stage_change") == "on",
		NotifyOnTaskDue:        r.PostFormValue("notify_on_task_due") == "on",
		NotifyOnNoteAdded:      r.PostFormValue("notify_on_note_added") == "on",
	}
	if _, err := s.store.CreateSlackTeamsConfig(r.Context(), cfg); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/settings/integrations", "Integration created.")
}

func (s *Server) slackTeamsUpdate(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	id := r.PathValue("id")

	updates := map[string]any{}
	if v := strings.TrimSpace(r.PostFormValue("provider_type")); v != "" {
		updates["provider_type"] = v
	}
	if v := strings.TrimSpace(r.PostFormValue("name")); v != "" {
		updates["name"] = v
	}
	updates["webhook_url"] = strings.TrimSpace(r.PostFormValue("webhook_url"))
	updates["bot_token"] = strings.TrimSpace(r.PostFormValue("bot_token"))
	updates["channel_id"] = strings.TrimSpace(r.PostFormValue("channel_id"))
	updates["enabled"] = r.PostFormValue("enabled") == "on"
	updates["notify_on_new_company"] = r.PostFormValue("notify_on_new_company") == "on"
	updates["notify_on_new_person"] = r.PostFormValue("notify_on_new_person") == "on"
	updates["notify_on_new_opportunity"] = r.PostFormValue("notify_on_new_opportunity") == "on"
	updates["notify_on_stage_change"] = r.PostFormValue("notify_on_stage_change") == "on"
	updates["notify_on_task_due"] = r.PostFormValue("notify_on_task_due") == "on"
	updates["notify_on_note_added"] = r.PostFormValue("notify_on_note_added") == "on"

	if err := s.store.UpdateSlackTeamsConfig(r.Context(), workspaceID, id, updates); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/settings/integrations", "Integration updated.")
}

func (s *Server) slackTeamsDelete(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	id := r.PathValue("id")
	if err := s.store.DeleteSlackTeamsConfig(r.Context(), auth.Identity.Workspace.ID, id); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/settings/integrations", "Integration deleted.")
}

func (s *Server) slackTeamsToggle(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	id := r.PathValue("id")
	cfg, err := s.store.GetSlackTeamsConfig(r.Context(), workspaceID, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	if err := s.store.UpdateSlackTeamsConfig(r.Context(), workspaceID, id, map[string]any{"enabled": !cfg.Enabled}); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/settings/integrations", "Integration updated.")
}

func (s *Server) slackTeamsTest(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	id := r.PathValue("id")
	cfg, err := s.store.GetSlackTeamsConfig(r.Context(), workspaceID, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	msg := "Test notification from Manja CRM."
	var sendErr error
	if cfg.ProviderType == "slack" {
		sendErr = sendSlackWebhook(r.Context(), cfg.WebhookURL, map[string]any{
			"text": msg,
			"blocks": []map[string]any{
				{"type": "header", "text": map[string]any{"type": "plain_text", "text": "Manja Test"}},
				{"type": "section", "text": map[string]any{"type": "mrkdwn", "text": msg}},
			},
		})
	} else {
		sendErr = sendTeamsWebhook(r.Context(), cfg.WebhookURL, map[string]any{
			"@type":    "MessageCard",
			"@context": "http://schema.org/extensions",
			"summary":  msg,
			"sections": []map[string]any{
				{"activityTitle": "Manja Test", "text": msg},
			},
		})
	}
	status := "sent"
	errMsg := ""
	if sendErr != nil {
		status = "failed"
		errMsg = sendErr.Error()
	}
	_, _ = s.store.CreateSlackTeamsMessage(r.Context(), store.SlackTeamsMessage{
		WorkspaceID:  workspaceID,
		ConfigID:     cfg.ID,
		Channel:      cfg.ChannelID,
		MessageType:  "test",
		Content:      msg,
		Status:       status,
		ErrorMessage: errMsg,
	})
	if sendErr != nil {
		redirectFlash(w, r, "/settings/integrations", "Test failed: "+errMsg)
		return
	}
	redirectFlash(w, r, "/settings/integrations", "Test message sent.")
}

// Webhook senders
func sendSlackWebhook(ctx context.Context, webhookURL string, payload map[string]any) error {
	if err := validateWebhookDestination(webhookURL); err != nil { return err }
	body, _ := json.Marshal(payload)
	mkReq := func() (*http.Request, error) {
		req, err := http.NewRequestWithContext(ctx, http.MethodPost, webhookURL, bytes.NewReader(body))
		if err != nil { return nil, err }
		req.Header.Set("Content-Type", "application/json")
		return req, nil
	}
	req, err := mkReq()
	if err != nil { return err }
	client := &http.Client{Timeout: 10 * time.Second}
	resp, err := client.Do(req)
	if err != nil { return err }
	defer resp.Body.Close()
	if resp.StatusCode == http.StatusTooManyRequests {
		retryAfter := resp.Header.Get("Retry-After")
		seconds, _ := strconv.Atoi(retryAfter)
		if seconds <= 0 { seconds = 1 }
		if seconds > 5 { seconds = 5 }
		time.Sleep(time.Duration(seconds) * time.Second)
		req2, err := mkReq()
		if err != nil { return err }
		resp2, err := client.Do(req2)
		if err != nil { return err }
		defer resp2.Body.Close()
		if resp2.StatusCode >= 300 {
			b, _ := io.ReadAll(io.LimitReader(resp2.Body, 4096))
			return fmt.Errorf("slack webhook %d: %s", resp2.StatusCode, string(b))
		}
		return nil
	}
	if resp.StatusCode >= 300 {
		b, _ := io.ReadAll(io.LimitReader(resp.Body, 4096))
		return fmt.Errorf("slack webhook %d: %s", resp.StatusCode, string(b))
	}
	return nil
}

func validateWebhookDestination(raw string) error {
	u, err := url.Parse(strings.TrimSpace(raw))
	if err != nil || u.Hostname() == "" {
		return fmt.Errorf("invalid webhook url")
	}
	if u.Scheme != "http" && u.Scheme != "https" {
		return fmt.Errorf("webhook url must use http or https")
	}
	host := strings.ToLower(u.Hostname())
	if host == "localhost" || strings.HasSuffix(host, ".local") {
		return fmt.Errorf("webhook host is not allowed")
	}
	if ip := net.ParseIP(host); ip != nil {
		if ip.IsLoopback() || ip.IsPrivate() || ip.IsLinkLocalUnicast() || ip.IsLinkLocalMulticast() || ip.IsMulticast() || ip.IsUnspecified() {
			return fmt.Errorf("webhook host is not allowed")
		}
	}
	return nil
}

func sendTeamsWebhook(ctx context.Context, webhookURL string, payload map[string]any) error {
	if err := validateWebhookDestination(webhookURL); err != nil { return err }
	body, _ := json.Marshal(payload)
	req, err := http.NewRequestWithContext(ctx, http.MethodPost, webhookURL, bytes.NewReader(body))
	if err != nil {
		return err
	}
	req.Header.Set("Content-Type", "application/json")
	client := &http.Client{Timeout: 10 * time.Second}
	resp, err := client.Do(req)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	if resp.StatusCode >= 300 {
		b, _ := io.ReadAll(io.LimitReader(resp.Body, 4096))
		return fmt.Errorf("teams webhook %d: %s", resp.StatusCode, string(b))
	}
	return nil
}

// Slack bot webhook (slash commands)
func (s *Server) slackBotWebhook(w http.ResponseWriter, r *http.Request) {
	// verify signature if secret present
	secret := os.Getenv("SLACK_SIGNING_SECRET")
	if secret != "" {
		ts := r.Header.Get("X-Slack-Request-Timestamp")
		sig := r.Header.Get("X-Slack-Signature")
		body, _ := io.ReadAll(r.Body)
		r.Body = io.NopCloser(bytes.NewReader(body))
		if !verifySlackSignature(secret, ts, string(body), sig) {
			w.WriteHeader(http.StatusUnauthorized)
			return
		}
	}
	_ = r.ParseForm()
	text := strings.TrimSpace(r.FormValue("text"))
	cmd := strings.Fields(text)

	resp := map[string]any{"response_type": "ephemeral"}
	switch {
	case len(cmd) == 0 || cmd[0] == "help":
		resp["text"] = "Available commands:\n/manja search <query>\n/manja create company <name>\n/manja create person <name> <email>\n/manja create task <title>\n/manja help"
	case cmd[0] == "search":
		query := strings.Join(cmd[1:], " ")
		// workspace unknown; best-effort no results
		resp["text"] = fmt.Sprintf("Search results for %q (run from Slack workspace mapping not configured).", query)
	case len(cmd) >= 3 && cmd[0] == "create" && cmd[1] == "company":
		name := strings.Join(cmd[2:], " ")
		resp["text"] = fmt.Sprintf("Company %q creation requested.", name)
	case len(cmd) >= 4 && cmd[0] == "create" && cmd[1] == "person":
		name := cmd[2]
		email := cmd[3]
		resp["text"] = fmt.Sprintf("Person %s <%s> creation requested.", name, email)
	case len(cmd) >= 3 && cmd[0] == "create" && cmd[1] == "task":
		title := strings.Join(cmd[2:], " ")
		resp["text"] = fmt.Sprintf("Task %q creation requested.", title)
	default:
		resp["text"] = "Unknown command. Try /manja help."
	}
	w.Header().Set("Content-Type", "application/json")
	_ = json.NewEncoder(w).Encode(resp)
}

func verifySlackSignature(secret, timestamp, body, signature string) bool {
	if timestamp == "" || signature == "" {
		return false
	}
	ts, err := strconv.ParseInt(timestamp, 10, 64)
	if err != nil {
		return false
	}
	if time.Now().Unix()-ts > 300 {
		return false
	}
	mac := hmac.New(sha256.New, []byte(secret))
	mac.Write([]byte("v0:" + timestamp + ":" + body))
	expected := "v0=" + hex.EncodeToString(mac.Sum(nil))
	return hmac.Equal([]byte(expected), []byte(signature))
}

// Teams bot webhook
func (s *Server) teamsBotWebhook(w http.ResponseWriter, r *http.Request) {
	// verify token if provided via query/header
	token := r.Header.Get("Authorization")
	if expected := os.Getenv("TEAMS_BOT_TOKEN"); expected != "" {
		if token != "Bearer "+expected && r.URL.Query().Get("token") != expected {
			w.WriteHeader(http.StatusUnauthorized)
			return
		}
	}
	var payload map[string]any
	_ = json.NewDecoder(r.Body).Decode(&payload)
	text := ""
	if v, ok := payload["text"].(string); ok {
		text = v
	}
	resp := map[string]any{"type": "message", "text": "Received: " + text}
	w.Header().Set("Content-Type", "application/json")
	_ = json.NewEncoder(w).Encode(resp)
}

var _ = url.Values{}
var _ = context.Background
var _ = store.SlackTeamsConfig{}
