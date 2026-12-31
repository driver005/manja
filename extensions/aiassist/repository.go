package aiassist

import (
	"context"
	"errors"
	"time"

	"github.com/jackc/pgx/v5"

	"github.com/driver005/manja/pkg/extension"
)

const migrationSQL = `
CREATE TABLE aiassist_conversations (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL,
    owner_id uuid,
    title text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE aiassist_messages (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    conversation_id uuid NOT NULL REFERENCES aiassist_conversations(id) ON DELETE CASCADE,
    workspace_id uuid NOT NULL,
    owner_id uuid,
    role text NOT NULL CHECK (role IN ('user','assistant')),
    content text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
`

const migrationReplySQL = `
ALTER TABLE aiassist_messages
    ADD COLUMN IF NOT EXISTS reply_to uuid;

CREATE UNIQUE INDEX IF NOT EXISTS aiassist_messages_workspace_reply_to_idx
    ON aiassist_messages (workspace_id, reply_to)
    WHERE reply_to IS NOT NULL;
`

var (
	// ErrNotFound is returned when a conversation is missing or not visible
	// to the requesting user.
	ErrNotFound = errors.New("aiassist conversation not found")
	// ErrInvalidRole rejects message roles other than user and assistant.
	ErrInvalidRole = errors.New("aiassist message role must be user or assistant")
)

// Conversation is one AI assistant conversation owned by a workspace user.
type Conversation struct {
	ID          string
	WorkspaceID string
	OwnerID     string
	Title       string
	CreatedAt   time.Time
	UpdatedAt   time.Time
}

// Message is one message in a conversation. Role is "user" or "assistant".
// ReplyTo is set on assistant messages generated for a specific user message.
type Message struct {
	ID             string
	ConversationID string
	WorkspaceID    string
	OwnerID        string
	Role           string
	Content        string
	ReplyTo        string
	CreatedAt      time.Time
}

// Repository is the persistence boundary used by the extension. Every method
// is scoped by workspaceID, and conversations are visible to their owner or
// shared (unowned) in the workspace.
type Repository interface {
	ListConversations(ctx context.Context, workspaceID, userID string) ([]Conversation, error)
	GetConversation(ctx context.Context, workspaceID, userID, id string) (Conversation, []Message, error)
	GetConversationByID(ctx context.Context, workspaceID, id string) (Conversation, []Message, error)
	GetRecentMessages(ctx context.Context, workspaceID, conversationID string, limit int) ([]Message, error)
	LoadConversationContext(ctx context.Context, workspaceID, conversationID string, limit int) ([]Message, error)
	CreateConversation(ctx context.Context, workspaceID, userID, title string) (Conversation, error)
	AddMessage(ctx context.Context, workspaceID, userID, conversationID, role, content string) (Message, error)
	ReplyExists(ctx context.Context, workspaceID, userMessageID string) (bool, error)
	AddReplyMessage(ctx context.Context, workspaceID, conversationID, replyTo, content string) (Message, bool, error)
	DeleteConversation(ctx context.Context, workspaceID, userID, id string) (bool, error)
}

// SQLRepository stores conversations and messages in the
// ext_aiassist schema.
type SQLRepository struct {
	storage extension.Storage
}

// NewSQLRepository returns a Repository backed by the extension storage.
func NewSQLRepository(storage extension.Storage) Repository {
	return &SQLRepository{storage: storage}
}

const (
	conversationColumns = `
	id::text, workspace_id::text, COALESCE(owner_id::text, ''), title,
	created_at, updated_at`

	messageColumns = `
	id::text, conversation_id::text, workspace_id::text, COALESCE(owner_id::text, ''), role, content,
	COALESCE(reply_to::text, ''), created_at`
)

const conversationVisibility = "workspace_id = $1::uuid AND (owner_id = $2::uuid OR owner_id IS NULL)"

func scanConversation(row interface{ Scan(dest ...any) error }) (Conversation, error) {
	var conv Conversation
	err := row.Scan(
		&conv.ID, &conv.WorkspaceID, &conv.OwnerID, &conv.Title,
		&conv.CreatedAt, &conv.UpdatedAt,
	)
	return conv, err
}

func scanMessage(row interface{ Scan(dest ...any) error }) (Message, error) {
	var msg Message
	err := row.Scan(
		&msg.ID, &msg.ConversationID, &msg.WorkspaceID, &msg.OwnerID,
		&msg.Role, &msg.Content, &msg.ReplyTo, &msg.CreatedAt,
	)
	return msg, err
}

// ListConversations returns the conversations visible to the user in the
// workspace: their own plus shared (unowned) ones.
func (r *SQLRepository) ListConversations(ctx context.Context, workspaceID, userID string) ([]Conversation, error) {
	rows, err := r.storage.Query(ctx, `
		SELECT `+conversationColumns+`
		FROM ext_aiassist.aiassist_conversations
		WHERE `+conversationVisibility+`
		ORDER BY created_at, id`, workspaceID, userID)
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	conversations := make([]Conversation, 0)
	for rows.Next() {
		conv, err := scanConversation(rows)
		if err != nil {
			return nil, err
		}
		conversations = append(conversations, conv)
	}
	return conversations, rows.Err()
}

// GetConversation returns one conversation with its messages. It returns
// ErrNotFound when the conversation is missing or not visible to the user.
func (r *SQLRepository) GetConversation(ctx context.Context, workspaceID, userID, id string) (Conversation, []Message, error) {
	row := r.storage.QueryRow(ctx, `
		SELECT `+conversationColumns+`
		FROM ext_aiassist.aiassist_conversations
		WHERE workspace_id = $1::uuid AND id::text = $2
		  AND (owner_id = $3::uuid OR owner_id IS NULL)`, workspaceID, id, userID)
	conv, err := scanConversation(row)
	if errors.Is(err, pgx.ErrNoRows) {
		return Conversation{}, nil, ErrNotFound
	}
	if err != nil {
		return Conversation{}, nil, err
	}
	messages, err := r.listMessages(ctx, workspaceID, id)
	if err != nil {
		return Conversation{}, nil, err
	}
	return conv, messages, nil
}

// GetConversationByID loads a conversation and its messages scoped only by
// workspace. It is used by background jobs that have no session user.
func (r *SQLRepository) GetConversationByID(ctx context.Context, workspaceID, id string) (Conversation, []Message, error) {
	row := r.storage.QueryRow(ctx, `
		SELECT `+conversationColumns+`
		FROM ext_aiassist.aiassist_conversations
		WHERE workspace_id = $1::uuid AND id::text = $2`, workspaceID, id)
	conv, err := scanConversation(row)
	if errors.Is(err, pgx.ErrNoRows) {
		return Conversation{}, nil, ErrNotFound
	}
	if err != nil {
		return Conversation{}, nil, err
	}
	messages, err := r.listMessages(ctx, workspaceID, id)
	if err != nil {
		return Conversation{}, nil, err
	}
	return conv, messages, nil
}

// CreateConversation inserts a conversation owned by userID.
func (r *SQLRepository) CreateConversation(ctx context.Context, workspaceID, userID, title string) (Conversation, error) {
	row := r.storage.QueryRow(ctx, `
		INSERT INTO ext_aiassist.aiassist_conversations (workspace_id, owner_id, title)
		VALUES ($1::uuid, $2::uuid, $3)
		RETURNING `+conversationColumns, workspaceID, userID, title)
	conv, err := scanConversation(row)
	if err != nil {
		return Conversation{}, err
	}
	return conv, nil
}

// AddMessage appends a message to a conversation, enforcing visibility.
func (r *SQLRepository) AddMessage(ctx context.Context, workspaceID, userID, conversationID, role, content string) (Message, error) {
	if role != "user" && role != "assistant" {
		return Message{}, ErrInvalidRole
	}
	row := r.storage.QueryRow(ctx, `
		INSERT INTO ext_aiassist.aiassist_messages (conversation_id, workspace_id, owner_id, role, content)
		SELECT $1::uuid, $2::uuid, $3::uuid, $4, $5
		FROM ext_aiassist.aiassist_conversations
		WHERE workspace_id = $2::uuid AND id = $1::uuid
		  AND (owner_id = $3::uuid OR owner_id IS NULL)
		RETURNING `+messageColumns, conversationID, workspaceID, userID, role, content)
	msg, err := scanMessage(row)
	if errors.Is(err, pgx.ErrNoRows) {
		return Message{}, ErrNotFound
	}
	if err != nil {
		return Message{}, err
	}
	return msg, nil
}

// ReplyExists reports whether an assistant reply already targets userMessageID
// in the workspace.
func (r *SQLRepository) ReplyExists(ctx context.Context, workspaceID, userMessageID string) (bool, error) {
	var exists bool
	err := r.storage.QueryRow(ctx, `
		SELECT EXISTS (
			SELECT 1 FROM ext_aiassist.aiassist_messages
			WHERE workspace_id = $1::uuid AND reply_to = $2::uuid
		)`, workspaceID, userMessageID).Scan(&exists)
	if err != nil {
		return false, err
	}
	return exists, nil
}

// AddReplyMessage inserts an assistant reply exactly once for replyTo. The
// partial unique index on (workspace_id, reply_to) makes the insert idempotent.
func (r *SQLRepository) AddReplyMessage(ctx context.Context, workspaceID, conversationID, replyTo, content string) (Message, bool, error) {
	row := r.storage.QueryRow(ctx, `
		INSERT INTO ext_aiassist.aiassist_messages (conversation_id, workspace_id, owner_id, role, content, reply_to)
		SELECT c.id, c.workspace_id, c.owner_id, 'assistant', $3, $4::uuid
		FROM ext_aiassist.aiassist_conversations c
		WHERE c.workspace_id = $1::uuid AND c.id = $2::uuid
		ON CONFLICT DO NOTHING
		RETURNING `+messageColumns, workspaceID, conversationID, content, replyTo)
	msg, err := scanMessage(row)
	if errors.Is(err, pgx.ErrNoRows) {
		return Message{}, false, nil
	}
	if err != nil {
		return Message{}, false, err
	}
	return msg, true, nil
}

// DeleteConversation removes a conversation (and its messages via the
// foreign key cascade) when it is visible to the user.
func (r *SQLRepository) DeleteConversation(ctx context.Context, workspaceID, userID, id string) (bool, error) {
	tag, err := r.storage.Exec(ctx, `
		DELETE FROM ext_aiassist.aiassist_conversations
		WHERE workspace_id = $1::uuid AND id::text = $2
		  AND (owner_id = $3::uuid OR owner_id IS NULL)`, workspaceID, id, userID)
	if err != nil {
		return false, err
	}
	return tag.RowsAffected() > 0, nil
}

// GetRecentMessages returns the last `limit` messages of a conversation.
func (r *SQLRepository) GetRecentMessages(ctx context.Context, workspaceID, conversationID string, limit int) ([]Message, error) {
	msgs, err := r.listMessages(ctx, workspaceID, conversationID)
	if err != nil {
		return nil, err
	}
	if limit > 0 && len(msgs) > limit {
		msgs = msgs[len(msgs)-limit:]
	}
	return msgs, nil
}

// LoadConversationContext is an alias for GetRecentMessages.
func (r *SQLRepository) LoadConversationContext(ctx context.Context, workspaceID, conversationID string, limit int) ([]Message, error) {
	return r.GetRecentMessages(ctx, workspaceID, conversationID, limit)
}

func (r *SQLRepository) listMessages(ctx context.Context, workspaceID, conversationID string) ([]Message, error) {
	rows, err := r.storage.Query(ctx, `
		SELECT `+messageColumns+`
		FROM ext_aiassist.aiassist_messages
		WHERE workspace_id = $1::uuid AND conversation_id = $2::uuid
		ORDER BY created_at, id`, workspaceID, conversationID)
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	messages := make([]Message, 0)
	for rows.Next() {
		msg, err := scanMessage(rows)
		if err != nil {
			return nil, err
		}
		messages = append(messages, msg)
	}
	return messages, rows.Err()
}
