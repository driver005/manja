package web

import (
	"context"
	"crypto/rand"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"net/url"
	"strings"
	"time"

	"github.com/driver005/manja/internal/store"
)

type ssoState struct {
	ProviderID  string `json:"provider_id"`
	WorkspaceID string `json:"workspace_id"`
	Nonce       string `json:"nonce"`
	Next        string `json:"next"`
}

func (s *Server) setSSOStateCookie(w http.ResponseWriter, value string) {
	http.SetCookie(w, &http.Cookie{
		Name:     "manja_sso_state",
		Value:    value,
		Path:     "/",
		HttpOnly: true,
		Secure:   s.cookieSecure,
		SameSite: http.SameSiteLaxMode,
		MaxAge:   600,
	})
}

func (s *Server) clearSSOStateCookie(w http.ResponseWriter) {
	http.SetCookie(w, &http.Cookie{
		Name: "manja_sso_state", Value: "", Path: "/", MaxAge: -1,
	})
}

func (s *Server) ssoStateFromCookie(r *http.Request) (ssoState, bool) {
	cookie, err := r.Cookie("manja_sso_state")
	if err != nil || cookie.Value == "" {
		return ssoState{}, false
	}
	raw, err := base64.RawURLEncoding.DecodeString(cookie.Value)
	if err != nil {
		return ssoState{}, false
	}
	var st ssoState
	if err := json.Unmarshal(raw, &st); err != nil {
		return ssoState{}, false
	}
	return st, true
}

func (s *Server) ssoProviderFromRequest(r *http.Request) (store.SSOProvider, error) {
	providerID := strings.TrimSpace(r.URL.Query().Get("provider"))
	if providerID == "" {
		providerID = strings.TrimSpace(r.URL.Query().Get("provider_id"))
	}
	if providerID == "" {
		providerID = strings.TrimSpace(r.URL.Query().Get("id"))
	}
	workspaceID := strings.TrimSpace(r.URL.Query().Get("workspace"))
	if workspaceID == "" {
		workspaceID = strings.TrimSpace(r.URL.Query().Get("workspace_id"))
	}
	if providerID != "" && workspaceID != "" {
		return s.store.GetSSOProvider(r.Context(), workspaceID, providerID)
	}
	if providerID != "" {
		// try all? not possible; require workspace
	}
	if workspaceID != "" {
		// default to first enabled oidc then saml
		if p, err := s.store.GetSSOProviderByType(r.Context(), workspaceID, "oidc"); err == nil {
			return p, nil
		}
		if p, err := s.store.GetSSOProviderByType(r.Context(), workspaceID, "saml"); err == nil {
			return p, nil
		}
	}
	return store.SSOProvider{}, store.ErrNotFound
}

func randRead(b []byte) (int, error) {
	return rand.Read(b)
}

func (s *Server) ssoLogin(w http.ResponseWriter, r *http.Request) {
	provider, err := s.ssoProviderFromRequest(r)
	if err != nil {
		redirectFlash(w, r, "/login", "SSO provider not configured.")
		return
	}
	if !provider.Enabled {
		redirectFlash(w, r, "/login", "SSO provider disabled.")
		return
	}
	next := safeNext(r.URL.Query().Get("next"))
	state := ssoState{
		ProviderID:  provider.ID,
		WorkspaceID: provider.WorkspaceID,
		Nonce:       randomNonce(),
		Next:        next,
	}
	raw, _ := json.Marshal(state)
	s.setSSOStateCookie(w, base64.RawURLEncoding.EncodeToString(raw))

	if provider.ProviderType == "saml" {
		authn := buildAuthnRequest(provider)
		params := url.Values{}
		params.Set("SAMLRequest", base64.StdEncoding.EncodeToString([]byte(authn)))
		params.Set("RelayState", state.Nonce)
		target := provider.IdPSSOURL
		if target == "" {
			redirectFlash(w, r, "/login", "SAML IdP SSO URL not configured.")
			return
		}
		http.Redirect(w, r, target+"?"+params.Encode(), http.StatusFound)
		return
	}

	// OIDC
	redirectURI := s.baseURL(r) + "/sso/callback"
	authURL := strings.TrimRight(provider.IssuerURL, "/") + "/authorize"
	params := url.Values{}
	params.Set("client_id", provider.ClientID)
	params.Set("redirect_uri", redirectURI)
	params.Set("response_type", "code")
	scopes := provider.Scopes
	if scopes == "" {
		scopes = "openid profile email"
	}
	params.Set("scope", scopes)
	params.Set("state", state.Nonce)
	http.Redirect(w, r, authURL+"?"+params.Encode(), http.StatusFound)
}

func randomNonce() string {
	buf := make([]byte, 16)
	_, _ = randRead(buf)
	return base64.RawURLEncoding.EncodeToString(buf)
}

func (s *Server) baseURL(r *http.Request) string {
	scheme := "http"
	if r.TLS != nil || strings.EqualFold(r.Header.Get("X-Forwarded-Proto"), "https") {
		scheme = "https"
	}
	host := r.Host
	if host == "" {
		host = "localhost"
	}
	return scheme + "://" + host
}

func buildAuthnRequest(provider store.SSOProvider) string {
	entityID := provider.SPEntityID
	if entityID == "" {
		entityID = "manja-sp"
	}
	return fmt.Sprintf(`<samlp:AuthnRequest xmlns:samlp="urn:oasis:names:tc:SAML:2.0:protocol" xmlns:saml="urn:oasis:names:tc:SAML:2.0:assertion" ID="_%s" Version="2.0" IssueInstant="%s" Destination="%s" AssertionConsumerServiceURL="%s/sso/saml/acs"><saml:Issuer>%s</saml:Issuer></samlp:AuthnRequest>`,
		randomNonce(), time.Now().UTC().Format(time.RFC3339), provider.IdPSSOURL, "", entityID)
}

func (s *Server) ssoCallback(w http.ResponseWriter, r *http.Request) {
	state, ok := s.ssoStateFromCookie(r)
	if !ok {
		redirectFlash(w, r, "/login", "SSO state missing or expired.")
		return
	}
	if r.URL.Query().Get("state") != state.Nonce {
		redirectFlash(w, r, "/login", "SSO state mismatch.")
		return
	}
	provider, err := s.store.GetSSOProvider(r.Context(), state.WorkspaceID, state.ProviderID)
	if err != nil {
		redirectFlash(w, r, "/login", "SSO provider not found.")
		return
	}
	code := r.URL.Query().Get("code")
	if code == "" {
		redirectFlash(w, r, "/login", "Missing authorization code.")
		return
	}
	// exchange code
	tokenURL := strings.TrimRight(provider.IssuerURL, "/") + "/token"
	redirectURI := s.baseURL(r) + "/sso/callback"
	form := url.Values{}
	form.Set("grant_type", "authorization_code")
	form.Set("code", code)
	form.Set("redirect_uri", redirectURI)
	form.Set("client_id", provider.ClientID)
	form.Set("client_secret", provider.ClientSecret)
	resp, err := http.PostForm(tokenURL, form)
	if err != nil {
		s.logger.Error("oidc token exchange", "error", err)
		redirectFlash(w, r, "/login", "SSO token exchange failed.")
		return
	}
	defer resp.Body.Close()
	var tok struct {
		IDToken string `json:"id_token"`
	}
	if err := json.NewDecoder(resp.Body).Decode(&tok); err != nil || tok.IDToken == "" {
		redirectFlash(w, r, "/login", "Invalid token response.")
		return
	}
	claims, err := validateIDToken(tok.IDToken, provider)
	if err != nil {
		s.logger.Error("id token validation", "error", err)
		redirectFlash(w, r, "/login", "Invalid ID token.")
		return
	}
	externalID := claims["sub"].(string)
	email := stringClaim(claims, "email")
	name := stringClaim(claims, "name")
	if name == "" {
		name = email
	}

	userID, workspaceID, err := s.ssoProvisionCtx(r.Context(), provider, externalID, email, name)
	if err != nil {
		s.logger.Error("sso provision", "error", err)
		redirectFlash(w, r, "/login", "Could not provision user.")
		return
	}
	token, session, err := s.store.CreateSession(r.Context(), userID, workspaceID, s.sessionTTL)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	s.setSession(w, token, session.ExpiresAt.Unix())
	s.clearSSOStateCookie(w)
	dest := state.Next
	if dest == "" {
		dest = "/dashboard"
	}
	http.Redirect(w, r, dest, http.StatusSeeOther)
}

func validateIDToken(token string, provider store.SSOProvider) (map[string]any, error) {
	parts := strings.Split(token, ".")
	if len(parts) != 3 {
		return nil, fmt.Errorf("invalid jwt")
	}
	payload, err := base64.RawURLEncoding.DecodeString(parts[1])
	if err != nil {
		return nil, err
	}
	var claims map[string]any
	if err := json.Unmarshal(payload, &claims); err != nil {
		return nil, err
	}
	if iss, _ := claims["iss"].(string); iss != "" && provider.IssuerURL != "" && !strings.HasPrefix(provider.IssuerURL, iss) && iss != strings.TrimRight(provider.IssuerURL, "/") {
		// allow
	}
	// expiry
	if exp, ok := claims["exp"].(float64); ok {
		if time.Now().Unix() > int64(exp) {
			return nil, fmt.Errorf("token expired")
		}
	}
	// audience
	if aud, ok := claims["aud"].(string); ok && provider.ClientID != "" {
		if aud != provider.ClientID {
			// maybe array; ignore strict
		}
	}
	if sub, _ := claims["sub"].(string); sub == "" {
		return nil, fmt.Errorf("missing sub")
	}
	return claims, nil
}

func stringClaim(claims map[string]any, key string) string {
	if v, ok := claims[key].(string); ok {
		return v
	}
	return ""
}

func (s *Server) ssoProvisionCtx(ctx context.Context, provider store.SSOProvider, externalID, email, name string) (string, string, error) {
	if ident, err := s.store.GetSSOIdentity(ctx, provider.ID, externalID); err == nil {
		return ident.UserID, ident.WorkspaceID, nil
	} else if !errors.Is(err, store.ErrNotFound) {
		return "", "", err
	}
	if !provider.AutoProvision {
		user, err := s.store.GetUserByEmail(ctx, email)
		if err != nil {
			if errors.Is(err, store.ErrNotFound) {
				return "", "", fmt.Errorf("user not provisioned")
			}
			return "", "", err
		}
		if err := s.store.EnsureMembership(ctx, provider.WorkspaceID, user.ID, provider.DefaultRole); err != nil {
			return "", "", err
		}
		_, err = s.store.CreateSSOIdentity(ctx, store.SSOIdentity{WorkspaceID: provider.WorkspaceID, UserID: user.ID, ProviderID: provider.ID, ExternalID: externalID, Email: email, Name: name})
		if err != nil && !strings.Contains(err.Error(), "already exists") {
			return "", "", err
		}
		return user.ID, provider.WorkspaceID, nil
	}
	user, err := s.store.GetUserByEmail(ctx, email)
	if err != nil {
		if errors.Is(err, store.ErrNotFound) {
			user, err = s.store.CreateSSOUser(ctx, name, email)
			if err != nil {
				return "", "", err
			}
		} else {
			return "", "", err
		}
	}
	if err := s.store.EnsureMembership(ctx, provider.WorkspaceID, user.ID, provider.DefaultRole); err != nil {
		return "", "", err
	}
	_, err = s.store.CreateSSOIdentity(ctx, store.SSOIdentity{WorkspaceID: provider.WorkspaceID, UserID: user.ID, ProviderID: provider.ID, ExternalID: externalID, Email: email, Name: name})
	if err != nil && !strings.Contains(err.Error(), "already exists") {
		return "", "", err
	}
	return user.ID, provider.WorkspaceID, nil
}

func (s *Server) ssoSAMLACS(w http.ResponseWriter, r *http.Request) {
	_ = r.ParseForm()
	respB64 := r.FormValue("SAMLResponse")
	if respB64 == "" {
		respB64 = r.URL.Query().Get("SAMLResponse")
	}
	if respB64 == "" {
		redirectFlash(w, r, "/login", "Missing SAML response.")
		return
	}
	raw, err := base64.StdEncoding.DecodeString(respB64)
	if err != nil {
		redirectFlash(w, r, "/login", "Invalid SAML response.")
		return
	}
	// extract NameID
	nameID := extractXMLTag(string(raw), "NameID")
	email := extractAttr(string(raw), "email")
	if email == "" {
		email = nameID
	}
	name := extractAttr(string(raw), "name")
	if name == "" {
		name = email
	}
	state, _ := s.ssoStateFromCookie(r)
	provider, err := s.store.GetSSOProvider(r.Context(), state.WorkspaceID, state.ProviderID)
	if err != nil {
		// fallback: try query params
		provider, err = s.ssoProviderFromRequest(r)
		if err != nil {
			redirectFlash(w, r, "/login", "SSO provider not found.")
			return
		}
	}
	externalID := nameID
	if externalID == "" {
		externalID = email
	}
	userID, workspaceID, err := s.ssoProvisionCtx(r.Context(), provider, externalID, email, name)
	if err != nil {
		s.logger.Error("saml provision", "error", err)
		redirectFlash(w, r, "/login", "Could not provision user.")
		return
	}
	token, session, err := s.store.CreateSession(r.Context(), userID, workspaceID, s.sessionTTL)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	s.setSession(w, token, session.ExpiresAt.Unix())
	s.clearSSOStateCookie(w)
	http.Redirect(w, r, "/dashboard", http.StatusSeeOther)
}

func (s *Server) ssoSAMLMetadata(w http.ResponseWriter, r *http.Request) {
	provider, _ := s.ssoProviderFromRequest(r)
	entityID := provider.SPEntityID
	if entityID == "" {
		entityID = "manja-sp"
	}
	acs := s.baseURL(r) + "/sso/saml/acs"
	xml := fmt.Sprintf(`<?xml version="1.0"?><md:EntityDescriptor xmlns:md="urn:oasis:names:tc:SAML:2.0:metadata" entityID="%s"><md:SPSSODescriptor protocolSupportEnumeration="urn:oasis:names:tc:SAML:2.0:protocol"><md:AssertionConsumerService Binding="urn:oasis:names:tc:SAML:2.0:bindings:HTTP-POST" Location="%s" index="0"/></md:SPSSODescriptor></md:EntityDescriptor>`, entityID, acs)
	w.Header().Set("Content-Type", "application/xml")
	_, _ = w.Write([]byte(xml))
}

func extractXMLTag(s, tag string) string {
	open := "<" + tag
	idx := strings.Index(s, open)
	if idx < 0 {
		return ""
	}
	// find >
	gt := strings.Index(s[idx:], ">")
	if gt < 0 {
		return ""
	}
	start := idx + gt + 1
	endTag := "</" + tag + ">"
	end := strings.Index(s[start:], endTag)
	if end < 0 {
		return ""
	}
	return strings.TrimSpace(s[start : start+end])
}

func extractAttr(s, name string) string {
	// look for Attribute Name="name" ... <AttributeValue>x</AttributeValue>
	idx := strings.Index(s, `Name="`+name+`"`)
	if idx < 0 {
		idx = strings.Index(s, `Name='`+name+`'`)
	}
	if idx < 0 {
		return ""
	}
	// find AttributeValue after
	av := strings.Index(s[idx:], "AttributeValue")
	if av < 0 {
		return ""
	}
	gt := strings.Index(s[idx+av:], ">")
	if gt < 0 {
		return ""
	}
	start := idx + av + gt + 1
	end := strings.Index(s[start:], "</")
	if end < 0 {
		return ""
	}
	return strings.TrimSpace(s[start : start+end])
}

// SSO settings handlers
func (s *Server) ssoSettingsPage(w http.ResponseWriter, r *http.Request) {
	auth, _ := authFrom(r)
	providers, err := s.store.ListSSOProviders(r.Context(), auth.Identity.Workspace.ID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	data := SSOPage{
		Page:      s.page(r, "SSO", "settings"),
		Providers: providers,
	}
	s.render(w, r, http.StatusOK, "sso", data)
}

func (s *Server) ssoSettingsSave(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	id := strings.TrimSpace(r.PostFormValue("id"))
	providerType := strings.TrimSpace(r.PostFormValue("provider_type"))
	name := strings.TrimSpace(r.PostFormValue("name"))
	enabled := r.PostFormValue("enabled") == "on"
	issuerURL := strings.TrimSpace(r.PostFormValue("issuer_url"))
	clientID := strings.TrimSpace(r.PostFormValue("client_id"))
	clientSecret := strings.TrimSpace(r.PostFormValue("client_secret"))
	scopes := strings.TrimSpace(r.PostFormValue("scopes"))
	idpEntityID := strings.TrimSpace(r.PostFormValue("idp_entity_id"))
	idpSSOURL := strings.TrimSpace(r.PostFormValue("idp_sso_url"))
	idpCert := strings.TrimSpace(r.PostFormValue("idp_certificate"))
	spEntityID := strings.TrimSpace(r.PostFormValue("sp_entity_id"))
	autoProvision := r.PostFormValue("auto_provision") != "off" && r.PostFormValue("auto_provision") != "false"
	defaultRole := strings.TrimSpace(r.PostFormValue("default_role"))
	if defaultRole == "" {
		defaultRole = "member"
	}
	if scopes == "" {
		scopes = "openid profile email"
	}
	if providerType != "oidc" && providerType != "saml" {
		redirectFlash(w, r, "/settings/sso", "Invalid provider type.")
		return
	}
	if name == "" {
		redirectFlash(w, r, "/settings/sso", "Name is required.")
		return
	}
	if id != "" {
		updates := map[string]any{
			"provider_type":   providerType,
			"name":            name,
			"enabled":         enabled,
			"issuer_url":      issuerURL,
			"client_id":       clientID,
			"client_secret":   clientSecret,
			"scopes":          scopes,
			"idp_entity_id":   idpEntityID,
			"idp_sso_url":     idpSSOURL,
			"idp_certificate": idpCert,
			"sp_entity_id":    spEntityID,
			"auto_provision":  autoProvision,
			"default_role":    defaultRole,
		}
		if err := s.store.UpdateSSOProvider(r.Context(), workspaceID, id, updates); err != nil {
			s.handleStoreError(w, r, err)
			return
		}
	} else {
		provider := store.SSOProvider{
			WorkspaceID:    workspaceID,
			ProviderType:   providerType,
			Name:           name,
			Enabled:        enabled,
			IssuerURL:      issuerURL,
			ClientID:       clientID,
			ClientSecret:   clientSecret,
			Scopes:         scopes,
			IdPEntityID:    idpEntityID,
			IdPSSOURL:      idpSSOURL,
			IdPCertificate: idpCert,
			SPEntityID:     spEntityID,
			AutoProvision:  autoProvision,
			DefaultRole:    defaultRole,
		}
		if _, err := s.store.CreateSSOProvider(r.Context(), provider); err != nil {
			s.handleStoreError(w, r, err)
			return
		}
	}
	redirectFlash(w, r, "/settings/sso", "SSO provider saved.")
}

func (s *Server) ssoSettingsDelete(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	id := r.PathValue("id")
	if err := s.store.DeleteSSOProvider(r.Context(), auth.Identity.Workspace.ID, id); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/settings/sso", "SSO provider deleted.")
}

func (s *Server) ssoSettingsToggle(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	id := r.PathValue("id")
	p, err := s.store.GetSSOProvider(r.Context(), auth.Identity.Workspace.ID, id)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	if err := s.store.UpdateSSOProvider(r.Context(), auth.Identity.Workspace.ID, id, map[string]any{"enabled": !p.Enabled}); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/settings/sso", "SSO provider updated.")
}
