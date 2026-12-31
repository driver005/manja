// Package webhooks is a built-in Manja extension that delivers outbound
// signed HTTP webhooks for workspace domain events.
package webhooks

import (
	"bytes"
	"context"
	"crypto/hmac"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"html/template"
	"io"
	"net"
	"net/http"
	"net/url"
	"regexp"
	"strings"
	"syscall"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

const (
	extensionID       = "webhooks"
	jobDeliver        = "deliver"
	secretKeyFormat   = "endpoint:%s:secret"
	secretBytes       = 32
	deliveryTimeout   = 10 * time.Second
	maxResponseBytes  = 64 << 10
	maxEndpointName   = 120
	deliveryHeaderFmt = "%d:%s"
)

var endpointIDPattern = regexp.MustCompile(`^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$`)

const migrationCreateEndpoints = `
CREATE TABLE webhook_endpoints (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL,
    name text NOT NULL,
    url text NOT NULL,
    event_pattern text NOT NULL DEFAULT '*',
    enabled boolean NOT NULL DEFAULT true,
    allow_local boolean NOT NULL DEFAULT false,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX webhook_endpoints_workspace_enabled_idx
    ON webhook_endpoints (workspace_id, enabled);
`

// Extension implements extension.Extension.
type Extension struct{}

// New returns the webhooks extension.
func New() extension.Extension { return Extension{} }

func (Extension) Descriptor() extension.Descriptor {
	return extension.Descriptor{
		ID:             extensionID,
		Name:           "Webhooks",
		Description:    "Delivers signed outbound HTTP webhooks for workspace events.",
		Version:        "1.0.0",
		DefaultEnabled: false,
	}
}

// deliverPayload is stored in the durable job queue and later expanded into the
// outbound JSON body.
type deliverPayload struct {
	EndpointID string         `json:"endpoint_id"`
	EventID    int64          `json:"event_id"`
	EventName  string         `json:"event_name"`
	EntityType string         `json:"entity_type"`
	EntityID   string         `json:"entity_id"`
	Payload    map[string]any `json:"payload"`
	OccurredAt time.Time      `json:"occurred_at"`
}

type deliveryBody struct {
	EventID     int64          `json:"event_id"`
	EventName   string         `json:"event_name"`
	WorkspaceID string         `json:"workspace_id"`
	EntityType  string         `json:"entity_type"`
	EntityID    string         `json:"entity_id"`
	Payload     map[string]any `json:"payload"`
	OccurredAt  time.Time      `json:"occurred_at"`
}

type service struct {
	repo    EndpointRepository
	jobs    extension.JobQueue
	secrets extension.SecretStore
	now     func() time.Time
}

func ipAllowed(ip net.IP, allowLocal bool) bool {
	if ip == nil || ip.IsUnspecified() || ip.IsMulticast() || ip.IsLinkLocalUnicast() ||
		ip.IsLinkLocalMulticast() || ip.IsInterfaceLocalMulticast() || ip.Equal(net.IPv4bcast) {
		return false
	}
	if (ip.IsLoopback() || ip.IsPrivate()) && !allowLocal {
		return false
	}
	return true
}

// newHTTPClient builds a client that re-checks the actual connection IP before
// dialing, closing DNS-rebinding gaps and ignoring proxy environment variables.
func newHTTPClient(allowLocal bool) *http.Client {
	dialer := &net.Dialer{
		Timeout: deliveryTimeout,
		Control: func(_, address string, _ syscall.RawConn) error {
			host, _, err := net.SplitHostPort(address)
			if err != nil {
				return fmt.Errorf("webhook target address is invalid")
			}
			if zone := strings.IndexByte(host, '%'); zone >= 0 {
				host = host[:zone]
			}
			if !ipAllowed(net.ParseIP(host), allowLocal) {
				return fmt.Errorf("webhook target resolved to a blocked address")
			}
			return nil
		},
	}
	transport := &http.Transport{
		Proxy:                 nil,
		DialContext:           dialer.DialContext,
		ForceAttemptHTTP2:     true,
		MaxIdleConns:          10,
		IdleConnTimeout:       30 * time.Second,
		TLSHandshakeTimeout:   deliveryTimeout,
		ResponseHeaderTimeout: deliveryTimeout,
	}
	return &http.Client{
		Timeout:   deliveryTimeout,
		Transport: transport,
		CheckRedirect: func(req *http.Request, via []*http.Request) error {
			return http.ErrUseLastResponse
		},
	}
}

func newService(deps extension.Deps, repo EndpointRepository) *service {
	now := deps.Now
	if now == nil {
		now = time.Now
	}
	return &service{
		repo:    repo,
		jobs:    deps.Jobs,
		secrets: deps.Secrets,
		now:     now,
	}
}

func (Extension) Register(reg *extension.Registrar, deps extension.Deps) error {
	if deps.Storage == nil {
		return errors.New("webhooks requires extension storage")
	}
	if deps.Jobs == nil {
		return errors.New("webhooks requires the job queue")
	}
	svc := newService(deps, sqlRepository{storage: deps.Storage})
	if err := reg.AddMigration("create_webhook_endpoints", migrationCreateEndpoints); err != nil {
		return err
	}
	if err := reg.AddNavItem(extension.NavItem{
		ID:    "webhooks",
		Label: "Webhooks",
		Href:  "/ext/webhooks",
		Icon:  "external-link",
	}); err != nil {
		return err
	}
	routes := []struct {
		method  string
		path    string
		handler http.HandlerFunc
	}{
		{http.MethodGet, "/", svc.handleList},
		{http.MethodPost, "/", svc.handleCreate},
		{http.MethodPost, "/{id}/toggle", svc.handleToggle},
		{http.MethodPost, "/{id}/delete", svc.handleDelete},
	}
	for _, route := range routes {
		if err := reg.AddRoute(extension.Route{
			Method:  route.method,
			Path:    route.path,
			Handler: route.handler,
		}); err != nil {
			return err
		}
	}
	if err := reg.HandleEvent("*", svc.handleEvent); err != nil {
		return err
	}
	if err := reg.AddJob(jobDeliver, svc.handleDeliver); err != nil {
		return err
	}
	return nil
}

func secretKey(endpointID string) string {
	return fmt.Sprintf(secretKeyFormat, endpointID)
}

func validEndpointID(id string) bool {
	return endpointIDPattern.MatchString(id)
}

// handleEvent fans an outbox event out into one idempotent delivery job per
// matching enabled endpoint. Enqueue errors are returned so the outbox retries.
func (s *service) handleEvent(ctx context.Context, event extension.Event) error {
	if s.jobs == nil {
		return errors.New("webhook job queue is unavailable")
	}
	endpoints, err := s.repo.ListEnabledEndpoints(ctx, event.WorkspaceID)
	if err != nil {
		return err
	}
	for _, endpoint := range endpoints {
		if !matchesEventPattern(endpoint.EventPattern, event.Name) {
			continue
		}
		payload := deliverPayload{
			EndpointID: endpoint.ID,
			EventID:    event.ID,
			EventName:  event.Name,
			EntityType: event.EntityType,
			EntityID:   event.EntityID,
			Payload:    event.Payload,
			OccurredAt: event.OccurredAt,
		}
		request := extension.JobRequest{
			WorkspaceID:    event.WorkspaceID,
			ExtensionID:    extensionID,
			Name:           jobDeliver,
			Payload:        payload,
			IdempotencyKey: fmt.Sprintf("webhook:%s:%d", endpoint.ID, event.ID),
		}
		if err := s.jobs.Enqueue(ctx, request); err != nil {
			return fmt.Errorf("enqueue webhook delivery for endpoint %s: %w", endpoint.ID, err)
		}
	}
	return nil
}

func encodeDeliveryBody(workspaceID string, payload deliverPayload) ([]byte, error) {
	data := payload.Payload
	if data == nil {
		data = map[string]any{}
	}
	return json.Marshal(deliveryBody{
		EventID:     payload.EventID,
		EventName:   payload.EventName,
		WorkspaceID: workspaceID,
		EntityType:  payload.EntityType,
		EntityID:    payload.EntityID,
		Payload:     data,
		OccurredAt:  payload.OccurredAt,
	})
}

func signBody(secret, body []byte) string {
	mac := hmac.New(sha256.New, secret)
	_, _ = mac.Write(body)
	return "sha256=" + hex.EncodeToString(mac.Sum(nil))
}

// handleDeliver sends one signed webhook delivery. Non-2xx responses return an
// error so the host retries with backoff.
func (s *service) handleDeliver(ctx context.Context, job extension.Job) error {
	var payload deliverPayload
	if err := json.Unmarshal(job.Payload, &payload); err != nil {
		return fmt.Errorf("decode webhook delivery payload: %w", err)
	}
	if payload.EndpointID == "" {
		return errors.New("webhook delivery payload is missing endpoint_id")
	}
	if job.WorkspaceID == "" {
		return errors.New("webhook delivery job is missing workspace_id")
	}
	endpoint, found, err := s.repo.GetEndpoint(ctx, job.WorkspaceID, payload.EndpointID)
	if err != nil {
		return err
	}
	if !found || !endpoint.Enabled {
		return nil
	}
	if s.secrets == nil {
		return errors.New("webhook signing secret storage is unavailable; set MANJA_SECRET_KEY")
	}
	secret, found, err := s.secrets.GetSecret(ctx, job.WorkspaceID, extensionID, secretKey(endpoint.ID))
	if err != nil {
		return fmt.Errorf("load webhook signing secret: %w", err)
	}
	if !found {
		return fmt.Errorf("webhook signing secret is missing for endpoint %s", endpoint.ID)
	}
	body, err := encodeDeliveryBody(job.WorkspaceID, payload)
	if err != nil {
		return fmt.Errorf("encode webhook delivery body: %w", err)
	}
	request, err := http.NewRequestWithContext(ctx, http.MethodPost, endpoint.URL, bytes.NewReader(body))
	if err != nil {
		return fmt.Errorf("build webhook request: %w", err)
	}
	request.Header.Set("Content-Type", "application/json")
	request.Header.Set("User-Agent", "manja-webhooks/1.0")
	request.Header.Set("X-Manja-Event", payload.EventName)
	request.Header.Set("X-Manja-Delivery", fmt.Sprintf(deliveryHeaderFmt, payload.EventID, endpoint.ID))
	request.Header.Set("X-Manja-Signature", signBody(secret, body))

	if err := ValidateURL(endpoint.URL, endpoint.AllowLocal); err != nil {
		return fmt.Errorf("webhook endpoint %s has an unsafe target: %w", endpoint.ID, err)
	}
	client := newHTTPClient(endpoint.AllowLocal)
	response, err := client.Do(request)
	if err != nil {
		return fmt.Errorf("deliver webhook to endpoint %s: %w", endpoint.ID, err)
	}
	defer response.Body.Close()
	_, _ = io.Copy(io.Discard, io.LimitReader(response.Body, maxResponseBytes))
	if response.StatusCode < 200 || response.StatusCode >= 300 {
		return fmt.Errorf("webhook endpoint %s returned HTTP %d", endpoint.ID, response.StatusCode)
	}
	return nil
}

type formValues struct {
	Name         string
	URL          string
	EventPattern string
	AllowLocal   bool
}

type pageData struct {
	CSRF          string
	Flash         string
	Error         string
	CreatedSecret string
	Form          formValues
	Endpoints     []endpointView
}

type endpointView struct {
	ID           string
	Name         string
	URL          string
	EventPattern string
	Enabled      bool
	CreatedAt    string
}

func requestInfo(r *http.Request) (extension.RequestInfo, bool) {
	info, ok := extension.RequestInfoFromContext(r.Context())
	if !ok || strings.TrimSpace(info.WorkspaceID) == "" {
		return extension.RequestInfo{}, false
	}
	return info, true
}

func (s *service) endpointViews(ctx context.Context, workspaceID string) ([]endpointView, error) {
	endpoints, err := s.repo.ListEndpoints(ctx, workspaceID)
	if err != nil {
		return nil, err
	}
	views := make([]endpointView, 0, len(endpoints))
	for _, endpoint := range endpoints {
		created := ""
		if !endpoint.CreatedAt.IsZero() {
			created = endpoint.CreatedAt.UTC().Format("2006-01-02 15:04 UTC")
		}
		views = append(views, endpointView{
			ID:           endpoint.ID,
			Name:         endpoint.Name,
			URL:          endpoint.URL,
			EventPattern: endpoint.EventPattern,
			Enabled:      endpoint.Enabled,
			CreatedAt:    created,
		})
	}
	return views, nil
}

func (s *service) renderPage(w http.ResponseWriter, r *http.Request, info extension.RequestInfo, data pageData) {
	data.CSRF = info.CSRFToken
	if data.Form.EventPattern == "" {
		data.Form.EventPattern = "*"
	}
	views, err := s.endpointViews(r.Context(), info.WorkspaceID)
	if err != nil {
		http.Error(w, "Could not load webhooks.", http.StatusInternalServerError)
		return
	}
	data.Endpoints = views
	var buf bytes.Buffer
	if err := pageTemplate.Execute(&buf, data); err != nil {
		http.Error(w, "Could not render webhooks page.", http.StatusInternalServerError)
		return
	}
	err = extension.RenderPage(w, r, extension.Page{
		Title:    "Webhooks",
		Subtitle: "Send signed event deliveries to external URLs.",
		Active:   "webhooks",
		Body:     template.HTML(buf.String()),
	})
	if err != nil {
		http.Error(w, "Could not render webhooks page.", http.StatusInternalServerError)
	}
}

func redirectFlash(w http.ResponseWriter, r *http.Request, message string) {
	target := "/ext/webhooks"
	if message != "" {
		target += "?flash=" + url.QueryEscape(message)
	}
	http.Redirect(w, r, target, http.StatusSeeOther)
}

func (s *service) handleList(w http.ResponseWriter, r *http.Request) {
	info, ok := requestInfo(r)
	if !ok {
		http.Error(w, "Workspace context unavailable.", http.StatusForbidden)
		return
	}
	s.renderPage(w, r, info, pageData{
		Flash: r.URL.Query().Get("flash"),
		Form:  formValues{EventPattern: "*"},
	})
}

func (s *service) handleCreate(w http.ResponseWriter, r *http.Request) {
	info, ok := requestInfo(r)
	if !ok {
		http.Error(w, "Workspace context unavailable.", http.StatusForbidden)
		return
	}
	if err := r.ParseForm(); err != nil {
		http.Error(w, "Invalid form submission.", http.StatusBadRequest)
		return
	}
	form := formValues{
		Name:         strings.TrimSpace(r.PostFormValue("name")),
		URL:          strings.TrimSpace(r.PostFormValue("url")),
		EventPattern: strings.TrimSpace(r.PostFormValue("event_pattern")),
		AllowLocal:   r.PostFormValue("allow_local") != "",
	}
	if form.EventPattern == "" {
		form.EventPattern = "*"
	}

	fail := func(message string) {
		s.renderPage(w, r, info, pageData{Error: message, Form: form})
	}
	if form.Name == "" {
		fail("Name is required.")
		return
	}
	if len(form.Name) > maxEndpointName {
		fail(fmt.Sprintf("Name must be at most %d characters.", maxEndpointName))
		return
	}
	if err := ValidateURL(form.URL, form.AllowLocal); err != nil {
		fail(err.Error())
		return
	}
	pattern, err := ValidateEventPattern(form.EventPattern)
	if err != nil {
		fail(err.Error())
		return
	}
	form.EventPattern = pattern

	if s.secrets == nil {
		fail("Could not store signing secret: secret storage is unavailable; configure MANJA_SECRET_KEY to enable encrypted secret storage.")
		return
	}
	rawSecret := make([]byte, secretBytes)
	if _, err := rand.Read(rawSecret); err != nil {
		fail("Could not generate a signing secret.")
		return
	}
	secret := base64.RawURLEncoding.EncodeToString(rawSecret)

	endpoint, err := s.repo.CreateEndpoint(r.Context(), info.WorkspaceID, form.Name, form.URL, pattern, form.AllowLocal)
	if err != nil {
		fail("Could not create endpoint.")
		return
	}
	if err := s.secrets.PutSecret(r.Context(), info.WorkspaceID, extensionID, secretKey(endpoint.ID), []byte(secret)); err != nil {
		_, _ = s.repo.DeleteEndpoint(r.Context(), info.WorkspaceID, endpoint.ID)
		fail(fmt.Sprintf("Could not store signing secret: %v (configure MANJA_SECRET_KEY to enable encrypted secret storage).", err))
		return
	}
	s.renderPage(w, r, info, pageData{
		Flash:         "Endpoint created.",
		CreatedSecret: secret,
		Form:          formValues{EventPattern: "*"},
	})
}

func (s *service) handleToggle(w http.ResponseWriter, r *http.Request) {
	info, ok := requestInfo(r)
	if !ok {
		http.Error(w, "Workspace context unavailable.", http.StatusForbidden)
		return
	}
	id := r.PathValue("id")
	if !validEndpointID(id) {
		redirectFlash(w, r, "Endpoint not found.")
		return
	}
	enabled, found, err := s.repo.ToggleEndpoint(r.Context(), info.WorkspaceID, id)
	if err != nil {
		redirectFlash(w, r, "Could not update endpoint.")
		return
	}
	if !found {
		redirectFlash(w, r, "Endpoint not found.")
		return
	}
	if enabled {
		redirectFlash(w, r, "Endpoint enabled.")
	} else {
		redirectFlash(w, r, "Endpoint disabled.")
	}
}

func (s *service) handleDelete(w http.ResponseWriter, r *http.Request) {
	info, ok := requestInfo(r)
	if !ok {
		http.Error(w, "Workspace context unavailable.", http.StatusForbidden)
		return
	}
	id := r.PathValue("id")
	if !validEndpointID(id) {
		redirectFlash(w, r, "Endpoint not found.")
		return
	}
	found, err := s.repo.DeleteEndpoint(r.Context(), info.WorkspaceID, id)
	if err != nil {
		redirectFlash(w, r, "Could not delete endpoint.")
		return
	}
	if !found {
		redirectFlash(w, r, "Endpoint not found.")
		return
	}
	if s.secrets != nil {
		if err := s.secrets.DeleteSecret(r.Context(), info.WorkspaceID, extensionID, secretKey(id)); err != nil {
			redirectFlash(w, r, "Endpoint deleted, but its signing secret could not be removed: "+err.Error())
			return
		}
	}
	redirectFlash(w, r, "Endpoint deleted.")
}
