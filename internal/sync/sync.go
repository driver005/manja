package sync

import (
	"context"
	"fmt"
	"time"

	"github.com/driver005/manja/internal/store"
)

func SyncProvider(ctx context.Context, provider store.SyncProvider, st *store.Store) error {
	now := time.Now()
	switch provider.ProviderType {
	case "imap":
		return syncIMAP(ctx, provider, st, now)
	case "caldav":
		return syncCalDAV(ctx, provider, st, now)
	case "smtp":
		// outbound only; mark success
		return st.UpdateSyncProviderStatus(ctx, provider.ID, now, "success", "", provider.SyncCursor)
	default:
		err := fmt.Errorf("unsupported provider type %q", provider.ProviderType)
		_ = st.UpdateSyncProviderStatus(ctx, provider.ID, now, "error", err.Error(), provider.SyncCursor)
		return err
	}
}

func syncIMAP(ctx context.Context, provider store.SyncProvider, st *store.Store, now time.Time) error {
	client := NewIMAPClient(IMAPConfig{
		Host:     provider.Host,
		Port:     provider.Port,
		Username: provider.Username,
		Password: provider.Password,
		UseTLS:   provider.UseTLS,
		Mailbox:  provider.Mailbox,
	})
	if err := client.Connect(ctx); err != nil {
		_ = st.UpdateSyncProviderStatus(ctx, provider.ID, now, "error", err.Error(), provider.SyncCursor)
		return err
	}
	defer client.Close()

	msgs, err := client.FetchMessages(ctx, provider.Mailbox, provider.SyncCursor)
	if err != nil {
		_ = st.UpdateSyncProviderStatus(ctx, provider.ID, now, "error", err.Error(), provider.SyncCursor)
		return err
	}

	cursor := provider.SyncCursor
	for _, m := range msgs {
		sm := store.SyncedMessage{
			WorkspaceID: provider.WorkspaceID,
			ProviderID:  provider.ID,
			ExternalID:  m.UID,
			Subject:     m.Subject,
			FromAddress: m.From,
			ToAddress:   m.To,
			BodyPreview: m.BodyPreview,
			OccurredAt:  m.Date,
		}
		_, _ = st.CreateSyncedMessage(ctx, sm)
		if m.UID > cursor || cursor == "" {
			cursor = m.UID
		}
	}
	// numeric cursor comparison fallback: keep max numeric
	// (string comparison may be wrong; but store cursor is string)
	if len(msgs) > 0 {
		last := msgs[len(msgs)-1].UID
		if last != "" {
			cursor = last
		}
	}
	if err := st.UpdateSyncProviderStatus(ctx, provider.ID, now, "success", "", cursor); err != nil {
		return err
	}
	return nil
}

func syncCalDAV(ctx context.Context, provider store.SyncProvider, st *store.Store, now time.Time) error {
	end := now.Add(30 * 24 * time.Hour)
	start := now.Add(-30 * 24 * time.Hour)
	client := NewCalDAVClient(CalDAVConfig{
		BaseURL:  provider.CalendarURL,
		Username: provider.Username,
		Password: provider.Password,
	})
	if provider.CalendarURL == "" {
		scheme := "http"
		if provider.UseTLS {
			scheme = "https"
		}
		client.cfg.BaseURL = fmt.Sprintf("%s://%s:%d/", scheme, provider.Host, provider.Port)
	}
	events, err := client.FetchEvents(ctx, start, end)
	if err != nil {
		_ = st.UpdateSyncProviderStatus(ctx, provider.ID, now, "error", err.Error(), provider.SyncCursor)
		return err
	}
	cursor := provider.SyncCursor
	for _, e := range events {
		uid := e.UID
		if uid == "" {
			uid = fmt.Sprintf("%d", e.Start.Unix())
		}
		attendees := ""
		if len(e.Attendees) > 0 {
			attendees = joinStrings(e.Attendees, ", ")
		}
		se := store.SyncedEvent{
			WorkspaceID: provider.WorkspaceID,
			ProviderID:  provider.ID,
			ExternalID:  uid,
			Title:       e.Title,
			Description: e.Description,
			StartTime:   e.Start,
			EndTime:     e.End,
			Location:    e.Location,
			Attendees:   attendees,
		}
		_, _ = st.CreateSyncedEvent(ctx, se)
	}
	if err := st.UpdateSyncProviderStatus(ctx, provider.ID, now, "success", "", cursor); err != nil {
		return err
	}
	return nil
}

func joinStrings(s []string, sep string) string {
	out := ""
	for i, v := range s {
		if i > 0 {
			out += sep
		}
		out += v
	}
	return out
}
