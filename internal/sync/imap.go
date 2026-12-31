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
	StartTLS bool
	Mailbox  string
	Timeout  time.Duration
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
	if cfg.Timeout == 0 {
		cfg.Timeout = 30 * time.Second
	}
	return &IMAPClient{cfg: cfg}
}

func (c *IMAPClient) Connect(ctx context.Context) error {
	return c.connect(ctx)
}

func (c *IMAPClient) connect(ctx context.Context) error {
	addr := net.JoinHostPort(c.cfg.Host, strconv.Itoa(c.cfg.Port))
	var conn net.Conn
	var err error
	if c.cfg.UseTLS {
		conn, err = tls.DialWithDialer(&net.Dialer{Timeout: c.cfg.Timeout}, "tcp", addr, &tls.Config{ServerName: c.cfg.Host})
	} else {
		conn, err = net.DialTimeout("tcp", addr, c.cfg.Timeout)
	}
	if err != nil {
		return fmt.Errorf("imap connect: %w", err)
	}
	c.conn = conn
	c.reader = bufio.NewReader(conn)
	if err := c.readGreeting(); err != nil {
		conn.Close()
		c.conn = nil
		return err
	}
	if !c.cfg.UseTLS && c.cfg.StartTLS {
		if _, err := c.command(ctx, "STARTTLS"); err != nil {
			c.Close()
			return fmt.Errorf("imap starttls: %w", err)
		}
		tlsConn := tls.Client(conn, &tls.Config{ServerName: c.cfg.Host})
		if err := tlsConn.HandshakeContext(ctx); err != nil {
			c.Close()
			return fmt.Errorf("imap starttls handshake: %w", err)
		}
		c.conn = tlsConn
		c.reader = bufio.NewReader(tlsConn)
	}
	if _, err := c.command(ctx, fmt.Sprintf("LOGIN %s %s", quote(c.cfg.Username), quote(c.cfg.Password))); err != nil {
		c.Close()
		return fmt.Errorf("imap login: %w", err)
	}
	return nil
}

func (c *IMAPClient) Close() {
	if c.conn != nil {
		_, _ = c.command(context.Background(), "LOGOUT")
		c.conn.Close()
		c.conn = nil
		c.reader = nil
	}
}

func (c *IMAPClient) ensureConnected(ctx context.Context) error {
	if c.conn == nil {
		return c.connect(ctx)
	}
	return nil
}

func (c *IMAPClient) withRetry(ctx context.Context, fn func() error) error {
	var last error
	for attempt := 0; attempt < 3; attempt++ {
		if err := c.ensureConnected(ctx); err != nil {
			last = err
			time.Sleep(time.Duration(attempt+1) * 100 * time.Millisecond)
			continue
		}
		if err := fn(); err != nil {
			last = err
			c.Close()
			time.Sleep(time.Duration(attempt+1) * 100 * time.Millisecond)
			continue
		}
		return nil
	}
	return last
}

func (c *IMAPClient) ListMailboxes(ctx context.Context) ([]string, error) {
	var out []string
	err := c.withRetry(ctx, func() error {
		resp, err := c.command(ctx, "LIST \"\" \"*\"")
		if err != nil {
			return err
		}
		out = []string{}
		for _, line := range strings.Split(resp, "\n") {
			line = strings.TrimSpace(line)
			if !strings.HasPrefix(line, "* LIST") {
				continue
			}
			idx := strings.LastIndex(line, "\"")
			if idx > 0 {
				start := strings.LastIndex(line[:idx], "\"")
				if start >= 0 {
					out = append(out, line[start+1:idx])
				}
			}
		}
		return nil
	})
	return out, err
}

func (c *IMAPClient) FetchMessages(ctx context.Context, mailbox, sinceUID string) ([]EmailMessage, error) {
	if mailbox == "" {
		mailbox = c.cfg.Mailbox
	}
	var msgs []EmailMessage
	err := c.withRetry(ctx, func() error {
		if _, err := c.command(ctx, fmt.Sprintf("SELECT %s", quote(mailbox))); err != nil {
			return fmt.Errorf("imap select: %w", err)
		}
		uidSet := "1:*"
		if sinceUID != "" {
			n, err := strconv.Atoi(sinceUID)
			if err == nil && n > 0 {
				uidSet = fmt.Sprintf("%d:*", n+1)
			}
		}
		resp, err := c.command(ctx, fmt.Sprintf("UID FETCH %s (UID RFC822)", uidSet))
		if err != nil {
			return fmt.Errorf("imap fetch: %w", err)
		}
		parsed, err := parseFetch(resp)
		if err != nil {
			return err
		}
		msgs = parsed
		return nil
	})
	return msgs, err
}

func parseFetch(resp string) ([]EmailMessage, error) {
	out := []EmailMessage{}
	lines := strings.Split(resp, "\r\n")
	i := 0
	for i < len(lines) {
		line := lines[i]
		if !strings.HasPrefix(line, "*") || !strings.Contains(line, "FETCH") {
			i++
			continue
		}
		uid := ""
		if idx := strings.Index(line, "UID "); idx >= 0 {
			rest := line[idx+4:]
			fields := strings.Fields(rest)
			if len(fields) > 0 {
				uid = fields[0]
			}
		}
		size := 0
		if idx := strings.Index(line, "{"); idx >= 0 {
			end := strings.Index(line[idx:], "}")
			if end > 0 {
				n, _ := strconv.Atoi(line[idx+1 : idx+end])
				size = n
			}
		}
		i++
		var raw strings.Builder
		collected := 0
		for collected < size && i < len(lines) {
			if collected > 0 {
				raw.WriteString("\r\n")
				collected += 2
			}
			chunk := lines[i]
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
			buf := make([]byte, 500)
			n, _ := msg.Body.Read(buf)
			em.BodyPreview = string(buf[:n])
			out = append(out, em)
		}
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
