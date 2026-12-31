package webhooks

import (
	"errors"
	"fmt"
	"net"
	"net/url"
	"regexp"
	"strings"
)

const maxURLLength = 2048

var eventNamePattern = regexp.MustCompile(`^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]+)+$`)

// ValidateURL accepts absolute http/https URLs without userinfo, and blocks
// link-local/metadata targets. Loopback and private network targets are only
// allowed when allowLocal is true.
func ValidateURL(raw string, allowLocal bool) error {
	raw = strings.TrimSpace(raw)
	if raw == "" {
		return errors.New("URL is required")
	}
	if len(raw) > maxURLLength {
		return fmt.Errorf("URL must be at most %d characters", maxURLLength)
	}
	if strings.ContainsAny(raw, "\r\n\t") {
		return errors.New("URL contains invalid whitespace")
	}
	parsed, err := url.Parse(raw)
	if err != nil {
		return errors.New("URL is not valid")
	}
	scheme := strings.ToLower(parsed.Scheme)
	if scheme != "http" && scheme != "https" {
		return errors.New("URL must use http or https")
	}
	if parsed.Host == "" || parsed.Hostname() == "" {
		return errors.New("URL must include a host")
	}
	if parsed.User != nil {
		return errors.New("URL must not include user information")
	}
	host := strings.ToLower(parsed.Hostname())
	host = strings.TrimSuffix(host, ".")
	if host == "" {
		return errors.New("URL must include a host")
	}

	// Strip an IPv6 zone identifier before parsing the literal address.
	ipHost := host
	if index := strings.IndexByte(ipHost, '%'); index >= 0 {
		ipHost = ipHost[:index]
	}
	if ip := net.ParseIP(ipHost); ip != nil {
		if ip.IsUnspecified() || ip.IsMulticast() || ip.IsLinkLocalUnicast() || ip.IsLinkLocalMulticast() || ip.IsInterfaceLocalMulticast() || ip.Equal(net.IPv4bcast) {
			return errors.New("URL host is not allowed")
		}
		if (ip.IsLoopback() || ip.IsPrivate()) && !allowLocal {
			return errors.New("URL points to a local or private network address; select \"Allow local development targets\" to permit it")
		}
		return nil
	}

	if host == "metadata.google.internal" || strings.HasSuffix(host, ".metadata.google.internal") {
		return errors.New("URL host is not allowed")
	}
	if host == "localhost" || strings.HasSuffix(host, ".localhost") {
		if !allowLocal {
			return errors.New("URL points to localhost; select \"Allow local development targets\" to permit it")
		}
		return nil
	}
	// Reject numeric-only host forms (for example decimal or hex encoded IPs)
	// that some resolvers treat as loopback.
	if isNumericHost(host) {
		return errors.New("URL host is not allowed")
	}
	return nil
}

func isNumericHost(host string) bool {
	if host == "" {
		return false
	}
	parts := strings.Split(host, ".")
	allDecimal := true
	for _, part := range parts {
		if part == "" {
			allDecimal = false
			break
		}
		for _, r := range part {
			if r < '0' || r > '9' {
				allDecimal = false
				break
			}
		}
		if !allDecimal {
			break
		}
	}
	if allDecimal {
		return true
	}
	if len(parts) == 1 {
		suspicious := true
		for _, r := range parts[0] {
			if (r < '0' || r > '9') && (r < 'a' || r > 'f') && (r < 'A' || r > 'F') && r != 'x' && r != 'X' {
				suspicious = false
				break
			}
		}
		if suspicious {
			return true
		}
	}
	return false
}

// ValidateEventPattern validates "*" or comma-separated exact event names and
// returns the normalized pattern.
func ValidateEventPattern(pattern string) (string, error) {
	pattern = strings.TrimSpace(pattern)
	if pattern == "" {
		return "", errors.New("event pattern is required")
	}
	seen := map[string]bool{}
	tokens := make([]string, 0, 4)
	wildcard := false
	for _, part := range strings.Split(pattern, ",") {
		token := strings.TrimSpace(part)
		if token == "" {
			continue
		}
		if token == "*" {
			wildcard = true
			if !seen[token] {
				seen[token] = true
				tokens = append(tokens, token)
			}
			continue
		}
		if !eventNamePattern.MatchString(token) {
			return "", fmt.Errorf("invalid event name %q; use * or names like opportunity.stage_changed", token)
		}
		if !seen[token] {
			seen[token] = true
			tokens = append(tokens, token)
		}
	}
	if len(tokens) == 0 {
		return "", errors.New("event pattern is required")
	}
	if wildcard && len(tokens) > 1 {
		return "", errors.New("event pattern * cannot be combined with other event names")
	}
	return strings.Join(tokens, ","), nil
}

// matchesEventPattern reports whether pattern subscribes to eventName.
func matchesEventPattern(pattern, eventName string) bool {
	for _, part := range strings.Split(pattern, ",") {
		token := strings.TrimSpace(part)
		if token == "" {
			continue
		}
		if token == "*" || token == eventName {
			return true
		}
	}
	return false
}
