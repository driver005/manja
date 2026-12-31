package websocket

import (
	"net/http"

	"github.com/driver005/manja/internal/store"
	gw "github.com/gorilla/websocket"
)

var upgrader = gw.Upgrader{
	ReadBufferSize:  1024,
	WriteBufferSize: 1024,
	CheckOrigin: func(r *http.Request) bool {
		return true
	},
}

// Handler returns an HTTP handler that upgrades to WebSocket.
func Handler(hub *Hub, st *store.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		// Verify session from cookie.
		cookie, err := r.Cookie("manja_session")
		if err != nil || cookie.Value == "" {
			http.Error(w, "unauthorized", http.StatusUnauthorized)
			return
		}
		identity, session, err := st.IdentityBySession(r.Context(), cookie.Value)
		if err != nil {
			http.Error(w, "unauthorized", http.StatusUnauthorized)
			return
		}
		conn, err := upgrader.Upgrade(w, r, nil)
		if err != nil {
			return
		}
		client := NewClient(hub, conn, session.WorkspaceID, identity.User.ID, identity.User.Name)
		client.Start()
	}
}
