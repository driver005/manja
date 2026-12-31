package sync

import (
	"bufio"
	"context"
	"net"
	"strings"
	"testing"
)

func TestSMTPSend(t *testing.T) {
	ln, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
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
			line = strings.TrimSpace(line)
			cmd := strings.ToUpper(line)
			if strings.HasPrefix(cmd, "EHLO") || strings.HasPrefix(cmd, "HELO") {
				rw.WriteString("250-ok\r\n250 AUTH PLAIN\r\n")
				rw.Flush()
			} else if strings.HasPrefix(cmd, "AUTH") {
				rw.WriteString("235 auth ok\r\n")
				rw.Flush()
			} else if strings.HasPrefix(cmd, "MAIL FROM") {
				rw.WriteString("250 ok\r\n")
				rw.Flush()
			} else if strings.HasPrefix(cmd, "RCPT TO") {
				rw.WriteString("250 ok\r\n")
				rw.Flush()
			} else if cmd == "DATA" {
				rw.WriteString("354 go\r\n")
				rw.Flush()
				// read until .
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
				rw.Flush()
			}
		}
	}()

	port := portOf(ln.Addr().String())
	client := NewSMTPClient(SMTPConfig{
		Host:     "127.0.0.1",
		Port:     port,
		Username: "user",
		Password: "pass",
		UseTLS:   false,
		From:     "from@example.com",
	})
	if err := client.Send(context.Background(), "to@example.com", "subj", "body"); err != nil {
		t.Fatal(err)
	}
}
