package sync

import (
	"bufio"
	"context"
	"net"
	"strings"
	"testing"
)

func TestIMAPListAndFetch(t *testing.T) {
	ln, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	defer ln.Close()
	go func() {
		conn, err := ln.Accept()
		if err != nil {
			return
		}
		defer conn.Close()
		rw := bufio.NewReadWriter(bufio.NewReader(conn), bufio.NewWriter(conn))
		rw.WriteString("* OK ready\r\n")
		rw.Flush()
		for {
			line, err := rw.ReadString('\n')
			if err != nil {
				return
			}
			line = strings.TrimSpace(line)
			if strings.HasPrefix(line, "A") && strings.Contains(line, "LOGIN") {
				rw.WriteString(strings.Fields(line)[0] + " OK login\r\n")
				rw.Flush()
				continue
			}
			if strings.Contains(line, "LIST") {
				rw.WriteString("* LIST () \"/\" \"INBOX\"\r\n")
				rw.WriteString(strings.Fields(line)[0] + " OK list\r\n")
				rw.Flush()
				continue
			}
			if strings.Contains(line, "SELECT") {
				rw.WriteString("* 1 EXISTS\r\n")
				rw.WriteString(strings.Fields(line)[0] + " OK select\r\n")
				rw.Flush()
				continue
			}
			if strings.Contains(line, "UID FETCH") {
				msg := "From: a@b.com\r\nTo: c@d.com\r\nSubject: Hi\r\nDate: Mon, 01 Jan 2024 00:00:00 +0000\r\n\r\nHello world"
				rw.WriteString("* 1 FETCH (UID 5 RFC822 {" + itoa(len(msg)) + "})\r\n")
				rw.WriteString(msg + "\r\n")
				rw.WriteString(strings.Fields(line)[0] + " OK fetch\r\n")
				rw.Flush()
				continue
			}
			if strings.Contains(line, "LOGOUT") {
				rw.WriteString("* BYE\r\n")
				rw.WriteString(strings.Fields(line)[0] + " OK logout\r\n")
				rw.Flush()
				return
			}
		}
	}()

	client := NewIMAPClient(IMAPConfig{
		Host:     "127.0.0.1",
		Port:     portOf(ln.Addr().String()),
		Username: "user",
		Password: "pass",
		UseTLS:   false,
	})
	if err := client.Connect(context.Background()); err != nil {
		t.Fatal(err)
	}
	defer client.Close()
	mbs, err := client.ListMailboxes(context.Background())
	if err != nil || len(mbs) != 1 || mbs[0] != "INBOX" {
		t.Fatalf("mailboxes: %v %v", err, mbs)
	}
	msgs, err := client.FetchMessages(context.Background(), "INBOX", "")
	if err != nil {
		t.Fatal(err)
	}
	if len(msgs) != 1 {
		t.Fatalf("expected 1 msg, got %d", len(msgs))
	}
	if msgs[0].Subject != "Hi" || msgs[0].From != "a@b.com" {
		t.Fatalf("bad msg: %+v", msgs[0])
	}
	if msgs[0].BodyPreview != "Hello world" {
		t.Fatalf("preview: %q", msgs[0].BodyPreview)
	}
}

func itoa(n int) string {
	// simple
	s := ""
	if n == 0 {
		return "0"
	}
	for n > 0 {
		s = string(rune('0'+n%10)) + s
		n /= 10
	}
	return s
}

func portOf(addr string) int {
	// addr host:port
	i := strings.LastIndex(addr, ":")
	n := 0
	for _, c := range addr[i+1:] {
		n = n*10 + int(c-'0')
	}
	return n
}
