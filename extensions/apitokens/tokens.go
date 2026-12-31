package apitokens

import (
	"context"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"errors"
	"fmt"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"

	"github.com/driver005/manja/pkg/extension"
)

const (
	extensionID   = "api"
	tokenPrefix   = "manja_pat_"
	tokenRandSize = 32
	prefixLength  = 16
)

var (
	// ErrTokenNotFound is returned when no active token matches a hash.
	ErrTokenNotFound = errors.New("api token not found")

	allowedScopes = map[string]bool{"read": true, "write": true}
)

// Token is a workspace-scoped personal access token. Only TokenHash is stored;
// the raw token is shown once at creation time.
type Token struct {
	ID          string
	WorkspaceID string
	UserID      string
	Name        string
	Prefix      string
	TokenHash   string
	Scopes      []string
	CreatedAt   time.Time
	LastUsedAt  *time.Time
	RevokedAt   *time.Time
}

// TokenStore persists tokens in the extension's isolated schema.
type TokenStore interface {
	ListTokens(ctx context.Context, workspaceID string) ([]Token, error)
	CreateToken(ctx context.Context, token Token) (Token, error)
	LookupActiveToken(ctx context.Context, tokenHash string) (Token, error)
	TouchToken(ctx context.Context, id string, at time.Time) error
	RevokeToken(ctx context.Context, workspaceID, id string, at time.Time) (bool, error)
}

// GenerateToken creates a raw personal access token plus its stored hash and
// display prefix. The raw token is never persisted.
func GenerateToken() (raw, hash, prefix string, err error) {
	buf := make([]byte, tokenRandSize)
	if _, err := rand.Read(buf); err != nil {
		return "", "", "", fmt.Errorf("generate token: %w", err)
	}
	raw = tokenPrefix + base64.RawURLEncoding.EncodeToString(buf)
	return raw, HashToken(raw), TokenPrefixOf(raw), nil
}

// HashToken returns the lowercase SHA-256 hex digest of a raw token.
func HashToken(raw string) string {
	sum := sha256.Sum256([]byte(raw))
	return hex.EncodeToString(sum[:])
}

// TokenPrefixOf returns the leading portion of a raw token used for display.
func TokenPrefixOf(raw string) string {
	if len(raw) <= prefixLength {
		return raw
	}
	return raw[:prefixLength]
}

// NormalizeScopes validates, deduplicates, and canonically orders scopes.
func NormalizeScopes(values []string) ([]string, error) {
	seen := map[string]bool{}
	for _, value := range values {
		scope := strings.ToLower(strings.TrimSpace(value))
		if scope == "" {
			continue
		}
		if !allowedScopes[scope] {
			return nil, fmt.Errorf("unsupported scope %q", value)
		}
		seen[scope] = true
	}
	ordered := make([]string, 0, len(seen))
	for _, scope := range []string{"read", "write"} {
		if seen[scope] {
			ordered = append(ordered, scope)
		}
	}
	if len(ordered) == 0 {
		return nil, errors.New("choose at least one scope")
	}
	return ordered, nil
}

// HasScope reports whether scopes contains the required scope.
func HasScope(scopes []string, required string) bool {
	for _, scope := range scopes {
		if scope == required {
			return true
		}
	}
	return false
}

type sqlTokenStore struct {
	storage extension.Storage
}

func newSQLTokenStore(storage extension.Storage) TokenStore {
	return &sqlTokenStore{storage: storage}
}

const tokenColumns = `id::text, workspace_id::text, user_id::text, name, prefix, token_hash, scopes, created_at, last_used_at, revoked_at`

type rowScanner interface {
	Scan(dest ...any) error
}

func scanToken(row rowScanner) (Token, error) {
	var token Token
	var lastUsed, revoked *time.Time
	if err := row.Scan(
		&token.ID, &token.WorkspaceID, &token.UserID, &token.Name, &token.Prefix,
		&token.TokenHash, &token.Scopes, &token.CreatedAt, &lastUsed, &revoked,
	); err != nil {
		return Token{}, err
	}
	token.LastUsedAt = lastUsed
	token.RevokedAt = revoked
	return token, nil
}

func (s *sqlTokenStore) ListTokens(ctx context.Context, workspaceID string) ([]Token, error) {
	rows, err := s.storage.Query(ctx, `
		SELECT `+tokenColumns+`
		FROM ext_api.api_tokens
		WHERE workspace_id = $1
		ORDER BY (revoked_at IS NULL) DESC, created_at DESC, id DESC`, workspaceID)
	if err != nil {
		return nil, fmt.Errorf("list api tokens: %w", err)
	}
	defer rows.Close()

	tokens := make([]Token, 0)
	for rows.Next() {
		token, err := scanToken(rows)
		if err != nil {
			return nil, fmt.Errorf("scan api token: %w", err)
		}
		tokens = append(tokens, token)
	}
	if err := rows.Err(); err != nil {
		return nil, fmt.Errorf("list api tokens: %w", err)
	}
	return tokens, nil
}

func (s *sqlTokenStore) CreateToken(ctx context.Context, token Token) (Token, error) {
	row := s.storage.QueryRow(ctx, `
		INSERT INTO ext_api.api_tokens
			(workspace_id, user_id, name, prefix, token_hash, scopes, created_at)
		VALUES ($1, $2, $3, $4, $5, $6, $7)
		RETURNING `+tokenColumns,
		token.WorkspaceID, token.UserID, token.Name, token.Prefix, token.TokenHash,
		token.Scopes, token.CreatedAt)
	created, err := scanToken(row)
	if err != nil {
		return Token{}, fmt.Errorf("create api token: %w", err)
	}
	return created, nil
}

func (s *sqlTokenStore) LookupActiveToken(ctx context.Context, tokenHash string) (Token, error) {
	row := s.storage.QueryRow(ctx, `
		SELECT `+tokenColumns+`
		FROM ext_api.api_tokens
		WHERE token_hash = $1 AND revoked_at IS NULL`, tokenHash)
	token, err := scanToken(row)
	if errors.Is(err, pgx.ErrNoRows) {
		return Token{}, ErrTokenNotFound
	}
	if err != nil {
		return Token{}, fmt.Errorf("lookup api token: %w", err)
	}
	return token, nil
}

func (s *sqlTokenStore) TouchToken(ctx context.Context, id string, at time.Time) error {
	_, err := s.storage.Exec(ctx, `
		UPDATE ext_api.api_tokens
		SET last_used_at = $2
		WHERE id = $1 AND revoked_at IS NULL`, id, at)
	if err != nil {
		return fmt.Errorf("update api token last used: %w", err)
	}
	return nil
}

func (s *sqlTokenStore) RevokeToken(ctx context.Context, workspaceID, id string, at time.Time) (bool, error) {
	tag, err := s.storage.Exec(ctx, `
		UPDATE ext_api.api_tokens
		SET revoked_at = $3
		WHERE id = $1 AND workspace_id = $2 AND revoked_at IS NULL`, id, workspaceID, at)
	if err != nil {
		return false, fmt.Errorf("revoke api token: %w", err)
	}
	return tag.RowsAffected() > 0, nil
}
