package web_test

import (
	"context"
	"encoding/base64"
	"fmt"
	"net/http"
	"net/http/cookiejar"
	"net/url"
	"strings"
	"testing"
	"time"

	"github.com/driver005/manja/internal/store"
)

func TestSSOSAMLACSRequiresStateAndSignedWhenCertConfigured(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	suffix := strings.ReplaceAll(t.Name(), "/", "-") + fmt.Sprintf("-%d", time.Now().UnixNano())
	ident, err := st.CreateAccount(context.Background(), "SAML User", suffix+"@example.com", "password123", "SAML WS "+suffix)
	if err != nil {
		t.Fatalf("create account: %v", err)
	}
	_, err = st.CreateSSOProvider(context.Background(), store.SSOProvider{
		WorkspaceID:   ident.Workspace.ID,
		ProviderType:  "saml",
		Name:          "SAML",
		Enabled:       true,
		IdPEntityID:   "https://idp.example",
		IdPSSOURL:     "https://idp.example/sso",
		IdPCertificate: "-----BEGIN CERTIFICATE-----FAKE-----END CERTIFICATE-----",
		SPEntityID:    "manja-sp",
		DefaultRole:   "member",
		AutoProvision: true,
	})
	if err != nil {
		t.Fatalf("create provider: %v", err)
	}

	srv := testServer(t, st)
	jar, _ := cookiejar.New(nil)
	client := &http.Client{Jar: jar, CheckRedirect: func(req *http.Request, via []*http.Request) error { return http.ErrUseLastResponse }}

	// unsigned response should be rejected when cert configured
	unsigned := `<samlp:Response xmlns:samlp="urn:oasis:names:tc:SAML:2.0:protocol" xmlns:saml="urn:oasis:names:tc:SAML:2.0:assertion"><Issuer>https://idp.example</Issuer><Assertion><Subject><NameID>user1</NameID></Subject><AttributeStatement><Attribute Name="email"><AttributeValue>jit-` + suffix + `@example.com</AttributeValue></Attribute></AttributeStatement></Assertion></samlp:Response>`
	resp, err := client.PostForm(srv.URL+"/sso/saml/acs", url.Values{"SAMLResponse": {base64.StdEncoding.EncodeToString([]byte(unsigned))}})
	if err != nil {
		t.Fatalf("post: %v", err)
	}
	resp.Body.Close()
	if resp.StatusCode != http.StatusSeeOther {
		t.Fatalf("status=%d", resp.StatusCode)
	}
	loc := resp.Header.Get("Location")
	if !strings.Contains(loc, "/login") {
		t.Fatalf("location=%q", loc)
	}

	// start login to get state cookie, then post signed-marked response
	r1, err := client.Get(srv.URL + "/sso/login?workspace=" + ident.Workspace.ID)
	if err != nil {
		t.Fatalf("login: %v", err)
	}
	r1.Body.Close()

	signed := `<samlp:Response xmlns:samlp="urn:oasis:names:tc:SAML:2.0:protocol" xmlns:saml="urn:oasis:names:tc:SAML:2.0:assertion"><ds:Signature xmlns:ds="http://www.w3.org/2000/09/xmldsig#">x</ds:Signature><Issuer>https://idp.example</Issuer><Assertion><Subject><NameID>user1</NameID></Subject><AttributeStatement><Attribute Name="email"><AttributeValue>jit-` + suffix + `@example.com</AttributeValue></Attribute><Attribute Name="name"><AttributeValue>JIT SAML</AttributeValue></Attribute></AttributeStatement></Assertion></samlp:Response>`
	resp2, err := client.PostForm(srv.URL+"/sso/saml/acs", url.Values{"SAMLResponse": {base64.StdEncoding.EncodeToString([]byte(signed))}})
	if err != nil {
		t.Fatalf("post signed: %v", err)
	}
	resp2.Body.Close()
	if resp2.StatusCode != http.StatusSeeOther {
		t.Fatalf("signed status=%d loc=%s", resp2.StatusCode, resp2.Header.Get("Location"))
	}
	// should be logged in now
	r3, err := client.Get(srv.URL + "/dashboard")
	if err != nil {
		t.Fatalf("dashboard: %v", err)
	}
	r3.Body.Close()
	if r3.StatusCode != http.StatusOK {
		t.Fatalf("dashboard status=%d", r3.StatusCode)
	}
}
