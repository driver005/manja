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
