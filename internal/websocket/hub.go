package websocket

import (
	"sync"
)

// Hub manages WebSocket clients grouped by workspace.
type Hub struct {
	mu      sync.RWMutex
	clients map[string]map[*Client]struct{} // workspaceID -> set
	done    chan struct{}
	closed  bool
}

// NewHub creates a new hub.
func NewHub() *Hub {
	return &Hub{
		clients: make(map[string]map[*Client]struct{}),
		done:    make(chan struct{}),
	}
}

// Register adds a client to the hub.
func (h *Hub) Register(c *Client) {
	h.mu.Lock()
	defer h.mu.Unlock()
	if h.closed {
		return
	}
	if h.clients[c.WorkspaceID] == nil {
		h.clients[c.WorkspaceID] = make(map[*Client]struct{})
	}
	h.clients[c.WorkspaceID][c] = struct{}{}
}

// Unregister removes a client.
func (h *Hub) Unregister(c *Client) {
	h.mu.Lock()
	defer h.mu.Unlock()
	if set, ok := h.clients[c.WorkspaceID]; ok {
		delete(set, c)
		if len(set) == 0 {
			delete(h.clients, c.WorkspaceID)
		}
	}
}

// Broadcast sends an event to all clients in a workspace.
func (h *Hub) Broadcast(workspaceID string, e Event) {
	b, err := MarshalEvent(e)
	if err != nil {
		return
	}
	h.mu.RLock()
	defer h.mu.RUnlock()
	if h.closed {
		return
	}
	set := h.clients[workspaceID]
	for c := range set {
		select {
		case c.Send <- b:
		default:
			// drop if slow
		}
	}
}

// ClientCount returns number of clients in a workspace.
func (h *Hub) ClientCount(workspaceID string) int {
	h.mu.RLock()
	defer h.mu.RUnlock()
	return len(h.clients[workspaceID])
}

// TotalClients returns total connected clients.
func (h *Hub) TotalClients() int {
	h.mu.RLock()
	defer h.mu.RUnlock()
	n := 0
	for _, set := range h.clients {
		n += len(set)
	}
	return n
}

// Shutdown stops the hub and closes all clients.
func (h *Hub) Shutdown() {
	h.mu.Lock()
	if h.closed {
		h.mu.Unlock()
		return
	}
	h.closed = true
	// collect clients
	var all []*Client
	for _, set := range h.clients {
		for c := range set {
			all = append(all, c)
		}
	}
	h.clients = make(map[string]map[*Client]struct{})
	h.mu.Unlock()

	for _, c := range all {
		c.Close()
	}
	close(h.done)
}

// Done returns channel closed on shutdown.
func (h *Hub) Done() <-chan struct{} {
	return h.done
}
