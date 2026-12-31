package sync

import (
	"bufio"
	"context"
	"net"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"
)

func TestIntegrationIMAPSMTPCalDAV(t *testing.T) {
	// IMAP mock
	ln, _ := net.Listen("tcp", "127.0.0.1:0")
	defer ln.Close()
	go func() {
		for {
			conn, err := ln.Accept()
			if err != nil {
				return
			}
			go func(c net.Conn) {
				defer c.Close()
				rw := bufio.NewReadWriter(bufio.NewReader(c), bufio.NewWriter(c))
				rw.WriteString("* OK ready\r\n")
				rw.Flush()
				for {
					line, err := rw.ReadString('\n')
					if err != nil {
						return
					}
					line = strings.TrimSpace(line)
					tag := "A0001"
					if f := strings.Fields(line); len(f) > 0 {
						tag = f[0]
					}
					if strings.Contains(line, "LOGIN") {
						rw.WriteString(tag + " OK login\r\n")
					} else if strings.Contains(line, "SELECT") {
						rw.WriteString("* 1 EXISTS\r\n" + tag + " OK select\r\n")
					} else if strings.Contains(line, "UID FETCH") {
						msg := "From: a@b.com\r\nTo: c@d.com\r\nSubject: Hi\r\nDate: Mon, 01 Jan 2024 00:00:00 +0000\r\n\r\nHello"
						rw.WriteString("* 1 FETCH (UID 9 RFC822 {" + itoa(len(msg)) + "})\r\n" + msg + "\r\n" + tag + " OK fetch\r\n")
					} else if strings.Contains(line, "LIST") {
						rw.WriteString("* LIST () \"/\" \"INBOX\"\r\n" + tag + " OK list\r\n")
					} else if strings.Contains(line, "LOGOUT") {
						rw.WriteString("* BYE\r\n" + tag + " OK logout\r\n")
						rw.Flush()
						return
					} else {
						rw.WriteString(tag + " OK\r\n")
					}
					rw.Flush()
				}
			}(conn)
		}
	}()

	ic := NewIMAPClient(IMAPConfig{Host: "127.0.0.1", Port: portOf(ln.Addr().String()), Username: "u", Password: "p"})
	if err := ic.Connect(context.Background()); err != nil {
		t.Fatal(err)
	}
	mbs, _ := ic.ListMailboxes(context.Background())
	if len(mbs) != 1 {
		t.Fatalf("mbs: %v", mbs)
	}
	msgs, err := ic.FetchMessages(context.Background(), "INBOX", "")
	if err != nil || len(msgs) != 1 {
		t.Fatalf("msgs: %v %v", err, msgs)
	}
	ic.Close()

	// SMTP mock
	ln2, _ := net.Listen("tcp", "127.0.0.1:0")
	defer ln2.Close()
	go func() {
		for {
			conn, err := ln2.Accept()
			if err != nil {
				return
			}
			go func(c net.Conn) {
				defer c.Close()
				rw := bufio.NewReadWriter(bufio.NewReader(c), bufio.NewWriter(c))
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
			}(conn)
		}
	}()

	sc := NewSMTPClient(SMTPConfig{Host: "127.0.0.1", Port: portOf(ln2.Addr().String()), Username: "u", Password: "p", From: "from@example.com", UseTLS: false})
	if err := sc.Send(context.Background(), "to@example.com", "subj", "body"); err != nil {
		t.Fatal(err)
	}
	if err := sc.SendMulti(context.Background(), []string{"a@x.com", "b@x.com"}, "subj", "text", "<b>html</b>"); err != nil {
		t.Fatal(err)
	}

	// CalDAV mock
	ics := "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:ev1\r\nSUMMARY:Meeting\r\nDESCRIPTION:Desc\r\nDTSTART:20240101T100000Z\r\nDTEND:20240101T110000Z\r\nLOCATION:Room\r\nATTENDEE;CN=Alice:mailto:alice@example.com\r\nEND:VEVENT\r\nEND:VCALENDAR"
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "text/calendar")
		w.Write([]byte(ics))
	}))
	defer srv.Close()
	cc := NewCalDAVClient(CalDAVConfig{BaseURL: srv.URL, Username: "u", Password: "p"})
	evs, err := cc.FetchEvents(context.Background(), time.Date(2024, 1, 1, 0, 0, 0, 0, time.UTC), time.Date(2024, 1, 2, 0, 0, 0, 0, time.UTC))
	if err != nil || len(evs) != 1 {
		t.Fatalf("caldav: %v %v", err, evs)
	}
}
