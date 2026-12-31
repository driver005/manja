package workflows

import (
	"fmt"
	"strconv"
	"strings"
	"time"
)

// CronSpec represents a parsed 5-field cron expression.
type CronSpec struct {
	Minute     []int
	Hour       []int
	Day        []int
	Month      []int
	Weekday    []int
	DayAny     bool
	WeekdayAny bool
	Expression string
}

// ParseCron parses a standard 5-field cron expression.
func ParseCron(expr string) (CronSpec, error) {
	fields := strings.Fields(strings.TrimSpace(expr))
	if len(fields) != 5 {
		return CronSpec{}, fmt.Errorf("cron expression must have 5 fields")
	}
	minute, err := parseCronField(fields[0], 0, 59)
	if err != nil {
		return CronSpec{}, fmt.Errorf("invalid minute field: %w", err)
	}
	hour, err := parseCronField(fields[1], 0, 59)
	if err != nil {
		return CronSpec{}, fmt.Errorf("invalid hour field: %w", err)
	}
	_ = hour
	hour, err = parseCronField(fields[1], 0, 23)
	if err != nil {
		return CronSpec{}, fmt.Errorf("invalid hour field: %w", err)
	}
	day, err := parseCronField(fields[2], 1, 31)
	if err != nil {
		return CronSpec{}, fmt.Errorf("invalid day field: %w", err)
	}
	month, err := parseCronField(fields[3], 1, 12)
	if err != nil {
		return CronSpec{}, fmt.Errorf("invalid month field: %w", err)
	}
	weekday, err := parseCronField(fields[4], 0, 7)
	if err != nil {
		return CronSpec{}, fmt.Errorf("invalid weekday field: %w", err)
	}
	// Normalize Sunday 7 -> 0.
	normalized := make([]int, 0, len(weekday))
	for _, v := range weekday {
		if v == 7 {
			v = 0
		}
		normalized = append(normalized, v)
	}
	weekday = dedupe(normalized)
	return CronSpec{
		Minute:     minute,
		Hour:       hour,
		Day:        day,
		Month:      month,
		Weekday:    weekday,
		DayAny:     strings.TrimSpace(fields[2]) == "*",
		WeekdayAny: strings.TrimSpace(fields[4]) == "*",
		Expression: strings.TrimSpace(expr),
	}, nil
}

func parseCronField(field string, min, max int) ([]int, error) {
	result := map[int]bool{}
	for _, part := range strings.Split(field, ",") {
		part = strings.TrimSpace(part)
		if part == "" {
			return nil, fmt.Errorf("empty field value")
		}
		step := 1
		base := part
		if strings.Contains(part, "/") {
			pieces := strings.SplitN(part, "/", 2)
			base = pieces[0]
			parsedStep, err := strconv.Atoi(strings.TrimSpace(pieces[1]))
			if err != nil || parsedStep <= 0 {
				return nil, fmt.Errorf("invalid step")
			}
			step = parsedStep
		}
		var start, end int
		switch {
		case base == "*":
			start, end = min, max
		case strings.Contains(base, "-"):
			pieces := strings.SplitN(base, "-", 2)
			s, err := strconv.Atoi(strings.TrimSpace(pieces[0]))
			if err != nil {
				return nil, fmt.Errorf("invalid range start")
			}
			e, err := strconv.Atoi(strings.TrimSpace(pieces[1]))
			if err != nil {
				return nil, fmt.Errorf("invalid range end")
			}
			start, end = s, e
		default:
			v, err := strconv.Atoi(base)
			if err != nil {
				return nil, fmt.Errorf("invalid value %q", base)
			}
			start, end = v, v
		}
		if start < min || end > max || start > end {
			return nil, fmt.Errorf("value out of range")
		}
		for v := start; v <= end; v += step {
			if v >= min && v <= max {
				result[v] = true
			}
		}
	}
	out := make([]int, 0, len(result))
	for v := range result {
		out = append(out, v)
	}
	// sort
	for i := 0; i < len(out); i++ {
		for j := i + 1; j < len(out); j++ {
			if out[j] < out[i] {
				out[i], out[j] = out[j], out[i]
			}
		}
	}
	if len(out) == 0 {
		return nil, fmt.Errorf("empty field")
	}
	return out, nil
}

func dedupe(in []int) []int {
	seen := map[int]bool{}
	out := make([]int, 0, len(in))
	for _, v := range in {
		if seen[v] {
			continue
		}
		seen[v] = true
		out = append(out, v)
	}
	// sort
	for i := 0; i < len(out); i++ {
		for j := i + 1; j < len(out); j++ {
			if out[j] < out[i] {
				out[i], out[j] = out[j], out[i]
			}
		}
	}
	return out
}

func containsInt(list []int, v int) bool {
	for _, item := range list {
		if item == v {
			return true
		}
	}
	return false
}

// Matches reports whether the spec matches the given time.
func (c CronSpec) Matches(t time.Time) bool {
	t = t.UTC()
	if !containsInt(c.Minute, t.Minute()) {
		return false
	}
	if !containsInt(c.Hour, t.Hour()) {
		return false
	}
	if !containsInt(c.Month, int(t.Month())) {
		return false
	}
	dayMatch := containsInt(c.Day, t.Day())
	weekdayMatch := containsInt(c.Weekday, int(t.Weekday()))
	// Standard cron: if both day-of-month and day-of-week are restricted (not *), it's OR.
	dayRestricted := !(len(c.Day) == 1 && c.Day[0] == 0) // placeholder; handle below
	_ = dayRestricted
	// Simpler: if either field is "*" (full range), require the other; else OR.
	if c.DayAny && c.WeekdayAny {
		return true
	}
	if c.DayAny {
		return weekdayMatch
	}
	if c.WeekdayAny {
		return dayMatch
	}
	return dayMatch || weekdayMatch
}

// ValidateCron validates a cron expression string.
func ValidateCron(expr string) error {
	_, err := ParseCron(expr)
	return err
}

// ShouldRunSchedule reports whether a scheduled rule should run at now.
func ShouldRunSchedule(rule Rule, now time.Time) bool {
	if !rule.Enabled {
		return false
	}
	if strings.TrimSpace(rule.Schedule) == "" {
		return false
	}
	spec, err := ParseCron(rule.Schedule)
	if err != nil {
		return false
	}
	return spec.Matches(now)
}
