package websocket

import (
	"encoding/json"
	"log/slog"
	"sync"
	"time"

	gw "github.com/gorilla/websocket"
)

const (
	writeWait  = 10 * time.Second
	pongWait   = 60 * time.Second
	pingPeriod = 54 * time.Second
	maxMsgSize = 4096
)

// Client wraps a gorilla WebSocket connection.
type Client struct {
	Hub         *Hub
	Conn        *gw.Conn
	WorkspaceID string
	UserID      string
	UserName    string
	Send        chan []byte
	done        chan struct{}
	closed      bool
	mu          sync.Mutex
}

// NewClient creates a client.
func NewClient(hub *Hub, conn *gw.Conn, workspaceID, userID, userName string) *Client {
	return &Client{
		Hub:         hub,
		Conn:        conn,
		WorkspaceID: workspaceID,
		UserID:      userID,
		UserName:    userName,
		Send:        make(chan []byte, 256),
		done:        make(chan struct{}),
	}
}

// Close closes the client connection.
func (c *Client) Close() {
	c.mu.Lock()
	defer c.mu.Unlock()
	if c.closed {
		return
	}
	c.closed = true
	close(c.done)
	if c.Conn != nil {
		_ = c.Conn.Close()
	}
}

// ReadPump reads messages from the connection.
func (c *Client) ReadPump() {
	defer func() {
		c.Hub.Unregister(c)
		c.Close()
	}()
	c.Conn.SetReadLimit(maxMsgSize)
	_ = c.Conn.SetReadDeadline(time.Now().Add(pongWait))
	c.Conn.SetPongHandler(func(string) error {
		return c.Conn.SetReadDeadline(time.Now().Add(pongWait))
	})
	for {
		_, message, err := c.Conn.ReadMessage()
		if err != nil {
			return
		}
		// Handle incoming client events (presence, typing).
		var e Event
		if err := json.Unmarshal(message, &e); err == nil && e.Type != "" {
			// Re-broadcast presence/typing to workspace.
			if e.Type == EventUserPresence || e.Type == EventTyping {
				if e.WorkspaceID == "" {
					e.WorkspaceID = c.WorkspaceID
				}
				e.Timestamp = time.Now().UTC()
				c.Hub.Broadcast(c.WorkspaceID, e)
			}
		}
	}
}

// WritePump writes messages to the connection.
func (c *Client) WritePump() {
	ticker := time.NewTicker(pingPeriod)
	defer func() {
		ticker.Stop()
		c.Close()
	}()
	for {
		select {
		case msg, ok := <-c.Send:
			_ = c.Conn.SetWriteDeadline(time.Now().Add(writeWait))
			if !ok {
				_ = c.Conn.WriteMessage(gw.CloseMessage, []byte{})
				return
			}
			if err := c.Conn.WriteMessage(gw.TextMessage, msg); err != nil {
				return
			}
		case <-ticker.C:
			_ = c.Conn.SetWriteDeadline(time.Now().Add(writeWait))
			if err := c.Conn.WriteMessage(gw.PingMessage, nil); err != nil {
				return
			}
		case <-c.done:
			return
		}
	}
}

// Start launches read/write pumps.
func (c *Client) Start() {
	c.Hub.Register(c)
	go c.ReadPump()
	go c.WritePump()
}

var _ = slog.Default
