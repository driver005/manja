package web

import (
	"time"

	"github.com/driver005/manja/internal/store"
)

// buildCalendarMonth lays out a Monday-first month grid and groups opportunities
// by their close date. Opportunities without a close date are returned separately.
func buildCalendarMonth(month time.Time, opportunities []store.Opportunity, now time.Time) CalendarView {
	month = time.Date(month.Year(), month.Month(), 1, 0, 0, 0, 0, time.Local)
	nowDate := time.Date(now.Year(), now.Month(), now.Day(), 0, 0, 0, 0, time.Local)
	start := time.Date(now.Year(), now.Month(), now.Day(), 0, 0, 0, 0, time.Local)

	byDate := make(map[string][]store.Opportunity)
	undated := make([]store.Opportunity, 0)
	for _, opportunity := range opportunities {
		if opportunity.CloseDate == nil {
			undated = append(undated, opportunity)
			continue
		}
		key := opportunity.CloseDate.Format("2006-01-02")
		byDate[key] = append(byDate[key], opportunity)
	}

	first := time.Date(month.Year(), month.Month(), 1, 0, 0, 0, 0, month.Location())
	daysInMonth := first.AddDate(0, 1, -1).Day()
	offset := (int(first.Weekday()) + 6) % 7 // Monday = 0
	cellCount := ((offset + daysInMonth + 6) / 7) * 7
	gridStart := first.AddDate(0, 0, -offset)

	weeks := make([][]CalendarDay, 0, cellCount/7)
	day := gridStart
	for weekIndex := 0; weekIndex < cellCount/7; weekIndex++ {
		week := make([]CalendarDay, 0, 7)
		for weekday := 0; weekday < 7; weekday++ {
			cell := CalendarDay{
				Date:          day,
				Day:           day.Day(),
				InMonth:       day.Month() == month.Month() && day.Year() == month.Year(),
				IsToday:       day.Equal(start),
				Opportunities: byDate[day.Format("2006-01-02")],
			}
			week = append(week, cell)
			day = day.AddDate(0, 0, 1)
		}
		weeks = append(weeks, week)
	}
	if weeks == nil {
		weeks = [][]CalendarDay{}
	}

	return CalendarView{
		Weeks:        weeks,
		MonthLabel:   month.Format("January 2006"),
		PrevMonth:    month.AddDate(0, -1, 0).Format("2006-01"),
		NextMonth:    month.AddDate(0, 1, 0).Format("2006-01"),
		CurrentMonth: nowDate.Format("2006-01"),
		Undated:      undated,
	}
}
