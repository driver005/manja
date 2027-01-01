package store

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
)

// InvitationTTL is how long a workspace invitation link remains valid.
const InvitationTTL = 7 * 24 * time.Hour

var (
	ErrForbidden                 = errors.New("forbidden")
	ErrInvalidRole               = errors.New("invalid role")
	ErrInvitationExists          = errors.New("invitation already pending")
	ErrAlreadyMember             = errors.New("already a workspace member")
	ErrInvitationNotFound        = errors.New("invitation not found")
	ErrInvitationExpired         = errors.New("invitation expired")
	ErrInvitationAlreadyAccepted = errors.New("invitation already accepted")
	ErrInvitationEmailMismatch   = errors.New("invitation email does not match")
	ErrLastOwner                 = errors.New("workspace must keep at least one owner")
	ErrCannotRemoveSelf          = errors.New("cannot remove yourself")
)

type TeamMember struct {
	UserID   string
	Name     string
	Email    string
	Role     string
	JoinedAt time.Time
}

type TeamInvitation struct {
	ID            string
	WorkspaceID   string
	Email         string
	Role          string
	InvitedByName string
	ExpiresAt     time.Time
	CreatedAt     time.Time
}

type InvitationDetails struct {
	ID            string
	WorkspaceID   string
	WorkspaceName string
	Email         string
	Role          string
	ExpiresAt     time.Time
	CreatedAt     time.Time
}

type CreatedInvitation struct {
	ID          string
	Email       string
	Role        string
	Token       string
	ExpiresAt   time.Time
	CreatedAt   time.Time
	WorkspaceID string
}

type WorkspaceMembership struct {
	Workspace Workspace
	Role      string
}

// UserCanManageTeam reports whether the workspace role may manage team access
// (invite, revoke, remove members, and change workspace settings).
func UserCanManageTeam(role string) bool {
	return role == "owner" || role == "admin"
}

// UserCanManageRoles reports whether the role may change member roles.
func UserCanManageRoles(role string) bool {
	return role == "owner"
}

// UserCanInviteRole reports whether an actor role may invite someone with the
// requested role. Admins may only invite members; owners may invite admins or members.
func UserCanInviteRole(actorRole, inviteRole string) bool {
	if inviteRole != "admin" && inviteRole != "member" {
		return false
	}
	switch actorRole {
	case "owner":
		return true
	case "admin":
		return inviteRole == "member"
	default:
		return false
	}
}

// UserCanRemoveMember reports whether actorRole may remove a member with targetRole.
// Last-owner protection is enforced by RemoveMember.
func UserCanRemoveMember(actorRole, targetRole string) bool {
	switch actorRole {
	case "owner":
		return targetRole == "owner" || targetRole == "admin" || targetRole == "member"
	case "admin":
		return targetRole == "member"
	default:
		return false
	}
}

func normalizeInviteEmail(email string) string {
	return strings.ToLower(strings.TrimSpace(email))
}

func normalizeInviteRole(role string) string {
	return strings.ToLower(strings.TrimSpace(role))
}

// MemberRole returns the membership role for userID in workspaceID, or ""
// when the user is not a member of the workspace.
func (s *Store) MemberRole(ctx context.Context, workspaceID, userID string) (string, error) {
	var role string
	err := s.pool.QueryRow(ctx, `
		SELECT role FROM memberships WHERE workspace_id = $1 AND user_id = $2`,
		workspaceID, userID).Scan(&role)
	if errors.Is(err, pgx.ErrNoRows) {
		return "", nil
	}
	if err != nil {
		return "", fmt.Errorf("member role: %w", err)
	}
	return role, nil
}

func (s *Store) ListTeamMembers(ctx context.Context, workspaceID string) ([]TeamMember, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT u.id::text, u.name, u.email, m.role, m.created_at
		FROM memberships m
		JOIN users u ON u.id = m.user_id
		WHERE m.workspace_id = $1
		ORDER BY CASE m.role WHEN 'owner' THEN 0 WHEN 'admin' THEN 1 ELSE 2 END, m.created_at, u.name`, workspaceID)
	if err != nil {
		return nil, fmt.Errorf("list team members: %w", err)
	}
	defer rows.Close()

	members := make([]TeamMember, 0)
	for rows.Next() {
		var member TeamMember
		if err := rows.Scan(&member.UserID, &member.Name, &member.Email, &member.Role, &member.JoinedAt); err != nil {
			return nil, err
		}
		members = append(members, member)
	}
	return members, rows.Err()
}

func (s *Store) ListTeamInvitations(ctx context.Context, workspaceID string) ([]TeamInvitation, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT i.id::text, i.workspace_id::text, i.email, i.role,
		       COALESCE(u.name, ''), i.expires_at, i.created_at
		FROM workspace_invitations i
		LEFT JOIN users u ON u.id = i.invited_by
		WHERE i.workspace_id = $1 AND i.accepted_at IS NULL AND i.expires_at > now()
		ORDER BY i.created_at DESC`, workspaceID)
	if err != nil {
		return nil, fmt.Errorf("list team invitations: %w", err)
	}
	defer rows.Close()

	invitations := make([]TeamInvitation, 0)
	for rows.Next() {
		var invitation TeamInvitation
		if err := rows.Scan(
			&invitation.ID, &invitation.WorkspaceID, &invitation.Email, &invitation.Role,
			&invitation.InvitedByName, &invitation.ExpiresAt, &invitation.CreatedAt,
		); err != nil {
			return nil, err
		}
		invitations = append(invitations, invitation)
	}
	return invitations, rows.Err()
}

func (s *Store) CreateInvitation(ctx context.Context, workspaceID, actorUserID, email, role string) (CreatedInvitation, error) {
	email = normalizeInviteEmail(email)
	role = normalizeInviteRole(role)
	if !ValidInviteRole(role) {
		return CreatedInvitation{}, ErrInvalidRole
	}
	if email == "" {
		return CreatedInvitation{}, fmt.Errorf("invitation email is required")
	}

	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return CreatedInvitation{}, fmt.Errorf("begin invitation: %w", err)
	}
	defer func() { _ = tx.Rollback(ctx) }()

	var actorRole string
	err = tx.QueryRow(ctx, `
		SELECT role FROM memberships
		WHERE workspace_id = $1 AND user_id = $2`, workspaceID, actorUserID,
	).Scan(&actorRole)
	if errors.Is(err, pgx.ErrNoRows) {
		return CreatedInvitation{}, ErrForbidden
	}
	if err != nil {
		return CreatedInvitation{}, fmt.Errorf("load actor membership: %w", err)
	}
	if !UserCanInviteRole(actorRole, role) {
		return CreatedInvitation{}, ErrForbidden
	}

	var existingMember bool
	if err := tx.QueryRow(ctx, `
		SELECT EXISTS (
			SELECT 1 FROM memberships m
			JOIN users u ON u.id = m.user_id
			WHERE m.workspace_id = $1 AND lower(u.email) = $2
		)`, workspaceID, email,
	).Scan(&existingMember); err != nil {
		return CreatedInvitation{}, fmt.Errorf("check existing member: %w", err)
	}
	if existingMember {
		return CreatedInvitation{}, ErrAlreadyMember
	}

	// Remove expired pending invitations for the same workspace/email so a fresh
	// invite can replace them without breaking the unique pending index.
	if _, err := tx.Exec(ctx, `
		DELETE FROM workspace_invitations
		WHERE workspace_id = $1 AND lower(email) = $2
		  AND accepted_at IS NULL AND expires_at <= now()`, workspaceID, email,
	); err != nil {
		return CreatedInvitation{}, fmt.Errorf("cleanup expired invitations: %w", err)
	}

	var pending bool
	if err := tx.QueryRow(ctx, `
		SELECT EXISTS (
			SELECT 1 FROM workspace_invitations
			WHERE workspace_id = $1 AND lower(email) = $2
			  AND accepted_at IS NULL AND expires_at > now()
		)`, workspaceID, email,
	).Scan(&pending); err != nil {
		return CreatedInvitation{}, fmt.Errorf("check pending invitation: %w", err)
	}
	if pending {
		return CreatedInvitation{}, ErrInvitationExists
	}

	token, err := randomToken(32)
	if err != nil {
		return CreatedInvitation{}, err
	}
	expiresAt := time.Now().Add(InvitationTTL)

	created := CreatedInvitation{
		Email:       email,
		Role:        role,
		Token:       token,
		ExpiresAt:   expiresAt,
		WorkspaceID: workspaceID,
	}
	err = tx.QueryRow(ctx, `
		INSERT INTO workspace_invitations (workspace_id, email, role, token_hash, invited_by, expires_at)
		VALUES ($1, $2, $3, $4, $5, $6)
		RETURNING id::text, created_at`,
		workspaceID, email, role, hashToken(token), actorUserID, expiresAt,
	).Scan(&created.ID, &created.CreatedAt)
	if err != nil {
		if isUniqueViolation(err) {
			return CreatedInvitation{}, ErrInvitationExists
		}
		return CreatedInvitation{}, fmt.Errorf("create invitation: %w", err)
	}
	if err := tx.Commit(ctx); err != nil {
		return CreatedInvitation{}, fmt.Errorf("commit invitation: %w", err)
	}
	return created, nil
}

// ValidInviteRole reports whether a role can be assigned through an invitation
// or a role change. Ownership is only granted at workspace creation.
func ValidInviteRole(role string) bool {
	return role == "admin" || role == "member"
}

func (s *Store) RevokeInvitation(ctx context.Context, workspaceID, actorUserID, invitationID string) error {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return fmt.Errorf("begin revoke invitation: %w", err)
	}
	defer func() { _ = tx.Rollback(ctx) }()

	var actorRole string
	err = tx.QueryRow(ctx, `
		SELECT role FROM memberships
		WHERE workspace_id = $1 AND user_id = $2`, workspaceID, actorUserID,
	).Scan(&actorRole)
	if errors.Is(err, pgx.ErrNoRows) {
		return ErrForbidden
	}
	if err != nil {
		return fmt.Errorf("load actor membership: %w", err)
	}
	if !UserCanManageTeam(actorRole) {
		return ErrForbidden
	}

	var inviteRole string
	err = tx.QueryRow(ctx, `
		SELECT role FROM workspace_invitations
		WHERE workspace_id = $1 AND id = $2 AND accepted_at IS NULL
		FOR UPDATE`, workspaceID, invitationID,
	).Scan(&inviteRole)
	if errors.Is(err, pgx.ErrNoRows) {
		return ErrInvitationNotFound
	}
	if err != nil {
		return fmt.Errorf("load invitation: %w", err)
	}
	if actorRole != "owner" && inviteRole != "member" {
		return ErrForbidden
	}

	if _, err := tx.Exec(ctx, `
		DELETE FROM workspace_invitations
		WHERE workspace_id = $1 AND id = $2`, workspaceID, invitationID,
	); err != nil {
		return fmt.Errorf("revoke invitation: %w", err)
	}
	return tx.Commit(ctx)
}

func (s *Store) InvitationByToken(ctx context.Context, token string) (InvitationDetails, error) {
	token = strings.TrimSpace(token)
	if token == "" {
		return InvitationDetails{}, ErrInvitationNotFound
	}
	var details InvitationDetails
	var acceptedAt *time.Time
	err := s.pool.QueryRow(ctx, `
		SELECT i.id::text, i.workspace_id::text, w.name, i.email, i.role,
		       i.expires_at, i.created_at, i.accepted_at
		FROM workspace_invitations i
		JOIN workspaces w ON w.id = i.workspace_id
		WHERE i.token_hash = $1`, hashToken(token),
	).Scan(
		&details.ID, &details.WorkspaceID, &details.WorkspaceName, &details.Email, &details.Role,
		&details.ExpiresAt, &details.CreatedAt, &acceptedAt,
	)
	if errors.Is(err, pgx.ErrNoRows) {
		return InvitationDetails{}, ErrInvitationNotFound
	}
	if err != nil {
		return InvitationDetails{}, fmt.Errorf("load invitation: %w", err)
	}
	if acceptedAt != nil {
		return InvitationDetails{}, ErrInvitationAlreadyAccepted
	}
	if !details.ExpiresAt.After(time.Now()) {
		return InvitationDetails{}, ErrInvitationExpired
	}
	return details, nil
}

// AcceptInvitation redeems a token for the signed-in user. It verifies the
// invitation is pending, unexpired, and addressed to the user's email before
// creating the membership and marking the invitation accepted atomically.
func (s *Store) AcceptInvitation(ctx context.Context, token, userID, userEmail string) (InvitationDetails, error) {
	token = strings.TrimSpace(token)
	if token == "" {
		return InvitationDetails{}, ErrInvitationNotFound
	}
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return InvitationDetails{}, fmt.Errorf("begin accept invitation: %w", err)
	}
	defer func() { _ = tx.Rollback(ctx) }()

	var details InvitationDetails
	var acceptedAt *time.Time
	err = tx.QueryRow(ctx, `
		SELECT i.id::text, i.workspace_id::text, w.name, i.email, i.role,
		       i.expires_at, i.created_at, i.accepted_at
		FROM workspace_invitations i
		JOIN workspaces w ON w.id = i.workspace_id
		WHERE i.token_hash = $1
		FOR UPDATE OF i`, hashToken(token),
	).Scan(
		&details.ID, &details.WorkspaceID, &details.WorkspaceName, &details.Email, &details.Role,
		&details.ExpiresAt, &details.CreatedAt, &acceptedAt,
	)
	if errors.Is(err, pgx.ErrNoRows) {
		return InvitationDetails{}, ErrInvitationNotFound
	}
	if err != nil {
		return InvitationDetails{}, fmt.Errorf("load invitation for accept: %w", err)
	}
	if acceptedAt != nil {
		return InvitationDetails{}, ErrInvitationAlreadyAccepted
	}
	if !details.ExpiresAt.After(time.Now()) {
		return InvitationDetails{}, ErrInvitationExpired
	}
	if !strings.EqualFold(strings.TrimSpace(details.Email), strings.TrimSpace(userEmail)) {
		return InvitationDetails{}, ErrInvitationEmailMismatch
	}

	tag, err := tx.Exec(ctx, `
		INSERT INTO memberships (workspace_id, user_id, role)
		VALUES ($1, $2, $3)
		ON CONFLICT (workspace_id, user_id) DO NOTHING`,
		details.WorkspaceID, userID, details.Role,
	)
	if err != nil {
		return InvitationDetails{}, fmt.Errorf("insert membership: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return InvitationDetails{}, ErrAlreadyMember
	}

	if _, err := tx.Exec(ctx, `
		UPDATE workspace_invitations
		SET accepted_at = now()
		WHERE id = $1 AND accepted_at IS NULL`, details.ID,
	); err != nil {
		return InvitationDetails{}, fmt.Errorf("mark invitation accepted: %w", err)
	}
	if err := tx.Commit(ctx); err != nil {
		return InvitationDetails{}, fmt.Errorf("commit accept invitation: %w", err)
	}
	return details, nil
}

func (s *Store) UpdateMemberRole(ctx context.Context, workspaceID, actorUserID, targetUserID, newRole string) error {
	newRole = normalizeInviteRole(newRole)
	if !ValidInviteRole(newRole) {
		return ErrInvalidRole
	}
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return fmt.Errorf("begin role update: %w", err)
	}
	defer func() { _ = tx.Rollback(ctx) }()

	var actorRole string
	err = tx.QueryRow(ctx, `
		SELECT role FROM memberships
		WHERE workspace_id = $1 AND user_id = $2`, workspaceID, actorUserID,
	).Scan(&actorRole)
	if errors.Is(err, pgx.ErrNoRows) {
		return ErrForbidden
	}
	if err != nil {
		return fmt.Errorf("load actor membership: %w", err)
	}
	if !UserCanManageRoles(actorRole) {
		return ErrForbidden
	}

	var targetRole string
	err = tx.QueryRow(ctx, `
		SELECT role FROM memberships
		WHERE workspace_id = $1 AND user_id = $2
		FOR UPDATE`, workspaceID, targetUserID,
	).Scan(&targetRole)
	if errors.Is(err, pgx.ErrNoRows) {
		return ErrNotFound
	}
	if err != nil {
		return fmt.Errorf("load target membership: %w", err)
	}
	if targetRole == newRole {
		return tx.Commit(ctx)
	}
	if targetRole == "owner" {
		var owners int
		if err := tx.QueryRow(ctx, `
			SELECT COUNT(*) FROM memberships
			WHERE workspace_id = $1 AND role = 'owner'`, workspaceID,
		).Scan(&owners); err != nil {
			return fmt.Errorf("count owners: %w", err)
		}
		if owners <= 1 {
			return ErrLastOwner
		}
	}

	if _, err := tx.Exec(ctx, `
		UPDATE memberships SET role = $3, updated_at = now()
		WHERE workspace_id = $1 AND user_id = $2`,
		workspaceID, targetUserID, newRole,
	); err != nil {
		return fmt.Errorf("update member role: %w", err)
	}
	return tx.Commit(ctx)
}

func (s *Store) RemoveMember(ctx context.Context, workspaceID, actorUserID, targetUserID string) error {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return fmt.Errorf("begin remove member: %w", err)
	}
	defer func() { _ = tx.Rollback(ctx) }()

	var actorRole string
	err = tx.QueryRow(ctx, `
		SELECT role FROM memberships
		WHERE workspace_id = $1 AND user_id = $2`, workspaceID, actorUserID,
	).Scan(&actorRole)
	if errors.Is(err, pgx.ErrNoRows) {
		return ErrForbidden
	}
	if err != nil {
		return fmt.Errorf("load actor membership: %w", err)
	}
	if !UserCanManageTeam(actorRole) {
		return ErrForbidden
	}
	if actorUserID == targetUserID {
		return ErrCannotRemoveSelf
	}

	var targetRole string
	err = tx.QueryRow(ctx, `
		SELECT role FROM memberships
		WHERE workspace_id = $1 AND user_id = $2
		FOR UPDATE`, workspaceID, targetUserID,
	).Scan(&targetRole)
	if errors.Is(err, pgx.ErrNoRows) {
		return ErrNotFound
	}
	if err != nil {
		return fmt.Errorf("load target membership: %w", err)
	}
	if !UserCanRemoveMember(actorRole, targetRole) {
		return ErrForbidden
	}
	if targetRole == "owner" {
		var owners int
		if err := tx.QueryRow(ctx, `
			SELECT COUNT(*) FROM memberships
			WHERE workspace_id = $1 AND role = 'owner'`, workspaceID,
		).Scan(&owners); err != nil {
			return fmt.Errorf("count owners: %w", err)
		}
		if owners <= 1 {
			return ErrLastOwner
		}
	}

	if _, err := tx.Exec(ctx, `
		DELETE FROM memberships
		WHERE workspace_id = $1 AND user_id = $2`, workspaceID, targetUserID,
	); err != nil {
		return fmt.Errorf("remove member: %w", err)
	}
	if _, err := tx.Exec(ctx, `
		DELETE FROM sessions
		WHERE user_id = $1 AND workspace_id = $2`, targetUserID, workspaceID,
	); err != nil {
		return fmt.Errorf("clear removed member sessions: %w", err)
	}
	return tx.Commit(ctx)
}

func (s *Store) ListWorkspaceIDs(ctx context.Context) ([]string, error) {
	rows, err := s.pool.Query(ctx, `SELECT id::text FROM workspaces ORDER BY created_at ASC`)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	var out []string
	for rows.Next() {
		var id string
		if err := rows.Scan(&id); err != nil {
			return nil, err
		}
		out = append(out, id)
	}
	return out, rows.Err()
}

func (s *Store) ListWorkspacesForUser(ctx context.Context, userID string) ([]WorkspaceMembership, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT w.id::text, w.name, w.slug, w.created_at, m.role
		FROM memberships m
		JOIN workspaces w ON w.id = m.workspace_id
		WHERE m.user_id = $1
		ORDER BY m.created_at, w.name`, userID)
	if err != nil {
		return nil, fmt.Errorf("list workspaces for user: %w", err)
	}
	defer rows.Close()

	workspaces := make([]WorkspaceMembership, 0)
	for rows.Next() {
		var item WorkspaceMembership
		if err := rows.Scan(
			&item.Workspace.ID, &item.Workspace.Name, &item.Workspace.Slug, &item.Workspace.CreatedAt, &item.Role,
		); err != nil {
			return nil, err
		}
		workspaces = append(workspaces, item)
	}
	return workspaces, rows.Err()
}

// SetSessionWorkspace switches a session to another workspace only when the
// session belongs to the user and the user is a member of the target workspace.
func (s *Store) SetSessionWorkspace(ctx context.Context, sessionID, userID, workspaceID string) error {
	tag, err := s.pool.Exec(ctx, `
		UPDATE sessions se
		SET workspace_id = $3
		WHERE se.token_hash = $1 AND se.user_id = $2
		  AND EXISTS (
			SELECT 1 FROM memberships m
			WHERE m.workspace_id = $3 AND m.user_id = $2
		  )`, sessionID, userID, workspaceID)
	if err != nil {
		return fmt.Errorf("switch session workspace: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}
