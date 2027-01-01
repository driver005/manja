package config

import (
	"os"
	"strconv"
	"time"
)

// Config holds runtime configuration supplied through the environment.
type Config struct {
	AppName      string
	Addr         string
	DatabaseURL  string
	CookieSecure bool
	SessionTTL   time.Duration
	SeedDemo     bool
	SecretKey    string

	SMTPHost     string
	SMTPPort     int
	SMTPUsername string
	SMTPPassword string
	SMTPFrom     string
	SMTPUseTLS   bool
	SMTPStartTLS bool
	BaseURL      string

	StripeSecretKey      string
	StripeWebhookSecret  string
	StripeAPIBaseURL     string
	StripeCheckoutSuccessURL string
	StripeCheckoutCancelURL  string
}

// Load reads configuration with safe local-development defaults.
func Load() Config {
	ttlHours := envInt("SESSION_TTL_HOURS", 168)
	return Config{
		AppName:      env("APP_NAME", "Manja CRM"),
		Addr:         env("APP_ADDR", ":8080"),
		DatabaseURL:  env("DATABASE_URL", "postgres://manja:manja@localhost:5432/manja?sslmode=disable"),
		CookieSecure: envBool("COOKIE_SECURE", false),
		SessionTTL:   time.Duration(ttlHours) * time.Hour,
		SeedDemo:     envBool("SEED_DEMO", false),
		SecretKey:    env("MANJA_SECRET_KEY", ""),

		SMTPHost:     env("SMTP_HOST", ""),
		SMTPPort:     envInt("SMTP_PORT", 587),
		SMTPUsername: env("SMTP_USERNAME", ""),
		SMTPPassword: env("SMTP_PASSWORD", ""),
		SMTPFrom:     env("SMTP_FROM", ""),
		SMTPUseTLS:   envBool("SMTP_USE_TLS", false),
		SMTPStartTLS: envBool("SMTP_STARTTLS", true),
		BaseURL:      env("APP_BASE_URL", ""),

		StripeSecretKey:      env("STRIPE_SECRET_KEY", ""),
		StripeWebhookSecret:  env("STRIPE_WEBHOOK_SECRET", ""),
		StripeAPIBaseURL:     env("STRIPE_API_BASE_URL", "https://api.stripe.com"),
		StripeCheckoutSuccessURL: env("STRIPE_CHECKOUT_SUCCESS_URL", ""),
		StripeCheckoutCancelURL:  env("STRIPE_CHECKOUT_CANCEL_URL", ""),
	}
}

func env(key, fallback string) string {
	if value := os.Getenv(key); value != "" {
		return value
	}
	return fallback
}

func envBool(key string, fallback bool) bool {
	value := os.Getenv(key)
	if value == "" {
		return fallback
	}
	parsed, err := strconv.ParseBool(value)
	if err != nil {
		return fallback
	}
	return parsed
}

func envInt(key string, fallback int) int {
	value := os.Getenv(key)
	if value == "" {
		return fallback
	}
	parsed, err := strconv.Atoi(value)
	if err != nil || parsed <= 0 {
		return fallback
	}
	return parsed
}
