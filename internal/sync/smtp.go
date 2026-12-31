package sync

import (
	"context"
	"crypto/tls"
	"fmt"
	"net"
	"net/smtp"
	"strconv"
	"strings"
	"time"
)

type SMTPConfig struct {
	Host     string
	Port     int
	Username string
	Password string
	UseTLS   bool
	StartTLS bool
	From     string
	Timeout  time.Duration
}

type SMTPClient struct {
	cfg SMTPConfig
}

func NewSMTPClient(cfg SMTPConfig) *SMTPClient {
	if cfg.Timeout == 0 {
		cfg.Timeout = 30 * time.Second
	}
	return &SMTPClient{cfg: cfg}
}

func (c *SMTPClient) Send(ctx context.Context, to, subject, body string) error {
	return c.SendMulti(ctx, []string{to}, subject, body, "")
}

func (c *SMTPClient) SendHTML(ctx context.Context, to, subject, html string) error {
	return c.SendMulti(ctx, []string{to}, subject, "", html)
}

func (c *SMTPClient) SendMulti(ctx context.Context, recipients []string, subject, text, html string) error {
	var last error
	for attempt := 0; attempt < 3; attempt++ {
		if err := c.sendOnce(ctx, recipients, subject, text, html); err != nil {
			last = err
			time.Sleep(time.Duration(attempt+1) * 100 * time.Millisecond)
			continue
		}
		return nil
	}
	return last
}

func (c *SMTPClient) sendOnce(ctx context.Context, recipients []string, subject, text, html string) error {
	addr := net.JoinHostPort(c.cfg.Host, strconv.Itoa(c.cfg.Port))
	from := c.cfg.From
	if from == "" {
		from = c.cfg.Username
	}
	msg := buildMessage(from, recipients, subject, text, html)

	var conn net.Conn
	var err error
	if c.cfg.UseTLS {
		conn, err = tls.DialWithDialer(&net.Dialer{Timeout: c.cfg.Timeout}, "tcp", addr, &tls.Config{ServerName: c.cfg.Host})
	} else {
		conn, err = net.DialTimeout("tcp", addr, c.cfg.Timeout)
	}
	if err != nil {
		return fmt.Errorf("smtp dial: %w", err)
	}
	client, err := smtp.NewClient(conn, c.cfg.Host)
	if err != nil {
		conn.Close()
		return fmt.Errorf("smtp client: %w", err)
	}
	defer client.Close()
	if err := client.Hello(c.cfg.Host); err != nil {
		return fmt.Errorf("smtp hello: %w", err)
	}

	if !c.cfg.UseTLS && c.cfg.StartTLS {
		if ok, _ := client.Extension("STARTTLS"); ok {
			if err := client.StartTLS(&tls.Config{ServerName: c.cfg.Host}); err != nil {
				return fmt.Errorf("smtp starttls: %w", err)
			}
		}
	}

	if c.cfg.Username != "" {
		auth := smtp.PlainAuth("", c.cfg.Username, c.cfg.Password, c.cfg.Host)
		if err := client.Auth(auth); err != nil {
			return fmt.Errorf("smtp auth: %w", err)
		}
	}
	if err := client.Mail(from); err != nil {
		return fmt.Errorf("smtp mail: %w", err)
	}
	for _, rcpt := range recipients {
		if err := client.Rcpt(rcpt); err != nil {
			return fmt.Errorf("smtp rcpt: %w", err)
		}
	}
	w, err := client.Data()
	if err != nil {
		return fmt.Errorf("smtp data: %w", err)
	}
	if _, err := w.Write([]byte(msg)); err != nil {
		w.Close()
		return fmt.Errorf("smtp write: %w", err)
	}
	if err := w.Close(); err != nil {
		return fmt.Errorf("smtp close data: %w", err)
	}
	return client.Quit()
}

func buildMessage(from string, to []string, subject, text, html string) string {
	var b strings.Builder
	b.WriteString("From: " + from + "\r\n")
	b.WriteString("To: " + strings.Join(to, ", ") + "\r\n")
	b.WriteString("Subject: " + subject + "\r\n")
	b.WriteString("MIME-Version: 1.0\r\n")
	if html != "" && text != "" {
		b.WriteString("Content-Type: multipart/alternative; boundary=\"alt\"\r\n\r\n")
		b.WriteString("--alt\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n" + text + "\r\n")
		b.WriteString("--alt\r\nContent-Type: text/html; charset=utf-8\r\n\r\n" + html + "\r\n--alt--\r\n")
	} else if html != "" {
		b.WriteString("Content-Type: text/html; charset=utf-8\r\n\r\n")
		b.WriteString(html)
	} else {
		b.WriteString("Content-Type: text/plain; charset=utf-8\r\n\r\n")
		b.WriteString(text)
	}
	return b.String()
}
