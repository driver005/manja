package workflows

import (
	"bytes"
	"context"
	"crypto/hmac"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/url"
	"strings"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

func urlParse(raw string) (*url.URL, error) { return url.Parse(strings.TrimSpace(raw)) }
func parseIP(host string) net.IP              { return net.ParseIP(host) }

var allowPrivateWebhookHosts = false


type webhookResult struct {
	StatusCode int            `json:"status_code"`
	Headers    map[string]any `json:"headers,omitempty"`
	Body       string         `json:"body,omitempty"`
}

func runWebhookAction(ctx context.Context, client *http.Client, rule Rule, event extension.Event) (map[string]any, error) {
	if client == nil {
		client = &http.Client{Timeout: 10 * time.Second}
	}
	cfg := rule.ActionConfig
	endpoint := strings.TrimSpace(cfg.URL)
	if err := validateWebhookURL(endpoint); err != nil {
		return nil, err
	}
	method := strings.ToUpper(strings.TrimSpace(cfg.Method))
	if method == "" {
		method = http.MethodPost
	}
	payload := map[string]any{
		"workspace_id": event.WorkspaceID,
		"rule_id":      rule.ID,
		"event_id":     event.ID,
		"event_name":   event.Name,
		"actor_id":     event.ActorID,
		"occurred_at":  event.OccurredAt.UTC().Format(time.RFC3339),
		"payload":      event.Payload,
	}
	body, err := json.Marshal(payload)
	if err != nil {
		return nil, fmt.Errorf("marshal webhook payload: %w", err)
	}
	req, err := http.NewRequestWithContext(ctx, method, endpoint, bytes.NewReader(body))
	if err != nil {
		return nil, fmt.Errorf("build webhook request: %w", err)
	}
	req.Header.Set("Content-Type", "application/json")
	req.Header.Set("User-Agent", "manja-workflows/1.0")
	req.Header.Set("X-Manja-Event", event.Name)
	req.Header.Set("X-Manja-Rule-ID", rule.ID)
	req.Header.Set("X-Manja-Event-ID", fmt.Sprintf("%d", event.ID))
	if secret := strings.TrimSpace(cfg.Secret); secret != "" {
		mac := hmac.New(sha256.New, []byte(secret))
		_, _ = mac.Write(body)
		req.Header.Set("X-Manja-Signature", "sha256="+hex.EncodeToString(mac.Sum(nil)))
	}
	for k, v := range cfg.Headers {
		name := strings.TrimSpace(k)
		if name == "" {
			continue
		}
		req.Header.Set(name, v)
	}
	resp, err := client.Do(req)
	if err != nil {
		return nil, fmt.Errorf("webhook request: %w", err)
	}
	defer resp.Body.Close()
	limited, _ := io.ReadAll(io.LimitReader(resp.Body, 64*1024))
	result := webhookResult{StatusCode: resp.StatusCode, Body: string(limited)}
	out := map[string]any{"status_code": resp.StatusCode, "body": result.Body}
	if resp.StatusCode < 200 || resp.StatusCode >= 300 {
		return out, fmt.Errorf("webhook returned status %d", resp.StatusCode)
	}
	return out, nil
}

func renderTransformTemplate(template string, event extension.Event) (map[string]any, error) {
	raw := strings.TrimSpace(template)
	if raw == "" {
		return nil, errors.New("transform body is required")
	}
	// Replace {{payload.key}} placeholders with JSON-escaped string values.
	repl := func(key string) (string, bool) {
		switch key {
		case "event.name":
			return event.Name, true
		case "event.workspace_id":
			return event.WorkspaceID, true
		case "event.actor_id":
			return event.ActorID, true
		case "event.id":
			return fmt.Sprintf("%d", event.ID), true
		}
		if strings.HasPrefix(key, "payload.") {
			k := strings.TrimPrefix(key, "payload.")
			v, ok := event.Payload[k]
			if !ok {
				return "", true
			}
			return fmt.Sprint(v), true
		}
		return "", false
	}
	// simple placeholder replacement
	var b strings.Builder
	for i := 0; i < len(raw); {
		start := strings.Index(raw[i:], "{{")
		if start < 0 {
			b.WriteString(raw[i:])
			break
		}
		start += i
		b.WriteString(raw[i:start])
		end := strings.Index(raw[start+2:], "}}")
		if end < 0 {
			b.WriteString(raw[start:])
			break
		}
		end = start + 2 + end
		key := strings.TrimSpace(raw[start+2 : end])
		val, ok := repl(key)
		if !ok {
			// leave unknown placeholder untouched
			b.WriteString(raw[start : end+2])
			i = end + 2
			continue
		}
		// JSON-escape the value
		enc, _ := json.Marshal(val)
		// enc includes quotes; strip them when inserted into JSON string contexts by writing raw escaped content
		if len(enc) >= 2 {
			b.Write(enc[1 : len(enc)-1])
		} else {
			b.WriteString(val)
		}
		i = end + 2
	}
	var out map[string]any
	if err := json.Unmarshal([]byte(b.String()), &out); err != nil {
		return nil, fmt.Errorf("transform output is not valid JSON object: %w", err)
	}
	return out, nil
}
