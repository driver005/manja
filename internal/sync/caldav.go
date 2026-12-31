package sync

import (
	"bufio"
	"context"
	"encoding/xml"
	"fmt"
	"io"
	"net/http"
	"strings"
	"time"
)

type CalDAVConfig struct {
	BaseURL   string
	Username  string
	Password  string
	SyncToken string
	Timeout   time.Duration
}

type CalendarEvent struct {
	UID         string
	Title       string
	Description string
	Start       time.Time
	End         time.Time
	Location    string
	Attendees   []string
}

type CalDAVClient struct {
	cfg    CalDAVConfig
	client *http.Client
}

func NewCalDAVClient(cfg CalDAVConfig) *CalDAVClient {
	if cfg.Timeout == 0 {
		cfg.Timeout = 30 * time.Second
	}
	return &CalDAVClient{cfg: cfg, client: &http.Client{Timeout: cfg.Timeout}}
}

func (c *CalDAVClient) FetchEvents(ctx context.Context, start, end time.Time) ([]CalendarEvent, error) {
	evs, _, err := c.FetchEventsWithToken(ctx, start, end)
	return evs, err
}

func (c *CalDAVClient) FetchEventsWithToken(ctx context.Context, start, end time.Time) ([]CalendarEvent, string, error) {
	// Try REPORT calendar-query first
	events, token, err := c.fetchViaReport(ctx, start, end)
	if err == nil {
		c.cfg.SyncToken = token
		if token == "" {
			token = c.cfg.SyncToken
		}
		return events, token, nil
	}
	// Fallback GET
	events, err = c.fetchViaGet(ctx, start, end)
	return events, c.cfg.SyncToken, err
}

func (c *CalDAVClient) Propfind(ctx context.Context, url string) (string, error) {
	req, err := http.NewRequestWithContext(ctx, "PROPFIND", url, strings.NewReader(`<?xml version="1.0"?><D:propfind xmlns:D="DAV:"><D:prop><D:displayname/><D:getetag/></D:prop></D:propfind>`))
	if err != nil {
		return "", err
	}
	req.SetBasicAuth(c.cfg.Username, c.cfg.Password)
	req.Header.Set("Content-Type", "application/xml; charset=utf-8")
	req.Header.Set("Depth", "1")
	resp, err := c.client.Do(req)
	if err != nil {
		return "", err
	}
	defer resp.Body.Close()
	data, _ := io.ReadAll(resp.Body)
	if resp.StatusCode < 200 || resp.StatusCode >= 300 {
		return "", fmt.Errorf("caldav propfind: %s %s", resp.Status, string(data))
	}
	return string(data), nil
}

func (c *CalDAVClient) fetchViaReport(ctx context.Context, start, end time.Time) ([]CalendarEvent, string, error) {
	body := fmt.Sprintf(`<?xml version="1.0" encoding="utf-8"?>
<C:calendar-query xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
  <D:prop>
    <D:getetag/>
    <C:calendar-data/>
  </D:prop>
  <C:filter>
    <C:comp-filter name="VCALENDAR">
      <C:comp-filter name="VEVENT">
        <C:time-range start="%s" end="%s"/>
      </C:comp-filter>
    </C:comp-filter>
  </C:filter>
</C:calendar-query>`, start.UTC().Format("20060102T150405Z"), end.UTC().Format("20060102T150405Z"))

	req, err := http.NewRequestWithContext(ctx, "REPORT", c.cfg.BaseURL, strings.NewReader(body))
	if err != nil {
		return nil, "", err
	}
	req.SetBasicAuth(c.cfg.Username, c.cfg.Password)
	req.Header.Set("Content-Type", "application/xml; charset=utf-8")
	req.Header.Set("Depth", "1")

	resp, err := c.client.Do(req)
	if err != nil {
		return nil, "", err
	}
	defer resp.Body.Close()
	if resp.StatusCode < 200 || resp.StatusCode >= 300 {
		b, _ := io.ReadAll(resp.Body)
		return nil, "", fmt.Errorf("caldav report: %s %s", resp.Status, string(b))
	}
	data, _ := io.ReadAll(resp.Body)
	evs, token := parseMultistatusICSWithToken(data, start, end, c.cfg.SyncToken)
	return evs, token, nil
}

type multistatus struct {
	XMLName xml.Name `xml:"multistatus"`
	Resps   []struct {
		Propstat struct {
			Prop struct {
				CalData   string `xml:"calendar-data"`
				SyncToken string `xml:"sync-token"`
				GetCTag   string `xml:"getctag"`
			} `xml:"prop"`
		} `xml:"propstat"`
	} `xml:"response"`
	SyncToken string `xml:"sync-token"`
}

func parseMultistatusICS(data []byte, start, end time.Time) ([]CalendarEvent, error) {
	evs, _ := parseMultistatusICSWithToken(data, start, end, "")
	return evs, nil
}

func parseMultistatusICSWithToken(data []byte, start, end time.Time, prev string) ([]CalendarEvent, string) {
	var ms multistatus
	token := prev
	if err := xml.Unmarshal(data, &ms); err != nil {
		evs, _ := parseICS(string(data), start, end)
		return evs, token
	}
	out := []CalendarEvent{}
	for _, r := range ms.Resps {
		cd := r.Propstat.Prop.CalData
		if cd != "" {
			evs, _ := parseICS(cd, start, end)
			out = append(out, evs...)
		}
		if r.Propstat.Prop.SyncToken != "" {
			token = r.Propstat.Prop.SyncToken
		}
		if r.Propstat.Prop.GetCTag != "" {
			token = r.Propstat.Prop.GetCTag
		}
	}
	if ms.SyncToken != "" {
		token = ms.SyncToken
	}
	if len(out) == 0 {
		evs, err := parseICS(string(data), start, end)
		if err == nil {
			return evs, token
		}
	}
	return out, token
}

func (c *CalDAVClient) fetchViaGet(ctx context.Context, start, end time.Time) ([]CalendarEvent, error) {
	req, err := http.NewRequestWithContext(ctx, "GET", c.cfg.BaseURL, nil)
	if err != nil {
		return nil, err
	}
	req.SetBasicAuth(c.cfg.Username, c.cfg.Password)
	resp, err := c.client.Do(req)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	if resp.StatusCode < 200 || resp.StatusCode >= 300 {
		b, _ := io.ReadAll(resp.Body)
		return nil, fmt.Errorf("caldav get: %s %s", resp.Status, string(b))
	}
	data, _ := io.ReadAll(resp.Body)
	return parseICS(string(data), start, end)
}

func unfoldLines(data string) string {
	lines := strings.Split(data, "\n")
	out := []string{}
	for _, line := range lines {
		if strings.HasPrefix(line, " ") || strings.HasPrefix(line, "\t") {
			if len(out) > 0 {
				out[len(out)-1] += strings.TrimLeft(line, " \t")
				continue
			}
		}
		out = append(out, line)
	}
	return strings.Join(out, "\n")
}

func parseICS(data string, start, end time.Time) ([]CalendarEvent, error) {
	data = unfoldLines(data)
	out := []CalendarEvent{}
	scanner := bufio.NewScanner(strings.NewReader(data))
	scanner.Buffer(make([]byte, 1024*1024), 1024*1024)
	var current *CalendarEvent
	var inEvent bool
	for scanner.Scan() {
		line := strings.TrimRight(scanner.Text(), "\r")
		line = strings.TrimSpace(line)
		if line == "BEGIN:VEVENT" {
			inEvent = true
			current = &CalendarEvent{}
			continue
		}
		if line == "END:VEVENT" {
			if current != nil {
				if inRange(current.Start, current.End, start, end) {
					out = append(out, *current)
				}
			}
			inEvent = false
			current = nil
			continue
		}
		if !inEvent || current == nil {
			continue
		}
		key, val := splitICS(line)
		switch {
		case key == "UID":
			current.UID = val
		case key == "SUMMARY":
			current.Title = unescapeICS(val)
		case key == "DESCRIPTION":
			current.Description = unescapeICS(val)
		case key == "LOCATION":
			current.Location = unescapeICS(val)
		case strings.HasPrefix(key, "DTSTART"):
			current.Start = parseICSTime(val, key)
		case strings.HasPrefix(key, "DTEND"):
			current.End = parseICSTime(val, key)
		case strings.HasPrefix(key, "ATTENDEE"):
			email := val
			if idx := strings.Index(strings.ToLower(email), "mailto:"); idx >= 0 {
				email = email[idx+7:]
			}
			if cn := icsParam(key, "CN"); cn != "" {
				email = cn
			}
			current.Attendees = append(current.Attendees, email)
		}
	}
	if err := scanner.Err(); err != nil {
		return nil, err
	}
	return out, nil
}

func splitICS(line string) (string, string) {
	idx := strings.Index(line, ":")
	if idx < 0 {
		return line, ""
	}
	return line[:idx], line[idx+1:]
}

func icsParam(key, param string) string {
	for _, part := range strings.Split(key, ";") {
		if strings.HasPrefix(strings.ToUpper(part), param+"=") {
			v := part[len(param)+1:]
			v = strings.Trim(v, "\"")
			return v
		}
	}
	return ""
}

func parseICSTime(val, key string) time.Time {
	val = strings.TrimSpace(val)
	loc := time.UTC
	if tz := icsParam(key, "TZID"); tz != "" {
		if l, err := time.LoadLocation(tz); err == nil {
			loc = l
		}
	}
	formats := []string{
		"20060102T150405Z",
		"20060102T150405",
		"20060102",
	}
	for _, f := range formats {
		if t, err := time.ParseInLocation(f, val, loc); err == nil {
			if strings.HasSuffix(val, "Z") {
				return t.UTC()
			}
			return t
		}
	}
	return time.Time{}
}

func unescapeICS(s string) string {
	s = strings.ReplaceAll(s, "\\n", "\n")
	s = strings.ReplaceAll(s, "\\,", ",")
	s = strings.ReplaceAll(s, "\\;", ";")
	s = strings.ReplaceAll(s, "\\\\", "\\")
	return s
}

func inRange(s, e, start, end time.Time) bool {
	if s.IsZero() {
		return true
	}
	if !end.IsZero() && s.After(end) {
		return false
	}
	if !start.IsZero() && e.Before(start) && !e.IsZero() {
		return false
	}
	return true
}
