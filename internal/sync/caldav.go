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
	BaseURL  string
	Username string
	Password string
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
	return &CalDAVClient{cfg: cfg, client: &http.Client{Timeout: 30 * time.Second}}
}

func (c *CalDAVClient) FetchEvents(ctx context.Context, start, end time.Time) ([]CalendarEvent, error) {
	// Try REPORT calendar-query first
	events, err := c.fetchViaReport(ctx, start, end)
	if err == nil {
		return events, nil
	}
	// Fallback: GET the calendar URL and parse all VEVENTs, filter client-side
	return c.fetchViaGet(ctx, start, end)
}

func (c *CalDAVClient) fetchViaReport(ctx context.Context, start, end time.Time) ([]CalendarEvent, error) {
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
		return nil, err
	}
	req.SetBasicAuth(c.cfg.Username, c.cfg.Password)
	req.Header.Set("Content-Type", "application/xml; charset=utf-8")
	req.Header.Set("Depth", "1")

	resp, err := c.client.Do(req)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	if resp.StatusCode < 200 || resp.StatusCode >= 300 {
		b, _ := io.ReadAll(resp.Body)
		return nil, fmt.Errorf("caldav report: %s %s", resp.Status, string(b))
	}
	data, _ := io.ReadAll(resp.Body)
	return parseMultistatusICS(data, start, end)
}

type multistatus struct {
	XMLName xml.Name `xml:"multistatus"`
	Resps   []struct {
		Propstat struct {
			Prop struct {
				CalData string `xml:"calendar-data"`
			} `xml:"prop"`
		} `xml:"propstat"`
	} `xml:"response"`
}

func parseMultistatusICS(data []byte, start, end time.Time) ([]CalendarEvent, error) {
	var ms multistatus
	if err := xml.Unmarshal(data, &ms); err != nil {
		// maybe plain ICS
		return parseICS(string(data), start, end)
	}
	out := []CalendarEvent{}
	for _, r := range ms.Resps {
		cd := r.Propstat.Prop.CalData
		if cd == "" {
			continue
		}
		evs, _ := parseICS(cd, start, end)
		out = append(out, evs...)
	}
	if len(out) == 0 {
		// try parse whole body as ICS
		evs, err := parseICS(string(data), start, end)
		if err == nil {
			return evs, nil
		}
	}
	return out, nil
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

func parseICS(data string, start, end time.Time) ([]CalendarEvent, error) {
	out := []CalendarEvent{}
	scanner := bufio.NewScanner(strings.NewReader(data))
	scanner.Buffer(make([]byte, 1024*1024), 1024*1024)
	var current *CalendarEvent
	var inEvent bool
	for scanner.Scan() {
		line := strings.TrimSpace(scanner.Text())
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
		// unfold handled by scanner? ICS folding: lines starting space. We'll handle simple.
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
			// extract CN or email
			email := val
			if idx := strings.Index(strings.ToLower(email), "mailto:"); idx >= 0 {
				email = email[idx+7:]
			}
			// CN param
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
	// key like ATTENDEE;CN=Name;ROLE=REQ-PARTICIPANT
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
	// date-only
	formats := []string{
		"20060102T150405Z",
		"20060102T150405",
		"20060102",
	}
	for _, f := range formats {
		if t, err := time.Parse(f, val); err == nil {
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
