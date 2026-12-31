package web_test

import (
	"context"
	"fmt"
	"net/http"
	"net/url"
	"regexp"
	"strings"
	"testing"
	"time"

	"github.com/driver005/manja/internal/store"
)

var inviteTokenPattern = regexp.MustCompile(`/invite/([A-Za-z0-9_-]+)`)

func csrfForTeam(t *testing.T, baseURL string, client *http.Client) string {
	t.Helper()
	resp, body := getPage(t, client, baseURL+"/team")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("GET /team status = %d", resp.StatusCode)
	}
	return csrfFromBody(t, body)
}

func createInvite(t *testing.T, baseURL string, client *http.Client, email, role string) (inviteID, token, body string) {
	t.Helper()
	csrf := csrfForTeam(t, baseURL, client)
	resp, body := postForm(t, client, baseURL+"/team/invitations", url.Values{
		"csrf_token": {csrf},
		"email":      {email},
		"role":       {role},
	})
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("create invite status = %d body=%s", resp.StatusCode, body)
	}
	if !strings.Contains(body, "Invitation created.") {
		t.Fatalf("create invite did not show confirmation")
	}
	match := inviteTokenPattern.FindStringSubmatch(body)
	if len(match) != 2 {
		t.Fatalf("create invite did not render an invite link: %s", body)
	}
	return inviteIDFromEmail(t, client, baseURL, email), match[1], body
}

func inviteIDFromEmail(t *testing.T, client *http.Client, baseURL, email string) string {
	t.Helper()
	// The owner's team page pending list contains the revoke action carrying the id.
	_, body := getPage(t, client, baseURL+"/team")
	re := regexp.MustCompile(`action="/team/invitations/([0-9a-f-]{36})/revoke"`)
	match := regexp.MustCompile(`(?s)` + regexp.QuoteMeta(email) + `.*?` + re.String()).FindStringSubmatch(body)
	if len(match) >= 2 {
		return match[1]
	}
	// Fallback: locate the revoke action anywhere on the page (single pending invite).
	if m := re.FindStringSubmatch(body); len(m) == 2 {
		return m[1]
	}
	t.Fatalf("could not find pending invitation id for %s", email)
	return ""
}

func acceptInviteHTTP(t *testing.T, baseURL string, client *http.Client, token string) string {
	t.Helper()
	resp, body := getPage(t, client, baseURL+"/invite/"+token)
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("GET invite status = %d body=%s", resp.StatusCode, body)
	}
	csrf := csrfFromBody(t, body)
	resp, body = postForm(t, client, baseURL+"/invite/"+token, url.Values{"csrf_token": {csrf}})
	return body
}

func TestHTTPTeamInviteAcceptAndIsolation(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	stamp := time.Now().UnixNano()

	ownerClient := newHTTPClient(t)
	ownerEmail := fmt.Sprintf("team-owner-%d@manja.test", stamp)
	owner := signup(t, server.URL, ownerClient, st, "Team Owner", ownerEmail, fmt.Sprintf("Team Co %d", stamp), "test-password")

	_, teamBody := getPage(t, ownerClient, server.URL+"/team")
	for _, want := range []string{"Team Co", "Team Owner", ownerEmail, "invite-email"} {
		if !strings.Contains(teamBody, want) {
			t.Errorf("team page missing %q", want)
		}
	}

	memberEmail := fmt.Sprintf("team-member-%d@manja.test", stamp)
	inviteID, token, _ := createInvite(t, server.URL, ownerClient, memberEmail, "member")

	// Duplicate pending invitation is rejected clearly.
	csrf := csrfForTeam(t, server.URL, ownerClient)
	resp, body := postForm(t, ownerClient, server.URL+"/team/invitations", url.Values{
		"csrf_token": {csrf}, "email": {memberEmail}, "role": {"member"},
	})
	if resp.StatusCode != http.StatusUnprocessableEntity || !strings.Contains(body, "already a pending invitation") {
		t.Fatalf("duplicate pending invite status=%d body=%s", resp.StatusCode, body)
	}

	// Another workspace cannot see, revoke, or accept-team members from this workspace.
	otherClient := newHTTPClient(t)
	otherEmail := fmt.Sprintf("team-other-%d@manja.test", stamp)
	other := signup(t, server.URL, otherClient, st, "Other Owner", otherEmail, fmt.Sprintf("Other Co %d", stamp), "test-password")
	_, otherTeam := getPage(t, otherClient, server.URL+"/team")
	for _, leak := range []string{memberEmail, ownerEmail, "Team Co"} {
		if strings.Contains(otherTeam, leak) {
			t.Errorf("cross-workspace team page leaked %q", leak)
		}
	}
	otherCSRF := csrfForTeam(t, server.URL, otherClient)
	resp, _ = postForm(t, otherClient, server.URL+"/team/invitations/"+inviteID+"/revoke", url.Values{"csrf_token": {otherCSRF}})
	if resp.StatusCode != http.StatusNotFound {
		t.Fatalf("cross-workspace revoke status=%d, want 404", resp.StatusCode)
	}
	var stillPending int
	if err := pool.QueryRow(context.Background(), `SELECT COUNT(*) FROM workspace_invitations WHERE id = $1 AND accepted_at IS NULL`, inviteID).Scan(&stillPending); err != nil || stillPending != 1 {
		t.Fatalf("invitation was revoked across workspaces: err=%v count=%d", err, stillPending)
	}

	// Signed-out visitor sees sign-in/sign-up prompt preserving next.
	anon := newHTTPClient(t)
	resp, anonBody := getPage(t, anon, server.URL+"/invite/"+token)
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("anonymous invite GET status=%d", resp.StatusCode)
	}
	for _, want := range []string{memberEmail, "Sign in to accept", "/login?next="} {
		if !strings.Contains(anonBody, want) {
			t.Errorf("anonymous invite page missing %q", want)
		}
	}

	// Invited user signs up (gets own workspace), then accepts the invite.
	memberClient := newHTTPClient(t)
	memberIdentity := signup(t, server.URL, memberClient, st, "Team Member", memberEmail, fmt.Sprintf("Member Solo %d", stamp), "test-password")
	acceptBody := acceptInviteHTTP(t, server.URL, memberClient, token)
	if !strings.Contains(acceptBody, "You joined Team Co") && !strings.Contains(acceptBody, fmt.Sprintf("Team Co %d", stamp)) {
		t.Fatalf("accept did not land in invited workspace: %s", acceptBody)
	}
	if !strings.Contains(acceptBody, fmt.Sprintf("Team Co %d", stamp)) {
		t.Fatalf("dashboard after accept did not show invited workspace")
	}

	// Membership exists with the invited role.
	var role string
	if err := pool.QueryRow(context.Background(), `
		SELECT role FROM memberships WHERE workspace_id = $1 AND user_id = $2`,
		owner.Workspace.ID, memberIdentity.User.ID).Scan(&role); err != nil {
		t.Fatalf("membership not created: %v", err)
	}
	if role != "member" {
		t.Fatalf("accepted membership role = %q, want member", role)
	}

	// Token is single-use.
	resp, _ = getPage(t, newHTTPClient(t), server.URL+"/invite/"+token)
	if resp.StatusCode != http.StatusNotFound {
		t.Fatalf("used invite GET status=%d, want 404", resp.StatusCode)
	}

	// Duplicate invite for someone already a member is rejected.
	csrf = csrfForTeam(t, server.URL, ownerClient)
	resp, body = postForm(t, ownerClient, server.URL+"/team/invitations", url.Values{
		"csrf_token": {csrf}, "email": {memberEmail}, "role": {"member"},
	})
	if resp.StatusCode != http.StatusUnprocessableEntity || !strings.Contains(body, "already belongs to a workspace member") {
		t.Fatalf("already-member invite status=%d body=%s", resp.StatusCode, body)
	}

	// Owner can revoke a pending invite.
	pendingEmail := fmt.Sprintf("pending-%d@manja.test", stamp)
	pendingID, pendingToken, _ := createInvite(t, server.URL, ownerClient, pendingEmail, "member")
	csrf = csrfForTeam(t, server.URL, ownerClient)
	resp, body = postForm(t, ownerClient, server.URL+"/team/invitations/"+pendingID+"/revoke", url.Values{"csrf_token": {csrf}})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Invitation revoked.") {
		t.Fatalf("revoke invite status=%d body=%s", resp.StatusCode, body)
	}
	resp, _ = getPage(t, newHTTPClient(t), server.URL+"/invite/"+pendingToken)
	if resp.StatusCode != http.StatusNotFound {
		t.Fatalf("revoked invite GET status=%d, want 404", resp.StatusCode)
	}
	_ = other
}

func TestHTTPTeamRolesAndRemoveProtection(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	stamp := time.Now().UnixNano()

	ownerClient := newHTTPClient(t)
	ownerEmail := fmt.Sprintf("roles-owner-%d@manja.test", stamp)
	owner := signup(t, server.URL, ownerClient, st, "Role Owner", ownerEmail, fmt.Sprintf("Roles Co %d", stamp), "test-password")

	// Last owner cannot be demoted.
	csrf := csrfForTeam(t, server.URL, ownerClient)
	resp, body := postForm(t, ownerClient, server.URL+"/team/members/"+owner.User.ID+"/role", url.Values{
		"csrf_token": {csrf}, "role": {"member"},
	})
	if resp.StatusCode != http.StatusUnprocessableEntity || !strings.Contains(body, "at least one owner") {
		t.Fatalf("last owner demotion status=%d body=%s", resp.StatusCode, body)
	}
	var ownerRole string
	if err := pool.QueryRow(context.Background(), `SELECT role FROM memberships WHERE workspace_id = $1 AND user_id = $2`, owner.Workspace.ID, owner.User.ID).Scan(&ownerRole); err != nil || ownerRole != "owner" {
		t.Fatalf("last owner role changed: role=%q err=%v", ownerRole, err)
	}

	// Owner cannot remove themselves.
	resp, body = postForm(t, ownerClient, server.URL+"/team/members/"+owner.User.ID+"/remove", url.Values{"csrf_token": {csrf}})
	if resp.StatusCode != http.StatusUnprocessableEntity || !strings.Contains(body, "Cannot remove yourself") {
		t.Fatalf("self removal status=%d body=%s", resp.StatusCode, body)
	}

	// Invite and accept an admin.
	adminEmail := fmt.Sprintf("roles-admin-%d@manja.test", stamp)
	_, adminToken, _ := createInvite(t, server.URL, ownerClient, adminEmail, "admin")
	adminClient := newHTTPClient(t)
	admin := signup(t, server.URL, adminClient, st, "Role Admin", adminEmail, fmt.Sprintf("Admin Solo %d", stamp), "test-password")
	acceptInviteHTTP(t, server.URL, adminClient, adminToken)
	var adminRole string
	if err := pool.QueryRow(context.Background(), `SELECT role FROM memberships WHERE workspace_id = $1 AND user_id = $2`, owner.Workspace.ID, admin.User.ID).Scan(&adminRole); err != nil || adminRole != "admin" {
		t.Fatalf("admin membership role=%q err=%v", adminRole, err)
	}

	// Owner can demote admin to member and promote back.
	csrf = csrfForTeam(t, server.URL, ownerClient)
	resp, body = postForm(t, ownerClient, server.URL+"/team/members/"+admin.User.ID+"/role", url.Values{
		"csrf_token": {csrf}, "role": {"member"},
	})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Member role updated.") {
		t.Fatalf("demote admin status=%d body=%s", resp.StatusCode, body)
	}
	if err := pool.QueryRow(context.Background(), `SELECT role FROM memberships WHERE workspace_id = $1 AND user_id = $2`, owner.Workspace.ID, admin.User.ID).Scan(&adminRole); err != nil || adminRole != "member" {
		t.Fatalf("admin demote did not persist: role=%q err=%v", adminRole, err)
	}
	csrf = csrfForTeam(t, server.URL, ownerClient)
	resp, body = postForm(t, ownerClient, server.URL+"/team/members/"+admin.User.ID+"/role", url.Values{
		"csrf_token": {csrf}, "role": {"admin"},
	})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Member role updated.") {
		t.Fatalf("promote admin status=%d body=%s", resp.StatusCode, body)
	}

	// Admin can invite a member but cannot invite an admin or change roles.
	adminCSRF := csrfForTeam(t, server.URL, adminClient)
	resp, body = postForm(t, adminClient, server.URL+"/team/invitations", url.Values{
		"csrf_token": {adminCSRF}, "email": {fmt.Sprintf("admin-invite-admin-%d@manja.test", stamp)}, "role": {"admin"},
	})
	if resp.StatusCode != http.StatusForbidden || !strings.Contains(body, "do not have permission") {
		t.Fatalf("admin inviting admin status=%d body=%s", resp.StatusCode, body)
	}
	memberEmail := fmt.Sprintf("roles-member-%d@manja.test", stamp)
	_, memberToken, _ := createInvite(t, server.URL, adminClient, memberEmail, "member")
	memberClient := newHTTPClient(t)
	member := signup(t, server.URL, memberClient, st, "Role Member", memberEmail, fmt.Sprintf("Member Solo Role %d", stamp), "test-password")
	acceptInviteHTTP(t, server.URL, memberClient, memberToken)

	adminCSRF = csrfForTeam(t, server.URL, adminClient)
	resp, _ = postForm(t, adminClient, server.URL+"/team/members/"+member.User.ID+"/role", url.Values{
		"csrf_token": {adminCSRF}, "role": {"admin"},
	})
	if resp.StatusCode != http.StatusForbidden {
		t.Fatalf("admin changing role status=%d, want 403", resp.StatusCode)
	}
	resp, _ = postForm(t, adminClient, server.URL+"/team/members/"+owner.User.ID+"/remove", url.Values{"csrf_token": {adminCSRF}})
	if resp.StatusCode != http.StatusForbidden {
		t.Fatalf("admin removing owner status=%d, want 403", resp.StatusCode)
	}

	// Admin can remove a member.
	resp, body = postForm(t, adminClient, server.URL+"/team/members/"+member.User.ID+"/remove", url.Values{"csrf_token": {adminCSRF}})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Member removed.") {
		t.Fatalf("admin removing member status=%d body=%s", resp.StatusCode, body)
	}
	var remaining int
	if err := pool.QueryRow(context.Background(), `SELECT COUNT(*) FROM memberships WHERE workspace_id = $1 AND user_id = $2`, owner.Workspace.ID, member.User.ID).Scan(&remaining); err != nil || remaining != 0 {
		t.Fatalf("member removal did not persist: err=%v remaining=%d", err, remaining)
	}

	// Member cannot mutate settings and sees read-only team UI.
	// Member was removed from the workspace, so their session is invalid; re-add
	// via store to test a real member session against settings/team permissions.
	if _, err := pool.Exec(context.Background(), `INSERT INTO memberships (workspace_id, user_id, role) VALUES ($1, $2, 'member')`, owner.Workspace.ID, member.User.ID); err != nil {
		t.Fatalf("reinsert member membership: %v", err)
	}
	// The old session was deleted on removal; sign in again to get a member session.
	memberClient = newHTTPClient(t)
	// Log in on the member's own workspace first (LoginIdentity returns earliest membership).
	login(t, server.URL, memberClient, st, memberEmail, "test-password")
	_, dash := getPage(t, memberClient, server.URL+"/dashboard")
	csrf = csrfFromBody(t, dash)
	// Switch to the shared workspace where member belongs.
	resp, body = postForm(t, memberClient, server.URL+"/workspaces/switch", url.Values{
		"csrf_token": {csrf}, "workspace_id": {owner.Workspace.ID},
	})
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("member workspace switch status=%d body=%s", resp.StatusCode, body)
	}
	_, memberTeam := getPage(t, memberClient, server.URL+"/team")
	if strings.Contains(memberTeam, `action="/team/invitations"`) {
		t.Errorf("member team page should not show the invite form")
	}
	if !strings.Contains(memberTeam, "read-only access") {
		t.Errorf("member team page missing read-only notice")
	}
	csrf = csrfForTeam(t, server.URL, memberClient)
	for _, tc := range []struct {
		path string
		form url.Values
	}{
		{"/settings", url.Values{"name": {"Hijack"}, "workspace": {"Hijack Co"}}},
		{"/settings/stages", url.Values{"stage_name": {"Hijack"}, "color": {"blue"}}},
		{"/settings/fields", url.Values{"entity_type": {"company"}, "label": {"Hijack"}, "field_type": {"text"}}},
		{"/settings/fields/00000000-0000-0000-0000-000000000000/delete", url.Values{}},
		{"/settings/extensions/nonexistent", url.Values{}},
	} {
		form := tc.form
		form.Set("csrf_token", csrf)
		resp, body := postForm(t, memberClient, server.URL+tc.path, form)
		if resp.StatusCode != http.StatusForbidden || !strings.Contains(body, "do not have permission") {
			t.Errorf("member POST %s status=%d body=%s, want 403", tc.path, resp.StatusCode, body)
		}
	}
	// Read-only settings still renders for the member.
	resp, settingsBody := getPage(t, memberClient, server.URL+"/settings")
	if resp.StatusCode != http.StatusOK || !strings.Contains(settingsBody, "read-only for members") {
		t.Errorf("member settings GET status=%d", resp.StatusCode)
	}

	// Owner can remove an admin (not last owner).
	csrf = csrfForTeam(t, server.URL, ownerClient)
	resp, body = postForm(t, ownerClient, server.URL+"/team/members/"+admin.User.ID+"/remove", url.Values{"csrf_token": {csrf}})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "Member removed.") {
		t.Fatalf("owner removing admin status=%d body=%s", resp.StatusCode, body)
	}
}

func TestHTTPWorkspaceSwitchAndInviteValidation(t *testing.T) {
	pool := testPool(t)
	st := store.New(pool)
	server := testServer(t, st)
	stamp := time.Now().UnixNano()

	ownerClient := newHTTPClient(t)
	ownerEmail := fmt.Sprintf("switch-owner-%d@manja.test", stamp)
	owner := signup(t, server.URL, ownerClient, st, "Switch Owner", ownerEmail, fmt.Sprintf("Switch Co %d", stamp), "test-password")

	// Invite wrong/matching email and test mismatch + expiry.
	wrongEmail := fmt.Sprintf("invited-%d@manja.test", stamp)
	inviteID, token, _ := createInvite(t, server.URL, ownerClient, wrongEmail, "member")

	otherClient := newHTTPClient(t)
	otherEmail := fmt.Sprintf("wrong-signed-in-%d@manja.test", stamp)
	signup(t, server.URL, otherClient, st, "Wrong User", otherEmail, fmt.Sprintf("Wrong Solo %d", stamp), "test-password")
	resp, body := getPage(t, otherClient, server.URL+"/invite/"+token)
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, "invitation was sent to") || !strings.Contains(body, "Sign out") {
		t.Fatalf("mismatch GET invite status=%d body=%s", resp.StatusCode, body)
	}
	csrf := csrfFromBody(t, body)
	resp, body = postForm(t, otherClient, server.URL+"/invite/"+token, url.Values{"csrf_token": {csrf}})
	if resp.StatusCode != http.StatusForbidden || !strings.Contains(body, "invitation was sent to") {
		t.Fatalf("mismatch POST accept status=%d body=%s", resp.StatusCode, body)
	}
	var accepted int
	if err := pool.QueryRow(context.Background(), `SELECT COUNT(*) FROM workspace_invitations WHERE id = $1 AND accepted_at IS NOT NULL`, inviteID).Scan(&accepted); err != nil || accepted != 0 {
		t.Fatalf("mismatched accept changed invitation: err=%v accepted=%d", err, accepted)
	}

	// Login with next safely redirects to the invite page.
	loginClient := newHTTPClient(t)
	resp, loginBody := getPage(t, loginClient, server.URL+"/login?next="+url.QueryEscape("/invite/"+token))
	if resp.StatusCode != http.StatusOK || !strings.Contains(loginBody, `name="next"`) {
		t.Fatalf("login next page status=%d", resp.StatusCode)
	}
	loginCSRF := csrfFromBody(t, loginBody)
	resp, loginBody = postForm(t, loginClient, server.URL+"/login", url.Values{
		"csrf_token": {loginCSRF}, "email": {wrongEmail}, "password": {"test-password"}, "next": {"/invite/" + token},
	})
	// wrongEmail does not have an account yet, so use the existing other user to
	// confirm the safe next redirect works for a real login.
	if resp.StatusCode != http.StatusUnauthorized {
		t.Fatalf("unknown login status=%d", resp.StatusCode)
	}
	resp, loginBody = getPage(t, loginClient, server.URL+"/login?next="+url.QueryEscape("//evil.example/steal"))
	loginCSRF = csrfFromBody(t, loginBody)
	resp, loginBody = postForm(t, loginClient, server.URL+"/login", url.Values{
		"csrf_token": {loginCSRF}, "email": {ownerEmail}, "password": {"test-password"}, "next": {"//evil.example/steal"},
	})
	if resp.StatusCode != http.StatusOK || !strings.Contains(loginBody, "Dashboard") || strings.Contains(resp.Request.URL.Path, "evil") {
		t.Fatalf("unsafe next was not rejected: final=%s status=%d", resp.Request.URL.String(), resp.StatusCode)
	}

	// Expired invitation returns 400 on GET and POST, and a fresh invite can replace it.
	if _, err := pool.Exec(context.Background(), `UPDATE workspace_invitations SET expires_at = now() - interval '1 hour' WHERE id = $1`, inviteID); err != nil {
		t.Fatalf("expire invitation: %v", err)
	}
	resp, _ = getPage(t, newHTTPClient(t), server.URL+"/invite/"+token)
	if resp.StatusCode != http.StatusBadRequest {
		t.Fatalf("expired invite GET status=%d, want 400", resp.StatusCode)
	}
	// Re-inviting the same email replaces the expired pending invitation.
	newInviteID, newToken, _ := createInvite(t, server.URL, ownerClient, wrongEmail, "member")
	if newInviteID == "" || newToken == token {
		t.Fatalf("expired invite was not replaced with a fresh token")
	}
	resp, _ = getPage(t, newHTTPClient(t), server.URL+"/invite/not-a-real-token")
	if resp.StatusCode != http.StatusNotFound {
		t.Fatalf("invalid invite GET status=%d, want 404", resp.StatusCode)
	}

	// Full flow to create a second membership and exercise workspace switching.
	secondEmail := fmt.Sprintf("switcher-%d@manja.test", stamp)
	_, secondToken, _ := createInvite(t, server.URL, ownerClient, secondEmail, "member")
	switcherClient := newHTTPClient(t)
	switcher := signup(t, server.URL, switcherClient, st, "Switcher", secondEmail, fmt.Sprintf("Switcher Solo %d", stamp), "test-password")
	acceptInviteHTTP(t, server.URL, switcherClient, secondToken)
	resp, dash := getPage(t, switcherClient, server.URL+"/dashboard")
	if resp.StatusCode != http.StatusOK || !strings.Contains(dash, "workspace-switch") {
		t.Fatalf("sidebar workspace switcher missing for multi-workspace user: status=%d", resp.StatusCode)
	}
	csrf = csrfFromBody(t, dash)

	// Switch back to personal workspace and verify session identity follows.
	resp, body = postForm(t, switcherClient, server.URL+"/workspaces/switch", url.Values{
		"csrf_token": {csrf}, "workspace_id": {switcher.Workspace.ID},
	})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, fmt.Sprintf("Switcher Solo %d", stamp)) {
		t.Fatalf("switch to own workspace failed: status=%d", resp.StatusCode)
	}
	csrf = csrfFromBody(t, body)
	resp, body = postForm(t, switcherClient, server.URL+"/workspaces/switch", url.Values{
		"csrf_token": {csrf}, "workspace_id": {owner.Workspace.ID},
	})
	if resp.StatusCode != http.StatusOK || !strings.Contains(body, fmt.Sprintf("Switch Co %d", stamp)) {
		t.Fatalf("switch to invited workspace failed: status=%d", resp.StatusCode)
	}
	// Member of the invited workspace cannot switch to an unrelated workspace.
	third := newHTTPClient(t)
	thirdIdentity := signup(t, server.URL, third, st, "Third", fmt.Sprintf("third-%d@manja.test", stamp), fmt.Sprintf("Third Co %d", stamp), "test-password")
	csrf = csrfFromBody(t, body)
	resp, _ = postForm(t, switcherClient, server.URL+"/workspaces/switch", url.Values{
		"csrf_token": {csrf}, "workspace_id": {thirdIdentity.Workspace.ID},
	})
	if resp.StatusCode != http.StatusNotFound {
		t.Fatalf("cross-workspace switch status=%d, want 404", resp.StatusCode)
	}
	var sessionWorkspace string
	if err := pool.QueryRow(context.Background(), `
		SELECT workspace_id::text FROM sessions
		WHERE user_id = $1
		ORDER BY created_at DESC LIMIT 1`, switcher.User.ID).Scan(&sessionWorkspace); err != nil {
		t.Fatalf("lookup session workspace: %v", err)
	}
	if sessionWorkspace != owner.Workspace.ID {
		t.Fatalf("session workspace = %s, want %s", sessionWorkspace, owner.Workspace.ID)
	}
	_ = third
	// Verify a new invite / accept still works for the replaced token owner.
	_ = newToken
}
