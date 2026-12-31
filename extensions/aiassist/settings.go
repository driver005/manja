package aiassist

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/url"
	"strings"
	"unicode"
	"unicode/utf8"

	"github.com/driver005/manja/pkg/extension"
)

const (
	extensionID = "aiassist"

	settingProvider     = "provider"
	settingBaseURL      = "base_url"
	settingModel        = "model"
	settingSystemPrompt = "system_prompt"
	secretAPIKey        = "api_key"

	providerDeterministic = "deterministic"
	providerOpenAI        = "openai"

	defaultBaseURL = "https://api.openai.com/v1"
	defaultModel   = "gpt-4o-mini"

	maxBaseURLLength      = 2048
	maxModelLength        = 120
	maxSystemPromptLength = 8000
	maxAPIKeyLength       = 4096

	jobGenerateReply = "generate_reply"
)

// settingsConfig holds the non-secret per-workspace provider configuration.
type settingsConfig struct {
	Provider     string
	BaseURL      string
	Model        string
	SystemPrompt string
}

type settingsForm struct {
	Provider     string
	BaseURL      string
	Model        string
	SystemPrompt string
}

func settingsFormFromConfig(cfg settingsConfig) settingsForm {
	return settingsForm{
		Provider:     cfg.Provider,
		BaseURL:      cfg.BaseURL,
		Model:        cfg.Model,
		SystemPrompt: cfg.SystemPrompt,
	}
}

func defaultSettingsConfig() settingsConfig {
	return settingsConfig{
		Provider: providerDeterministic,
		BaseURL:  defaultBaseURL,
		Model:    defaultModel,
	}
}

func readSetting(ctx context.Context, settings extension.SettingStore, workspaceID, key, fallback string) (string, error) {
	if settings == nil {
		return fallback, nil
	}
	raw, found, err := settings.GetSetting(ctx, workspaceID, extensionID, key)
	if err != nil {
		return "", fmt.Errorf("load %s setting: %w", key, err)
	}
	if !found || len(raw) == 0 {
		return fallback, nil
	}
	var value string
	if err := json.Unmarshal(raw, &value); err != nil {
		return fallback, nil
	}
	return value, nil
}

// loadSettings reads non-secret provider settings and applies defaults for
// missing or unknown values.
func loadSettings(ctx context.Context, settings extension.SettingStore, workspaceID string) (settingsConfig, error) {
	cfg := defaultSettingsConfig()
	provider, err := readSetting(ctx, settings, workspaceID, settingProvider, cfg.Provider)
	if err != nil {
		return settingsConfig{}, err
	}
	baseURL, err := readSetting(ctx, settings, workspaceID, settingBaseURL, cfg.BaseURL)
	if err != nil {
		return settingsConfig{}, err
	}
	model, err := readSetting(ctx, settings, workspaceID, settingModel, cfg.Model)
	if err != nil {
		return settingsConfig{}, err
	}
	systemPrompt, err := readSetting(ctx, settings, workspaceID, settingSystemPrompt, "")
	if err != nil {
		return settingsConfig{}, err
	}

	provider = strings.ToLower(strings.TrimSpace(provider))
	if provider != providerDeterministic && provider != providerOpenAI {
		provider = providerDeterministic
	}
	baseURL = strings.TrimSpace(baseURL)
	if baseURL == "" {
		baseURL = defaultBaseURL
	}
	model = strings.TrimSpace(model)
	if model == "" {
		model = defaultModel
	}
	cfg.Provider = provider
	cfg.BaseURL = baseURL
	cfg.Model = model
	cfg.SystemPrompt = strings.TrimSpace(systemPrompt)
	return cfg, nil
}

func validateBaseURL(raw string) error {
	raw = strings.TrimSpace(raw)
	if raw == "" {
		return errors.New("Base URL is required.")
	}
	if len(raw) > maxBaseURLLength {
		return fmt.Errorf("Base URL must be at most %d characters.", maxBaseURLLength)
	}
	if strings.IndexFunc(raw, func(r rune) bool { return unicode.IsControl(r) || unicode.IsSpace(r) }) >= 0 {
		return errors.New("Base URL must not contain whitespace or control characters.")
	}
	parsed, err := url.Parse(raw)
	if err != nil {
		return errors.New("Base URL is not a valid URL.")
	}
	scheme := strings.ToLower(parsed.Scheme)
	if scheme != "http" && scheme != "https" {
		return errors.New("Base URL must use http or https.")
	}
	if parsed.Host == "" || parsed.Hostname() == "" {
		return errors.New("Base URL must include a host.")
	}
	if parsed.User != nil {
		return errors.New("Base URL must not include user information.")
	}
	if parsed.RawQuery != "" || parsed.Fragment != "" {
		return errors.New("Base URL must not include a query or fragment.")
	}
	return nil
}

func validateSettings(provider, baseURL, model, systemPrompt string) (settingsConfig, error) {
	provider = strings.ToLower(strings.TrimSpace(provider))
	if provider == "" {
		provider = providerDeterministic
	}
	if provider != providerDeterministic && provider != providerOpenAI {
		return settingsConfig{}, errors.New("Provider must be deterministic or openai.")
	}
	baseURL = strings.TrimSpace(baseURL)
	if baseURL == "" {
		baseURL = defaultBaseURL
	}
	if err := validateBaseURL(baseURL); err != nil {
		return settingsConfig{}, err
	}
	model = strings.TrimSpace(model)
	if model == "" {
		return settingsConfig{}, errors.New("Model is required.")
	}
	if utf8.RuneCountInString(model) > maxModelLength {
		return settingsConfig{}, fmt.Errorf("Model must be at most %d characters.", maxModelLength)
	}
	systemPrompt = strings.TrimSpace(systemPrompt)
	if utf8.RuneCountInString(systemPrompt) > maxSystemPromptLength {
		return settingsConfig{}, fmt.Errorf("System prompt must be at most %d characters.", maxSystemPromptLength)
	}
	return settingsConfig{
		Provider:     provider,
		BaseURL:      baseURL,
		Model:        model,
		SystemPrompt: systemPrompt,
	}, nil
}

func writeSettings(ctx context.Context, settings extension.SettingStore, workspaceID string, cfg settingsConfig) error {
	if settings == nil {
		return errors.New("settings storage is unavailable")
	}
	entries := []struct {
		key   string
		value string
	}{
		{settingProvider, cfg.Provider},
		{settingBaseURL, cfg.BaseURL},
		{settingModel, cfg.Model},
		{settingSystemPrompt, cfg.SystemPrompt},
	}
	for _, entry := range entries {
		if err := settings.SetSetting(ctx, workspaceID, extensionID, entry.key, entry.value); err != nil {
			return fmt.Errorf("save %s setting: %w", entry.key, err)
		}
	}
	return nil
}

func (h *handler) secretStatus(ctx context.Context, workspaceID string) (configured bool, available bool) {
	if h.secrets == nil {
		return false, false
	}
	_, found, err := h.secrets.GetSecret(ctx, workspaceID, extensionID, secretAPIKey)
	if err != nil {
		return false, false
	}
	return found, true
}

func (h *handler) apiKey(ctx context.Context, workspaceID string) (string, bool) {
	if h.secrets == nil {
		return "", false
	}
	raw, found, err := h.secrets.GetSecret(ctx, workspaceID, extensionID, secretAPIKey)
	if err != nil || !found {
		return "", false
	}
	key := strings.TrimSpace(string(raw))
	if key == "" {
		return "", false
	}
	return key, true
}
