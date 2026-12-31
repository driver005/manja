package sync

import (
	"bufio"
	"context"
	"crypto/tls"
	"fmt"
	"net"
	"net/mail"
	"strconv"
	"strings"
	"time"
)

type IMAPConfig struct {
	Host     string
	Port     int
	Username string
	Password string
	UseTLS   bool
	Mailbox  string
}

type EmailMessage struct {
	UID         string
	Subject     string
	From        string
	To          string
	Date        time.Time
	BodyPreview string
}

type IMAPClient struct {
	cfg    IMAPConfig
	conn   net.Conn
	reader *bufio.Reader
	tag    int
}

func NewIMAPClient(cfg IMAPConfig) *IMAPClient {
	if cfg.Mailbox == "" {
		cfg.Mailbox = "INBOX"
	}
	return &IMAPClient{cfg: cfg}
}

func (c *IMAPClient) Connect(ctx context.Context) error {
	addr := net.JoinHostPort(c.cfg.Host, strconv.Itoa(c.cfg.Port))
	var conn net.Conn
	var err error
	if c.cfg.UseTLS {
		conn, err = tls.Dial("tcp", addr, &tls.Config{ServerName: c.cfg.Host})
	} else {
		conn, err = net.Dial("tcp", addr)
	}
	if err != nil {
		return fmt.Errorf("imap connect: %w", err)
	}
	c.conn = conn
	c.reader = bufio.NewReader(conn)
	// greeting
	if err := c.readGreeting(); err != nil {
		conn.Close()
		return err
	}
	// login
	if _, err := c.command(ctx, fmt.Sprintf("LOGIN %s %s", quote(c.cfg.Username), quote(c.cfg.Password))); err != nil {
		return fmt.Errorf("imap login: %w", err)
	}
	return nil
}

func (c *IMAPClient) Close() {
	if c.conn != nil {
		_, _ = c.command(context.Background(), "LOGOUT")
		c.conn.Close()
		c.conn = nil
	}
}

func (c *IMAPClient) ListMailboxes(ctx context.Context) ([]string, error) {
	resp, err := c.command(ctx, "LIST \"\" \"*\"")
	if err != nil {
		return nil, err
	}
	out := []string{}
	for _, line := range strings.Split(resp, "\n") {
		line = strings.TrimSpace(line)
		if !strings.HasPrefix(line, "* LIST") {
			continue
		}
		// parse last quoted token
		idx := strings.LastIndex(line, "\"")
		if idx > 0 {
			start := strings.LastIndex(line[:idx], "\"")
			if start >= 0 {
				out = append(out, line[start+1:idx])
			}
		}
	}
	return out, nil
}

func (c *IMAPClient) FetchMessages(ctx context.Context, mailbox, sinceUID string) ([]EmailMessage, error) {
	if mailbox == "" {
		mailbox = c.cfg.Mailbox
	}
	if _, err := c.command(ctx, fmt.Sprintf("SELECT %s", quote(mailbox))); err != nil {
		return nil, fmt.Errorf("imap select: %w", err)
	}
	// determine UID set
	uidSet := "1:*"
	if sinceUID != "" {
		// fetch UIDs greater than sinceUID
		n, err := strconv.Atoi(sinceUID)
		if err == nil {
			uidSet = fmt.Sprintf("%d:*", n+1)
		}
	}
	resp, err := c.command(ctx, fmt.Sprintf("UID FETCH %s (UID RFC822)", uidSet))
	if err != nil {
		return nil, fmt.Errorf("imap fetch: %w", err)
	}
	return parseFetch(resp)
}

func parseFetch(resp string) ([]EmailMessage, error) {
	out := []EmailMessage{}
	// Split by "* " lines starting fetch
	lines := strings.Split(resp, "\r\n")
	// Reassemble: find "* ... FETCH" then literal until next
	i := 0
	for i < len(lines) {
		line := lines[i]
		if !strings.HasPrefix(line, "*") || !strings.Contains(line, "FETCH") {
			i++
			continue
		}
		// extract uid from line: "* 1 FETCH (UID 123 RFC822 {size}"
		uid := ""
		if idx := strings.Index(line, "UID "); idx >= 0 {
			rest := line[idx+4:]
			fields := strings.Fields(rest)
			if len(fields) > 0 {
				uid = fields[0]
			}
		}
		// find literal size
		size := 0
		if idx := strings.Index(line, "{"); idx >= 0 {
			end := strings.Index(line[idx:], "}")
			if end > 0 {
				n, _ := strconv.Atoi(line[idx+1 : idx+end])
				size = n
			}
		}
		// collect literal bytes
		i++
		// skip empty
		var raw strings.Builder
		collected := 0
		for collected < size && i < len(lines) {
			// account for CRLF
			if collected > 0 {
				raw.WriteString("\r\n")
				collected += 2
			}
			chunk := lines[i]
			// if line longer? lines split by CRLF, each line is chunk
			if collected+len(chunk) > size {
				chunk = chunk[:size-collected]
			}
			raw.WriteString(chunk)
			collected += len(chunk)
			i++
		}
		msg, err := mail.ReadMessage(strings.NewReader(raw.String()))
		if err == nil {
			em := EmailMessage{UID: uid}
			em.Subject = msg.Header.Get("Subject")
			em.From = msg.Header.Get("From")
			em.To = msg.Header.Get("To")
			if d, err := msg.Header.Date(); err == nil {
				em.Date = d
			} else {
				em.Date = time.Now()
			}
			// preview first 500 chars of body
			buf := make([]byte, 500)
			n, _ := msg.Body.Read(buf)
			em.BodyPreview = string(buf[:n])
			out = append(out, em)
		}
		// skip to next
	}
	return out, nil
}

func (c *IMAPClient) readGreeting() error {
	for {
		line, err := c.reader.ReadString('\n')
		if err != nil {
			return fmt.Errorf("imap greeting: %w", err)
		}
		if strings.HasPrefix(line, "* OK") || strings.HasPrefix(line, "* PREAUTH") {
			return nil
		}
		if strings.HasPrefix(line, "* BYE") {
			return fmt.Errorf("imap bye: %s", line)
		}
	}
}

func (c *IMAPClient) command(ctx context.Context, cmd string) (string, error) {
	c.tag++
	tag := fmt.Sprintf("A%04d", c.tag)
	full := tag + " " + cmd + "\r\n"
	if _, err := c.conn.Write([]byte(full)); err != nil {
		return "", err
	}
	var b strings.Builder
	for {
		select {
		case <-ctx.Done():
			return "", ctx.Err()
		default:
		}
		line, err := c.reader.ReadString('\n')
		if err != nil {
			return b.String(), err
		}
		b.WriteString(line)
		trimmed := strings.TrimSpace(line)
		if strings.HasPrefix(trimmed, tag+" OK") {
			return b.String(), nil
		}
		if strings.HasPrefix(trimmed, tag+" NO") || strings.HasPrefix(trimmed, tag+" BAD") {
			return b.String(), fmt.Errorf("imap: %s", trimmed)
		}
	}
}

func quote(s string) string {
	return "\"" + strings.ReplaceAll(s, "\"", "\\\"") + "\""
}
