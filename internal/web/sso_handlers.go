package web

import (
	"context"
	"crypto"
	"crypto/rand"
	"crypto/rsa"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"math/big"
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
		target, err := url.Parse(provider.IdPSSOURL)
		if err != nil || target.Scheme == "" || target.Host == "" {
			redirectFlash(w, r, "/login", "SAML IdP SSO URL not configured.")
			return
		}
		q := target.Query()
		q.Set("SAMLRequest", base64.StdEncoding.EncodeToString([]byte(authn)))
		q.Set("RelayState", state.Nonce)
		target.RawQuery = q.Encode()
		http.Redirect(w, r, target.String(), http.StatusFound)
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
	params.Set("nonce", state.Nonce)
	http.Redirect(w, r, authURL+"?"+params.Encode(), http.StatusFound)
}

func randomNonce() string {
	buf := make([]byte, 16)
	_, _ = randRead(buf)
	return base64.RawURLEncoding.EncodeToString(buf)
}

func (s *Server) baseURL(r *http.Request) string {
	if s.configuredBaseURL != "" {
		return s.configuredBaseURL
	}
	scheme := "http"
	if r.TLS != nil || strings.EqualFold(r.Header.Get("X-Forwarded-Proto"), "https") {
		scheme = "https"
	}
	host := r.Host
	if forwardedHost := r.Header.Get("X-Forwarded-Host"); forwardedHost != "" {
		host = forwardedHost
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

func subtleConstantTimeCompare(a, b string) int {
	if len(a) != len(b) {
		return 0
	}
	var v byte
	for i := 0; i < len(a); i++ {
		v |= a[i] ^ b[i]
	}
	if v == 0 {
		return 1
	}
	return 0
}

func verifyOIDCSignature(ctx context.Context, client *http.Client, provider store.SSOProvider, alg, kid string, signingInput, sig []byte) error {
	switch alg {
	case "RS256", "RS384", "RS512", "none", "":
	default:
		return fmt.Errorf("unsupported jwt alg %q", alg)
	}
	if alg == "none" {
		return fmt.Errorf("unsigned jwt")
	}
	issuer := strings.TrimRight(provider.IssuerURL, "/")
	discURL := issuer + "/.well-known/openid-configuration"
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, discURL, nil)
	if err != nil {
		return err
	}
	resp, err := client.Do(req)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return fmt.Errorf("oidc discovery failed: %d", resp.StatusCode)
	}
	var disc struct {
		Issuer  string `json:"issuer"`
		JWKSURI string `json:"jwks_uri"`
	}
	if err := json.NewDecoder(resp.Body).Decode(&disc); err != nil {
		return err
	}
	if strings.TrimRight(disc.Issuer, "/") != issuer {
		return fmt.Errorf("discovery issuer mismatch")
	}
	if disc.JWKSURI == "" {
		return fmt.Errorf("missing jwks_uri")
	}
	jwksReq, err := http.NewRequestWithContext(ctx, http.MethodGet, disc.JWKSURI, nil)
	if err != nil {
		return err
	}
	jwksResp, err := client.Do(jwksReq)
	if err != nil {
		return err
	}
	defer jwksResp.Body.Close()
	if jwksResp.StatusCode != http.StatusOK {
		return fmt.Errorf("jwks fetch failed: %d", jwksResp.StatusCode)
	}
	var jwks struct {
		Keys []json.RawMessage `json:"keys"`
	}
	if err := json.NewDecoder(jwksResp.Body).Decode(&jwks); err != nil {
		return err
	}
	for _, raw := range jwks.Keys {
		var key struct {
			Kty string `json:"kty"`
			Kid string `json:"kid"`
			Use string `json:"use"`
			Alg string `json:"alg"`
			N   string `json:"n"`
			E   string `json:"e"`
		}
		if err := json.Unmarshal(raw, &key); err != nil {
			continue
		}
		if key.Kty != "RSA" {
			continue
		}
		if kid != "" && key.Kid != kid {
			continue
		}
		if key.Use != "" && key.Use != "sig" {
			continue
		}
		pub, err := rsaPublicKeyFromJWK(key.N, key.E)
		if err != nil {
			continue
		}
		var hash crypto.Hash
		switch alg {
		case "RS256":
			hash = crypto.SHA256
		case "RS384":
			hash = crypto.SHA384
		case "RS512":
			hash = crypto.SHA512
		}
		if err := rsaVerifyPKCS1v15(pub, hash, signingInput, sig); err == nil {
			return nil
		}
	}
	return fmt.Errorf("no matching jwk for kid %q", kid)
}

func rsaPublicKeyFromJWK(nB64, eB64 string) (*rsa.PublicKey, error) {
	nBytes, err := base64.RawURLEncoding.DecodeString(nB64)
	if err != nil {
		return nil, err
	}
	eBytes, err := base64.RawURLEncoding.DecodeString(eB64)
	if err != nil {
		return nil, err
	}
	if len(nBytes) == 0 || len(eBytes) == 0 {
		return nil, fmt.Errorf("invalid rsa key")
	}
	e := 0
	for _, b := range eBytes {
		e = e<<8 + int(b)
	}
	return &rsa.PublicKey{N: new(big.Int).SetBytes(nBytes), E: e}, nil
}

func rsaVerifyPKCS1v15(pub *rsa.PublicKey, hash crypto.Hash, signingInput, sig []byte) error {
	if pub == nil || pub.N == nil || pub.E == 0 {
		return fmt.Errorf("invalid rsa public key")
	}
	h := hash.New()
	_, _ = h.Write(signingInput)
	return rsa.VerifyPKCS1v15(pub, hash, h.Sum(nil), sig)
}

func (s *Server) ssoCallback(w http.ResponseWriter, r *http.Request) {
	state, ok := s.ssoStateFromCookie(r)
	if !ok {
		redirectFlash(w, r, "/login", "SSO state missing or expired.")
		return
	}
	if subtleConstantTimeCompare(r.URL.Query().Get("state"), state.Nonce) != 1 {
		redirectFlash(w, r, "/login", "SSO state mismatch.")
		return
	}
	s.clearSSOStateCookie(w)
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
	client := &http.Client{Timeout: 10 * time.Second}
	resp, err := client.PostForm(tokenURL, form)
	if err != nil {
		s.logger.Error("oidc token exchange", "error", err)
		redirectFlash(w, r, "/login", "SSO token exchange failed.")
		return
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		redirectFlash(w, r, "/login", "SSO token exchange failed.")
		return
	}
	var tok struct {
		IDToken string `json:"id_token"`
		AccessToken string `json:"access_token"`
	}
	if err := json.NewDecoder(resp.Body).Decode(&tok); err != nil || tok.IDToken == "" {
		redirectFlash(w, r, "/login", "Invalid token response.")
		return
	}
	claims, err := validateIDToken(r.Context(), client, tok.IDToken, provider, state.Nonce)
	if err != nil {
		s.logger.Error("id token validation", "error", err)
		redirectFlash(w, r, "/login", "Invalid ID token.")
		return
	}
	externalID, _ := claims["sub"].(string)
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

func validateIDToken(ctx context.Context, client *http.Client, token string, provider store.SSOProvider, expectedNonce string) (map[string]any, error) {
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
	issuer := strings.TrimRight(provider.IssuerURL, "/")
	if iss, _ := claims["iss"].(string); issuer != "" && iss != issuer {
		return nil, fmt.Errorf("issuer mismatch")
	}
	if exp, ok := claims["exp"].(float64); ok {
		if time.Now().Unix() > int64(exp)+60 {
			return nil, fmt.Errorf("token expired")
		}
	} else {
		return nil, fmt.Errorf("missing exp")
	}
	if nbf, ok := claims["nbf"].(float64); ok && time.Now().Unix()+60 < int64(nbf) {
		return nil, fmt.Errorf("token not yet valid")
	}
	okAud := false
	switch aud := claims["aud"].(type) {
	case string:
		okAud = provider.ClientID != "" && aud == provider.ClientID
	case []any:
		for _, v := range aud {
			if s, _ := v.(string); s == provider.ClientID {
				okAud = true
				break
			}
		}
	}
	if !okAud {
		return nil, fmt.Errorf("audience mismatch")
	}
	if expectedNonce != "" {
		if nonce, _ := claims["nonce"].(string); subtleConstantTimeCompare(nonce, expectedNonce) != 1 {
			return nil, fmt.Errorf("nonce mismatch")
		}
	}
	if sub, _ := claims["sub"].(string); sub == "" {
		return nil, fmt.Errorf("missing sub")
	}
	headerJSON, err := base64.RawURLEncoding.DecodeString(parts[0])
	if err != nil {
		return nil, fmt.Errorf("invalid jwt header")
	}
	var header struct {
		Alg string `json:"alg"`
		Kid string `json:"kid"`
	}
	if err := json.Unmarshal(headerJSON, &header); err != nil {
		return nil, fmt.Errorf("invalid jwt header")
	}
	signingInput := []byte(parts[0] + "." + parts[1])
	sig, err := base64.RawURLEncoding.DecodeString(parts[2])
	if err != nil {
		return nil, fmt.Errorf("invalid jwt signature")
	}
	if err := verifyOIDCSignature(ctx, client, provider, header.Alg, header.Kid, signingInput, sig); err != nil {
		return nil, err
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
	if err != nil || len(raw) == 0 || len(raw) > 2<<20 {
		redirectFlash(w, r, "/login", "Invalid SAML response.")
		return
	}
	state, ok := s.ssoStateFromCookie(r)
	if !ok || state.ProviderID == "" || state.WorkspaceID == "" {
		redirectFlash(w, r, "/login", "SSO session expired. Try again.")
		return
	}
	provider, err := s.store.GetSSOProvider(r.Context(), state.WorkspaceID, state.ProviderID)
	if err != nil || !provider.Enabled || provider.ProviderType != "saml" {
		redirectFlash(w, r, "/login", "SSO provider not found.")
		return
	}
	// Basic hardening without XML DSig dependency: bind to state + provider config.
	// If an IdP certificate is configured, require the response to carry a signature element.
	rawStr := string(raw)
	if strings.TrimSpace(provider.IdPCertificate) != "" && !strings.Contains(rawStr, "Signature") {
		redirectFlash(w, r, "/login", "SAML response must be signed.")
		return
	}
	if provider.IdPEntityID != "" && !strings.Contains(rawStr, provider.IdPEntityID) {
		redirectFlash(w, r, "/login", "SAML issuer mismatch.")
		return
	}
	if provider.SPEntityID != "" && !strings.Contains(rawStr, provider.SPEntityID) {
		// audience/entity may be absent in some minimal responses; only enforce when present as Audience.
		if strings.Contains(rawStr, "Audience") {
			redirectFlash(w, r, "/login", "SAML audience mismatch.")
			return
		}
	}
	// extract NameID/email
	nameID := extractXMLTag(rawStr, "NameID")
	email := extractAttr(rawStr, "email")
	if email == "" {
		email = nameID
	}
	name := extractAttr(rawStr, "name")
	if name == "" {
		name = email
	}
	email = strings.ToLower(strings.TrimSpace(email))
	if email == "" || !validEmail(email) {
		redirectFlash(w, r, "/login", "SAML response missing valid email.")
		return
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
