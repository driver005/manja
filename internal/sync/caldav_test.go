package sync

import (
	"context"
	"net/http"
	"net/http/httptest"
	"testing"
	"time"
)

func TestCalDAVFetch(t *testing.T) {
	ics := `BEGIN:VCALENDAR
VERSION:2.0
BEGIN:VEVENT
UID:ev1
SUMMARY:Meeting
DESCRIPTION:Desc
DTSTART:20240101T100000Z
DTEND:20240101T110000Z
LOCATION:Room
ATTENDEE;CN=Alice:mailto:alice@example.com
END:VEVENT
END:VCALENDAR`
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "text/calendar")
		w.Write([]byte(ics))
	}))
	defer srv.Close()

	client := NewCalDAVClient(CalDAVConfig{BaseURL: srv.URL, Username: "u", Password: "p"})
	evs, err := client.FetchEvents(context.Background(), time.Date(2024, 1, 1, 0, 0, 0, 0, time.UTC), time.Date(2024, 1, 2, 0, 0, 0, 0, time.UTC))
	if err != nil {
		t.Fatal(err)
	}
	if len(evs) != 1 {
		t.Fatalf("expected 1 event, got %d", len(evs))
	}
	e := evs[0]
	if e.Title != "Meeting" || e.Location != "Room" || len(e.Attendees) != 1 {
		t.Fatalf("bad event: %+v", e)
	}
}
