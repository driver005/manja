package web

import (
	"errors"
	"net/http"
	"net/url"
	"strings"
	"time"

	"github.com/driver005/manja/internal/store"
)

type TeamMemberView struct {
	store.TeamMember
	IsSelf        bool
	CanChangeRole bool
	CanRemove     bool
}

type TeamInvitationView struct {
	store.TeamInvitation
	CanRevoke bool
}

type TeamPage struct {
	Page
	Members           []TeamMemberView
	Invitations       []TeamInvitationView
	IsOwner           bool
	IsAdmin           bool
	CanManage         bool
	InviteEmail       string
	InviteRole        string
	InviteError       string
	ActionError       string
	NewInvitationURL  string
	NewInvitationMail string
}

type teamFormState struct {
	Email             string
	Role              string
	Error             string
	ActionError       string
	NewInvitationURL  string
	NewInvitationMail string
}

// requireRole wraps a handler so only callers with one of the given workspace
// roles may proceed. It assumes requireAuth already populated auth context.
func (s *Server) requireRole(roles ...string) func(http.HandlerFunc) http.HandlerFunc {
	allowed := make(map[string]bool, len(roles))
	for _, role := range roles {
		allowed[role] = true
	}
	return func(next http.HandlerFunc) http.HandlerFunc {
		return func(w http.ResponseWriter, r *http.Request) {
			auth, ok := authFrom(r)
			if !ok {
				http.Redirect(w, r, "/login", http.StatusSeeOther)
				return
			}
			if !allowed[auth.Identity.Role] {
				s.renderError(w, r, http.StatusForbidden, "You do not have permission", "Your workspace role does not allow this action.")
				return
			}
			next(w, r)
		}
	}
}

func (s *Server) teamIndex(w http.ResponseWriter, r *http.Request) {
	s.renderTeam(w, r, http.StatusOK, teamFormState{})
}

func (s *Server) renderTeam(w http.ResponseWriter, r *http.Request, status int, form teamFormState) {
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID

	members, err := s.store.ListTeamMembers(r.Context(), workspaceID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	invitations, err := s.store.ListTeamInvitations(r.Context(), workspaceID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}

	ownerCount := 0
	for _, member := range members {
		if member.Role == "owner" {
			ownerCount++
		}
	}

	memberViews := make([]TeamMemberView, 0, len(members))
	for _, member := range members {
		view := TeamMemberView{
			TeamMember: member,
			IsSelf:     member.UserID == auth.Identity.User.ID,
		}
		if store.UserCanManageRoles(auth.Identity.Role) && !view.IsSelf {
			if member.Role != "owner" || ownerCount > 1 {
				view.CanChangeRole = true
			}
		}
		if !view.IsSelf && store.UserCanRemoveMember(auth.Identity.Role, member.Role) {
			if member.Role != "owner" || ownerCount > 1 {
				view.CanRemove = true
			}
		}
		memberViews = append(memberViews, view)
	}

	invitationViews := make([]TeamInvitationView, 0, len(invitations))
	for _, invitation := range invitations {
		canRevoke := store.UserCanManageTeam(auth.Identity.Role) &&
			(auth.Identity.Role == "owner" || invitation.Role == "member")
		invitationViews = append(invitationViews, TeamInvitationView{
			TeamInvitation: invitation,
			CanRevoke:      canRevoke,
		})
	}

	if form.Role == "" {
		form.Role = "member"
	}

	page := s.page(r, "Team", "team")
	data := TeamPage{
		Page:              page,
		Members:           memberViews,
		Invitations:       invitationViews,
		IsOwner:           auth.Identity.Role == "owner",
		IsAdmin:           auth.Identity.Role == "admin",
		CanManage:         store.UserCanManageTeam(auth.Identity.Role),
		InviteEmail:       form.Email,
		InviteRole:        form.Role,
		InviteError:       form.Error,
		ActionError:       form.ActionError,
		NewInvitationURL:  form.NewInvitationURL,
		NewInvitationMail: form.NewInvitationMail,
	}
	s.render(w, r, status, "team", data)
}

func inviteURL(r *http.Request, token string) string {
	scheme := "http"
	if r.TLS != nil || strings.EqualFold(r.Header.Get("X-Forwarded-Proto"), "https") {
		scheme = "https"
	}
	host := r.Host
	if host == "" {
		host = "localhost"
	}
	return scheme + "://" + host + "/invite/" + url.PathEscape(token)
}

func (s *Server) teamInviteCreate(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	form := teamFormState{
		Email: strings.ToLower(clean(r.PostFormValue("email"))),
		Role:  strings.ToLower(clean(r.PostFormValue("role"))),
	}
	if form.Role == "" {
		form.Role = "member"
	}
	switch {
	case form.Email == "" || len(form.Email) > 254:
		form.Error = "Enter an email address to invite."
	case !validEmail(form.Email):
		form.Error = "Enter a valid email address."
	case !store.ValidInviteRole(form.Role):
		form.Error = "Choose either admin or member."
	}
	if form.Error != "" {
		s.renderTeam(w, r, http.StatusUnprocessableEntity, form)
		return
	}
	if !store.UserCanInviteRole(auth.Identity.Role, form.Role) {
		s.renderError(w, r, http.StatusForbidden, "You do not have permission", "Only workspace owners can invite admins.")
		return
	}

	created, err := s.store.CreateInvitation(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID, form.Email, form.Role)
	if err != nil {
		switch {
		case errors.Is(err, store.ErrAlreadyMember):
			form.Error = "That email already belongs to a workspace member."
			s.renderTeam(w, r, http.StatusUnprocessableEntity, form)
		case errors.Is(err, store.ErrInvitationExists):
			form.Error = "There is already a pending invitation for that email."
			s.renderTeam(w, r, http.StatusUnprocessableEntity, form)
		case errors.Is(err, store.ErrForbidden):
			s.renderError(w, r, http.StatusForbidden, "You do not have permission", "Your workspace role does not allow inviting that role.")
		case errors.Is(err, store.ErrInvalidRole):
			form.Error = "Choose either admin or member."
			s.renderTeam(w, r, http.StatusUnprocessableEntity, form)
		default:
			s.handleStoreError(w, r, err)
		}
		return
	}

	url := inviteURL(r, created.Token)
	flash := "Invitation created. Copy the link now — it is shown only once."
	if s.mailer != nil {
		subject := "You're invited to " + auth.Identity.Workspace.Name
		body := "You were invited to join " + auth.Identity.Workspace.Name + " on Manja CRM.\n\nAccept invitation: " + url + "\n\nThis link expires in 7 days."
		if err := s.mailer.Send(r.Context(), created.Email, subject, body); err == nil {
			flash = "Invitation created and emailed to " + created.Email + "."
		} else {
			s.logger.Error("send invite email", "error", err, "email", created.Email)
			flash = "Invitation created, but email delivery failed. Copy the link below."
		}
	}

	form = teamFormState{
		NewInvitationURL:  url,
		NewInvitationMail: created.Email,
	}
	s.renderTeamWithFlash(w, r, http.StatusOK, form, flash)
}

func (s *Server) renderTeamWithFlash(w http.ResponseWriter, r *http.Request, status int, form teamFormState, flash string) {
	// s.renderTeam builds Page from the request; inject the flash by temporarily
	// rendering through a query-free helper.
	auth, _ := authFrom(r)
	workspaceID := auth.Identity.Workspace.ID
	members, err := s.store.ListTeamMembers(r.Context(), workspaceID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	invitations, err := s.store.ListTeamInvitations(r.Context(), workspaceID)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	ownerCount := 0
	for _, member := range members {
		if member.Role == "owner" {
			ownerCount++
		}
	}
	memberViews := make([]TeamMemberView, 0, len(members))
	for _, member := range members {
		view := TeamMemberView{TeamMember: member, IsSelf: member.UserID == auth.Identity.User.ID}
		if store.UserCanManageRoles(auth.Identity.Role) && !view.IsSelf && (member.Role != "owner" || ownerCount > 1) {
			view.CanChangeRole = true
		}
		if !view.IsSelf && store.UserCanRemoveMember(auth.Identity.Role, member.Role) && (member.Role != "owner" || ownerCount > 1) {
			view.CanRemove = true
		}
		memberViews = append(memberViews, view)
	}
	invitationViews := make([]TeamInvitationView, 0, len(invitations))
	for _, invitation := range invitations {
		canRevoke := store.UserCanManageTeam(auth.Identity.Role) &&
			(auth.Identity.Role == "owner" || invitation.Role == "member")
		invitationViews = append(invitationViews, TeamInvitationView{TeamInvitation: invitation, CanRevoke: canRevoke})
	}
	page := s.page(r, "Team", "team")
	page.Flash = flash
	if form.Role == "" {
		form.Role = "member"
	}
	s.render(w, r, status, "team", TeamPage{
		Page:              page,
		Members:           memberViews,
		Invitations:       invitationViews,
		IsOwner:           auth.Identity.Role == "owner",
		IsAdmin:           auth.Identity.Role == "admin",
		CanManage:         store.UserCanManageTeam(auth.Identity.Role),
		InviteEmail:       form.Email,
		InviteRole:        form.Role,
		InviteError:       form.Error,
		ActionError:       form.ActionError,
		NewInvitationURL:  form.NewInvitationURL,
		NewInvitationMail: form.NewInvitationMail,
	})
}

func (s *Server) teamInviteRevoke(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	err := s.store.RevokeInvitation(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID, r.PathValue("id"))
	if err != nil {
		s.handleTeamActionError(w, r, err)
		return
	}
	redirectFlash(w, r, "/team", "Invitation revoked.")
}

func (s *Server) teamMemberRole(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	role := strings.ToLower(clean(r.PostFormValue("role")))
	err := s.store.UpdateMemberRole(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID, r.PathValue("id"), role)
	if err != nil {
		s.handleTeamActionError(w, r, err)
		return
	}
	redirectFlash(w, r, "/team", "Member role updated.")
}

func (s *Server) teamMemberRemove(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	err := s.store.RemoveMember(r.Context(), auth.Identity.Workspace.ID, auth.Identity.User.ID, r.PathValue("id"))
	if err != nil {
		s.handleTeamActionError(w, r, err)
		return
	}
	redirectFlash(w, r, "/team", "Member removed.")
}

func (s *Server) handleTeamActionError(w http.ResponseWriter, r *http.Request, err error) {
	switch {
	case errors.Is(err, store.ErrNotFound), errors.Is(err, store.ErrInvitationNotFound):
		s.notFound(w, r)
	case errors.Is(err, store.ErrForbidden):
		s.renderError(w, r, http.StatusForbidden, "You do not have permission", "Your workspace role does not allow this action.")
	case errors.Is(err, store.ErrLastOwner):
		s.renderError(w, r, http.StatusUnprocessableEntity, "Cannot change the last owner", "Every workspace must keep at least one owner.")
	case errors.Is(err, store.ErrCannotRemoveSelf):
		s.renderError(w, r, http.StatusUnprocessableEntity, "Cannot remove yourself", "Ask another workspace owner to remove your membership.")
	case errors.Is(err, store.ErrInvalidRole):
		s.renderError(w, r, http.StatusBadRequest, "Invalid role", "Choose either admin or member.")
	default:
		s.handleStoreError(w, r, err)
	}
}

func (s *Server) workspaceSwitch(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, _ := authFrom(r)
	workspaceID := clean(r.PostFormValue("workspace_id"))
	if workspaceID == "" {
		s.renderError(w, r, http.StatusBadRequest, "Choose a workspace", "Select a workspace to switch to.")
		return
	}
	if err := s.store.SetSessionWorkspace(r.Context(), auth.Session.ID, auth.Identity.User.ID, workspaceID); err != nil {
		if errors.Is(err, store.ErrNotFound) {
			s.renderError(w, r, http.StatusNotFound, "Workspace not found", "You are not a member of that workspace.")
			return
		}
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/dashboard", "Workspace switched.")
}

type InvitePage struct {
	Title         string
	Theme         string
	Flash         string
	CSRFToken     string
	Error         string
	Token         string
	WorkspaceName string
	InvitedEmail  string
	Role          string
	ExpiresAt     time.Time
	SignedIn      bool
	Mismatch      bool
	UserName      string
	UserEmail     string
	LoginURL      string
	SignupURL     string
}

func (s *Server) renderInvite(w http.ResponseWriter, r *http.Request, status int, invite store.InvitationDetails, token, message string) {
	auth, signedIn := authFrom(r)
	data := InvitePage{
		Title:         "Join " + invite.WorkspaceName,
		Theme:         s.themeFromRequest(r),
		CSRFToken:     s.csrfToken(w, r),
		Error:         message,
		Token:         token,
		WorkspaceName: invite.WorkspaceName,
		InvitedEmail:  invite.Email,
		Role:          invite.Role,
		ExpiresAt:     invite.ExpiresAt,
		SignedIn:      signedIn,
		LoginURL:      "/login?next=" + url.QueryEscape("/invite/"+token),
		SignupURL:     "/signup?next=" + url.QueryEscape("/invite/"+token),
	}
	if signedIn {
		data.UserName = auth.Identity.User.Name
		data.UserEmail = auth.Identity.User.Email
		data.Mismatch = !strings.EqualFold(strings.TrimSpace(auth.Identity.User.Email), strings.TrimSpace(invite.Email))
	}
	s.render(w, r, status, "invite", data)
}

func (s *Server) renderInviteTokenError(w http.ResponseWriter, r *http.Request, token string, err error) bool {
	switch {
	case errors.Is(err, store.ErrInvitationExpired):
		s.renderError(w, r, http.StatusBadRequest, "Invitation expired", "This invitation link has expired. Ask a workspace owner or admin to send a new one.")
		return true
	case errors.Is(err, store.ErrInvitationNotFound):
		s.renderError(w, r, http.StatusNotFound, "Invitation not found", "This invitation link is invalid or has been revoked.")
		return true
	case errors.Is(err, store.ErrInvitationAlreadyAccepted):
		s.renderError(w, r, http.StatusNotFound, "Invitation already used", "This invitation has already been accepted.")
		return true
	default:
		return false
	}
}

func (s *Server) invitePage(w http.ResponseWriter, r *http.Request) {
	token := r.PathValue("token")
	invite, err := s.store.InvitationByToken(r.Context(), token)
	if err != nil {
		if s.renderInviteTokenError(w, r, token, err) {
			return
		}
		s.handleStoreError(w, r, err)
		return
	}
	s.renderInvite(w, r, http.StatusOK, invite, token, "")
}

func (s *Server) inviteAccept(w http.ResponseWriter, r *http.Request) {
	token := r.PathValue("token")
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	auth, ok := authFrom(r)
	if !ok {
		http.Redirect(w, r, "/login?next="+url.QueryEscape("/invite/"+token), http.StatusSeeOther)
		return
	}

	details, err := s.store.AcceptInvitation(r.Context(), token, auth.Identity.User.ID, auth.Identity.User.Email)
	if err != nil {
		switch {
		case errors.Is(err, store.ErrInvitationEmailMismatch):
			invite, loadErr := s.store.InvitationByToken(r.Context(), token)
			if loadErr != nil {
				if s.renderInviteTokenError(w, r, token, loadErr) {
					return
				}
				s.handleStoreError(w, r, loadErr)
				return
			}
			s.renderInvite(w, r, http.StatusForbidden, invite, token,
				"This invitation was sent to "+invite.Email+". Sign out and sign in with that email address to accept it.")
		case errors.Is(err, store.ErrInvitationExpired):
			s.renderError(w, r, http.StatusBadRequest, "Invitation expired", "This invitation link has expired. Ask a workspace owner or admin to send a new one.")
		case errors.Is(err, store.ErrInvitationNotFound):
			s.renderError(w, r, http.StatusNotFound, "Invitation not found", "This invitation link is invalid or has been revoked.")
		case errors.Is(err, store.ErrInvitationAlreadyAccepted):
			s.renderError(w, r, http.StatusNotFound, "Invitation already used", "This invitation has already been accepted.")
		case errors.Is(err, store.ErrAlreadyMember):
			redirectFlash(w, r, "/dashboard", "You are already a member of this workspace.")
		default:
			s.handleStoreError(w, r, err)
		}
		return
	}

	if err := s.store.SetSessionWorkspace(r.Context(), auth.Session.ID, auth.Identity.User.ID, details.WorkspaceID); err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/dashboard", "You joined "+details.WorkspaceName+".")
}
