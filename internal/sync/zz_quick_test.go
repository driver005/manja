package sync

import (
	"bufio"
	"context"
	"net"
	"strings"
	"testing"
)

func TestQuickMulti(t *testing.T) {
	ln, _ := net.Listen("tcp", "127.0.0.1:0")
	defer ln.Close()
	go func() {
		conn, _ := ln.Accept()
		defer conn.Close()
		rw := bufio.NewReadWriter(bufio.NewReader(conn), bufio.NewWriter(conn))
		rw.WriteString("220 ready\r\n")
		rw.Flush()
		for {
			line, err := rw.ReadString('\n')
			if err != nil {
				return
			}
			cmd := strings.ToUpper(strings.TrimSpace(line))
			if strings.HasPrefix(cmd, "EHLO") || strings.HasPrefix(cmd, "HELO") {
				rw.WriteString("250-ok\r\n250 AUTH PLAIN\r\n")
			} else if strings.HasPrefix(cmd, "AUTH") {
				rw.WriteString("235 auth ok\r\n")
			} else if strings.HasPrefix(cmd, "MAIL FROM") {
				rw.WriteString("250 ok\r\n")
			} else if strings.HasPrefix(cmd, "RCPT TO") {
				rw.WriteString("250 ok\r\n")
			} else if cmd == "DATA" {
				rw.WriteString("354 go\r\n")
				rw.Flush()
				for {
					l, _ := rw.ReadString('\n')
					if strings.TrimSpace(l) == "." {
						break
					}
				}
				rw.WriteString("250 queued\r\n")
				rw.Flush()
			} else if cmd == "QUIT" {
				rw.WriteString("221 bye\r\n")
				rw.Flush()
				return
			} else {
				rw.WriteString("250 ok\r\n")
			}
			rw.Flush()
		}
	}()
	sc := NewSMTPClient(SMTPConfig{Host: "127.0.0.1", Port: portOf(ln.Addr().String()), Username: "u", Password: "p", From: "from@example.com"})
	if err := sc.SendMulti(context.Background(), []string{"a@x.com", "b@x.com"}, "subj", "text", "<b>html</b>"); err != nil {
		t.Fatal(err)
	}
	t.Log("ok")
}
