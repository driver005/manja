package web_test

import (
	"context"
	"crypto"
	"crypto/rand"
	"crypto/rsa"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"net/http"
	"net/http/cookiejar"
	"net/http/httptest"
	"net/url"
	"strings"
	"testing"
	"time"

	"github.com/driver005/manja/internal/store"
)

func b64u(b []byte) string { return base64.RawURLEncoding.EncodeToString(b) }

func signRS256JWT(t *testing.T, key *rsa.PrivateKey, kid string, claims map[string]any) string {
	t.Helper()
	h := map[string]any{"alg": "RS256", "typ": "JWT", "kid": kid}
	hb, _ := json.Marshal(h)
	pb, _ := json.Marshal(claims)
	input := b64u(hb) + "." + b64u(pb)
	sum := sha256.Sum256([]byte(input))
	sig, err := rsa.SignPKCS1v15(rand.Reader, key, crypto.SHA256, sum[:])
	if err != nil {
		t.Fatalf("sign: %v", err)
	}
	return input + "." + b64u(sig)
}

func TestSSOOIDCCallbackRejectsForgedAndAcceptsSigned(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	key, err := rsa.GenerateKey(rand.Reader, 2048)
	if err != nil {
		t.Fatalf("key: %v", err)
	}
	badKey, err := rsa.GenerateKey(rand.Reader, 2048)
	if err != nil {
		t.Fatalf("bad key: %v", err)
	}
	kid := "k1"
	n := b64u(key.N.Bytes())
	e := b64u([]byte{1, 0, 1})

	run := func(t *testing.T, signingKey *rsa.PrivateKey, wantOK bool) {
		t.Helper()
		suffix := strings.ReplaceAll(strings.ReplaceAll(t.Name(), "/", "-"), " ", "-") + "-" + time.Now().Format("150405.000000000")
		ident, err := st.CreateAccount(context.Background(), "SSO User", suffix+"@example.com", "password123", "SSO WS "+suffix)
		if err != nil {
			t.Fatalf("create account: %v", err)
		}
		var issuer, token string
		idp := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			switch r.URL.Path {
			case "/.well-known/openid-configuration":
				_ = json.NewEncoder(w).Encode(map[string]any{"issuer": issuer, "jwks_uri": issuer + "/jwks", "authorization_endpoint": issuer + "/authorize", "token_endpoint": issuer + "/token"})
			case "/jwks":
				_ = json.NewEncoder(w).Encode(map[string]any{"keys": []map[string]any{{"kty": "RSA", "kid": kid, "use": "sig", "alg": "RS256", "n": n, "e": e}}})
			case "/token":
				_ = json.NewEncoder(w).Encode(map[string]any{"id_token": token, "access_token": "at"})
			default:
				http.NotFound(w, r)
			}
		}))
		defer idp.Close()
		issuer = idp.URL
		_, err = st.CreateSSOProvider(context.Background(), store.SSOProvider{WorkspaceID: ident.Workspace.ID, ProviderType: "oidc", Name: "OIDC", Enabled: true, IssuerURL: issuer, ClientID: "cid", ClientSecret: "secret", Scopes: "openid profile email", DefaultRole: "member", AutoProvision: true})
		if err != nil {
			t.Fatalf("create provider: %v", err)
		}
		srv := testServer(t, st)
		jar, _ := cookiejar.New(nil)
		client := &http.Client{Jar: jar, CheckRedirect: func(req *http.Request, via []*http.Request) error { return http.ErrUseLastResponse }}
		r1, err := client.Get(srv.URL + "/sso/login?workspace=" + ident.Workspace.ID)
		if err != nil {
			t.Fatalf("login: %v", err)
		}
		r1.Body.Close()
		state := ""
		if loc := r1.Header.Get("Location"); loc != "" {
			u, _ := url.Parse(loc)
			state = u.Query().Get("state")
		}
		if state == "" {
			t.Fatalf("missing state")
		}
		token = signRS256JWT(t, signingKey, kid, map[string]any{"iss": issuer, "sub": "sub-" + suffix, "email": suffix + "-jit@example.com", "name": "JIT", "aud": "cid", "exp": time.Now().Add(time.Hour).Unix(), "nonce": state})
		r2, err := client.Get(srv.URL + "/sso/callback?state=" + url.QueryEscape(state) + "&code=goodcode")
		if err != nil {
			t.Fatalf("callback: %v", err)
		}
		r2.Body.Close()
		r3, err := client.Get(srv.URL + "/dashboard")
		if err != nil {
			t.Fatalf("dashboard: %v", err)
		}
		r3.Body.Close()
		if (r3.StatusCode == http.StatusOK) != wantOK {
			t.Fatalf("logged in=%v want %v status=%d", r3.StatusCode == http.StatusOK, wantOK, r3.StatusCode)
		}
	}

	t.Run("forged signature rejected", func(t *testing.T) { run(t, badKey, false) })
	t.Run("valid signature accepted", func(t *testing.T) { run(t, key, true) })
}
