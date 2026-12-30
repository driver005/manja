package store

import (
	"context"
	"crypto/rand"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
)

type defaultStage struct {
	Name  string
	Color string
	Won   bool
	Lost  bool
}

var defaultStages = []defaultStage{
	{Name: "New", Color: "slate"},
	{Name: "Qualified", Color: "blue"},
	{Name: "Proposal", Color: "amber"},
	{Name: "Negotiation", Color: "violet"},
	{Name: "Closed Won", Color: "green", Won: true},
	{Name: "Closed Lost", Color: "red", Lost: true},
}

// ValidStageColors is shared by stage creation and tests.
var ValidStageColors = map[string]bool{
	"slate": true, "blue": true, "amber": true, "violet": true,
	"green": true, "red": true, "teal": true, "pink": true,
}

// CreateAccount atomically creates a user, workspace, membership, and pipeline.
func (s *Store) CreateAccount(ctx context.Context, name, email, passwordHash, workspaceName string) (Identity, error) {
	email = strings.ToLower(strings.TrimSpace(email))
	name = strings.TrimSpace(name)
	workspaceName = strings.TrimSpace(workspaceName)

	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return Identity{}, fmt.Errorf("begin signup: %w", err)
	}
	defer func() { _ = tx.Rollback(ctx) }()

	var user User
	err = tx.QueryRow(ctx, `
		INSERT INTO users (name, email, password_hash)
		VALUES ($1, $2, $3)
		RETURNING id::text, email, name, created_at`,
		name, email, passwordHash,
	).Scan(&user.ID, &user.Email, &user.Name, &user.CreatedAt)
	if err != nil {
		if isUniqueViolation(err) {
			return Identity{}, ErrEmailTaken
		}
		return Identity{}, fmt.Errorf("insert user: %w", err)
	}

	suffixBytes := make([]byte, 3)
	if _, err := rand.Read(suffixBytes); err != nil {
		return Identity{}, fmt.Errorf("generate workspace suffix: %w", err)
	}
	slug := slugify(workspaceName)
	if slug == "" {
		slug = "workspace"
	}
	slug = slug + "-" + hex.EncodeToString(suffixBytes)

	var workspace Workspace
	err = tx.QueryRow(ctx, `
		INSERT INTO workspaces (name, slug)
		VALUES ($1, $2)
		RETURNING id::text, name, slug, created_at`,
		workspaceName, slug,
	).Scan(&workspace.ID, &workspace.Name, &workspace.Slug, &workspace.CreatedAt)
	if err != nil {
		return Identity{}, fmt.Errorf("insert workspace: %w", err)
	}

	if _, err := tx.Exec(ctx, `
		INSERT INTO memberships (workspace_id, user_id, role)
		VALUES ($1, $2, 'owner')`, workspace.ID, user.ID); err != nil {
		return Identity{}, fmt.Errorf("insert membership: %w", err)
	}

	for i, stage := range defaultStages {
		if _, err := tx.Exec(ctx, `
			INSERT INTO pipeline_stages (workspace_id, name, position, color, is_won, is_lost)
			VALUES ($1, $2, $3, $4, $5, $6)`,
			workspace.ID, stage.Name, i+1, stage.Color, stage.Won, stage.Lost,
		); err != nil {
			return Identity{}, fmt.Errorf("insert default stage: %w", err)
		}
	}

	if err := tx.Commit(ctx); err != nil {
		return Identity{}, fmt.Errorf("commit signup: %w", err)
	}
	return Identity{User: user, Workspace: workspace, Role: "owner"}, nil
}

// LoginIdentity returns the user's identity and password hash for verification.
// The caller compares the hash with the supplied password before creating a session.
func (s *Store) LoginIdentity(ctx context.Context, email string) (Identity, string, error) {
	email = strings.ToLower(strings.TrimSpace(email))
	var identity Identity
	var storedHash string
	err := s.pool.QueryRow(ctx, `
		SELECT u.id::text, u.email, u.name, u.created_at, u.password_hash,
		       w.id::text, w.name, w.slug, w.created_at, m.role
		FROM users u
		JOIN memberships m ON m.user_id = u.id
		JOIN workspaces w ON w.id = m.workspace_id
		WHERE lower(u.email) = $1
		ORDER BY m.created_at
		LIMIT 1`, email,
	).Scan(
		&identity.User.ID, &identity.User.Email, &identity.User.Name, &identity.User.CreatedAt, &storedHash,
		&identity.Workspace.ID, &identity.Workspace.Name, &identity.Workspace.Slug, &identity.Workspace.CreatedAt, &identity.Role,
	)
	if errors.Is(err, pgx.ErrNoRows) {
		return Identity{}, "", ErrNotFound
	}
	if err != nil {
		return Identity{}, "", fmt.Errorf("load login identity: %w", err)
	}
	return identity, storedHash, nil
}

// UserExists reports whether an account with the email exists. It is used to
// decide whether the demo credentials hint should be shown on the sign-in page.
func (s *Store) UserExists(ctx context.Context, email string) (bool, error) {
	var exists bool
	err := s.pool.QueryRow(ctx,
		`SELECT EXISTS (SELECT 1 FROM users WHERE lower(email) = lower($1))`, strings.TrimSpace(email),
	).Scan(&exists)
	return exists, err
}

func hashToken(token string) string {
	sum := sha256.Sum256([]byte(token))
	return hex.EncodeToString(sum[:])
}

// CreateSession stores only a hash of the session token.
func (s *Store) CreateSession(ctx context.Context, userID, workspaceID string, ttl time.Duration) (string, Session, error) {
	token, err := randomToken(32)
	if err != nil {
		return "", Session{}, err
	}
	csrf, err := randomToken(24)
	if err != nil {
		return "", Session{}, err
	}
	session := Session{
		ID:          hashToken(token),
		UserID:      userID,
		WorkspaceID: workspaceID,
		CSRFToken:   csrf,
		ExpiresAt:   time.Now().Add(ttl),
	}
	if _, err := s.pool.Exec(ctx, `
		INSERT INTO sessions (token_hash, user_id, workspace_id, csrf_token, expires_at)
		VALUES ($1, $2, $3, $4, $5)`,
		session.ID, session.UserID, session.WorkspaceID, session.CSRFToken, session.ExpiresAt,
	); err != nil {
		return "", Session{}, fmt.Errorf("create session: %w", err)
	}
	return token, session, nil
}

func (s *Store) IdentityBySession(ctx context.Context, token string) (Identity, Session, error) {
	var identity Identity
	var session Session
	err := s.pool.QueryRow(ctx, `
		SELECT se.token_hash, se.csrf_token, se.expires_at,
		       u.id::text, u.email, u.name, u.created_at,
		       w.id::text, w.name, w.slug, w.created_at, m.role
		FROM sessions se
		JOIN users u ON u.id = se.user_id
		JOIN workspaces w ON w.id = se.workspace_id
		JOIN memberships m ON m.user_id = se.user_id AND m.workspace_id = se.workspace_id
		WHERE se.token_hash = $1 AND se.expires_at > now()`, hashToken(token),
	).Scan(
		&session.ID, &session.CSRFToken, &session.ExpiresAt,
		&identity.User.ID, &identity.User.Email, &identity.User.Name, &identity.User.CreatedAt,
		&identity.Workspace.ID, &identity.Workspace.Name, &identity.Workspace.Slug, &identity.Workspace.CreatedAt, &identity.Role,
	)
	if errors.Is(err, pgx.ErrNoRows) {
		return Identity{}, Session{}, ErrNotFound
	}
	if err != nil {
		return Identity{}, Session{}, fmt.Errorf("load session: %w", err)
	}
	session.UserID = identity.User.ID
	session.WorkspaceID = identity.Workspace.ID
	return identity, session, nil
}

func (s *Store) DeleteSession(ctx context.Context, token string) error {
	_, err := s.pool.Exec(ctx, `DELETE FROM sessions WHERE token_hash = $1`, hashToken(token))
	return err
}

func (s *Store) DeleteExpiredSessions(ctx context.Context) error {
	_, err := s.pool.Exec(ctx, `DELETE FROM sessions WHERE expires_at <= now()`)
	return err
}

// UpdateAccount updates the signed-in user's name and workspace name.
func (s *Store) UpdateAccount(ctx context.Context, userID, workspaceID, name, workspaceName string) error {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback(ctx) }()
	if _, err := tx.Exec(ctx, `UPDATE users SET name = $1, updated_at = now() WHERE id = $2`, name, userID); err != nil {
		return fmt.Errorf("update user: %w", err)
	}
	if _, err := tx.Exec(ctx, `UPDATE workspaces SET name = $1, updated_at = now() WHERE id = $2`, workspaceName, workspaceID); err != nil {
		return fmt.Errorf("update workspace: %w", err)
	}
	return tx.Commit(ctx)
}

// ListStages returns pipeline stages with active opportunity counts and values.
func (s *Store) ListStages(ctx context.Context, workspaceID string) ([]Stage, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT s.id::text, s.name, s.position, s.color, s.is_won, s.is_lost,
		       COUNT(o.id)::int, COALESCE(SUM(o.amount), 0)::float8
		FROM pipeline_stages s
		LEFT JOIN opportunities o ON o.stage_id = s.id AND o.archived_at IS NULL
		WHERE s.workspace_id = $1
		GROUP BY s.id
		ORDER BY s.position, s.created_at`, workspaceID)
	if err != nil {
		return nil, fmt.Errorf("list stages: %w", err)
	}
	defer rows.Close()

	stages := make([]Stage, 0)
	for rows.Next() {
		var stage Stage
		if err := rows.Scan(&stage.ID, &stage.Name, &stage.Position, &stage.Color, &stage.IsWon, &stage.IsLost, &stage.OpportunityCount, &stage.TotalValue); err != nil {
			return nil, err
		}
		stages = append(stages, stage)
	}
	return stages, rows.Err()
}

func (s *Store) CreateStage(ctx context.Context, workspaceID, name, color string) (string, error) {
	if !ValidStageColors[color] {
		color = "slate"
	}
	var id string
	err := s.pool.QueryRow(ctx, `
		INSERT INTO pipeline_stages (workspace_id, name, position, color)
		VALUES ($1, $2, COALESCE((SELECT MAX(position) FROM pipeline_stages WHERE workspace_id = $1), 0) + 1, $3)
		RETURNING id::text`, workspaceID, name, color).Scan(&id)
	if err != nil {
		if isUniqueViolation(err) {
			return "", fmt.Errorf("a stage with that name already exists")
		}
		return "", fmt.Errorf("create stage: %w", err)
	}
	return id, nil
}
