package websocket

import (
	"sync"
	"testing"
)

func TestHubRegisterBroadcastUnregister(t *testing.T) {
	hub := NewHub()
	c1 := &Client{Hub: hub, WorkspaceID: "w1", Send: make(chan []byte, 8), done: make(chan struct{})}
	c2 := &Client{Hub: hub, WorkspaceID: "w1", Send: make(chan []byte, 8), done: make(chan struct{})}
	hub.Register(c1)
	hub.Register(c2)
	if hub.ClientCount("w1") != 2 {
		t.Fatalf("count %d", hub.ClientCount("w1"))
	}
	hub.Broadcast("w1", NewEvent(EventRecordCreated, "w1", map[string]string{"name": "x"}))
	// both should receive
	for _, c := range []*Client{c1, c2} {
		select {
		case msg := <-c.Send:
			if len(msg) == 0 {
				t.Fatal("empty msg")
			}
		default:
			t.Fatal("no msg received")
		}
	}
	hub.Unregister(c1)
	if hub.ClientCount("w1") != 1 {
		t.Fatalf("count %d", hub.ClientCount("w1"))
	}
	hub.Shutdown()
	if hub.TotalClients() != 0 {
		t.Fatalf("total %d", hub.TotalClients())
	}
}

func TestHubConcurrency(t *testing.T) {
	hub := NewHub()
	var wg sync.WaitGroup
	for i := 0; i < 50; i++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			c := &Client{Hub: hub, WorkspaceID: "w", Send: make(chan []byte, 4), done: make(chan struct{})}
			hub.Register(c)
			hub.Broadcast("w", NewEvent(EventTyping, "w", nil))
			hub.Unregister(c)
		}()
	}
	wg.Wait()
	hub.Shutdown()
}

func TestHubIsolation(t *testing.T) {
	hub := NewHub()
	c1 := &Client{Hub: hub, WorkspaceID: "a", Send: make(chan []byte, 4), done: make(chan struct{})}
	c2 := &Client{Hub: hub, WorkspaceID: "b", Send: make(chan []byte, 4), done: make(chan struct{})}
	hub.Register(c1)
	hub.Register(c2)
	hub.Broadcast("a", NewEvent(EventRecordUpdated, "a", nil))
	select {
	case <-c1.Send:
	default:
		t.Fatal("c1 should receive")
	}
	select {
	case <-c2.Send:
		t.Fatal("c2 should not receive")
	default:
	}
	hub.Shutdown()
}
