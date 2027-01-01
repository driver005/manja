package web_test

import (
	"fmt"
	"time"
	"context"
	"testing"

	"github.com/driver005/manja/internal/store"
)

func TestSSOProviderCRUD(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	ws := "00000000-0000-0000-0000-000000000000"
	// create workspace/user via signup? use store CreateAccount
	ident, err := st.CreateAccount(context.Background(), "SSO User", fmt.Sprintf("sso-%d@example.com", time.Now().UnixNano()), "password123", fmt.Sprintf("SSO WS %d", time.Now().UnixNano()))
	if err != nil {
		t.Fatalf("create account: %v", err)
	}
	workspaceID := ident.Workspace.ID

	id, err := st.CreateSSOProvider(context.Background(), store.SSOProvider{
		WorkspaceID:  workspaceID,
		ProviderType: "oidc",
		Name:         "Test OIDC",
		Enabled:      true,
		IssuerURL:    "https://issuer.example",
		ClientID:     "cid",
	})
	if err != nil {
		t.Fatalf("create provider: %v", err)
	}
	got, err := st.GetSSOProvider(context.Background(), workspaceID, id)
	if err != nil || got.Name != "Test OIDC" {
		t.Fatalf("get provider: %v %v", err, got)
	}
	providers, err := st.ListSSOProviders(context.Background(), workspaceID)
	if err != nil || len(providers) == 0 {
		t.Fatalf("list providers: %v", err)
	}
	if err := st.UpdateSSOProvider(context.Background(), workspaceID, id, map[string]any{"enabled": false}); err != nil {
		t.Fatalf("update provider: %v", err)
	}
	if err := st.DeleteSSOProvider(context.Background(), workspaceID, id); err != nil {
		t.Fatalf("delete provider: %v", err)
	}
	_ = ws
}
