package web

import (
	"errors"
	"net/http"
	"net/mail"
	"strings"
	"time"

	"github.com/driver005/manja/internal/auth"
	"github.com/driver005/manja/internal/store"
)

func (s *Server) setSession(w http.ResponseWriter, token string, expiresAtUnix int64) {
	cookie := &http.Cookie{
		Name:     sessionCookie,
		Value:    token,
		Path:     "/",
		HttpOnly: true,
		Secure:   s.cookieSecure,
		SameSite: http.SameSiteLaxMode,
		Expires:  time.Unix(expiresAtUnix, 0),
		MaxAge:   int(s.sessionTTL.Seconds()),
	}
	http.SetCookie(w, cookie)
}

func (s *Server) clearSession(w http.ResponseWriter) {
	http.SetCookie(w, &http.Cookie{
		Name:     sessionCookie,
		Value:    "",
		Path:     "/",
		HttpOnly: true,
		Secure:   s.cookieSecure,
		SameSite: http.SameSiteLaxMode,
		MaxAge:   -1,
	})
}

func (s *Server) demoAvailable(r *http.Request) bool {
	exists, err := s.store.UserExists(r.Context(), "demo@manja.app")
	return err == nil && exists
}

func (s *Server) loginPage(w http.ResponseWriter, r *http.Request) {
	if _, ok := authFrom(r); ok {
		http.Redirect(w, r, "/dashboard", http.StatusSeeOther)
		return
	}
	data := AuthPage{
		Title:     "Sign in",
		CSRFToken: s.csrfToken(w, r),
		Flash:     r.URL.Query().Get("flash"),
		ShowDemo:  s.demoAvailable(r),
	}
	s.render(w, r, http.StatusOK, "login", data)
}

func (s *Server) renderLoginError(w http.ResponseWriter, r *http.Request, status int, email, message string) {
	data := AuthPage{
		Title:     "Sign in",
		CSRFToken: s.csrfToken(w, r),
		Error:     message,
		Email:     email,
		ShowDemo:  s.demoAvailable(r),
	}
	s.render(w, r, status, "login", data)
}

func (s *Server) loginPost(w http.ResponseWriter, r *http.Request) {
	if _, ok := authFrom(r); ok {
		http.Redirect(w, r, "/dashboard", http.StatusSeeOther)
		return
	}
	if !s.validCSRF(w, r) {
		s.renderLoginError(w, r, http.StatusBadRequest, "", "Your session expired. Refresh the page and try again.")
		return
	}
	email := strings.ToLower(clean(r.PostFormValue("email")))
	password := r.PostFormValue("password")
	if email == "" || password == "" {
		s.renderLoginError(w, r, http.StatusUnprocessableEntity, email, "Enter your email and password.")
		return
	}

	identity, passwordHash, err := s.store.LoginIdentity(r.Context(), email)
	if err != nil && !errors.Is(err, store.ErrNotFound) {
		s.handleStoreError(w, r, err)
		return
	}
	if err != nil || !auth.VerifyPassword(password, passwordHash) {
		s.renderLoginError(w, r, http.StatusUnauthorized, email, "Incorrect email or password.")
		return
	}

	token, session, err := s.store.CreateSession(r.Context(), identity.User.ID, identity.Workspace.ID, s.sessionTTL)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	s.setSession(w, token, session.ExpiresAt.Unix())
	http.Redirect(w, r, "/dashboard", http.StatusSeeOther)
}

func (s *Server) signupPage(w http.ResponseWriter, r *http.Request) {
	if _, ok := authFrom(r); ok {
		http.Redirect(w, r, "/dashboard", http.StatusSeeOther)
		return
	}
	data := AuthPage{
		Title:     "Create your workspace",
		CSRFToken: s.csrfToken(w, r),
		IsSignup:  true,
	}
	s.render(w, r, http.StatusOK, "signup", data)
}

func (s *Server) renderSignupError(w http.ResponseWriter, r *http.Request, status int, name, email, workspace, message string) {
	data := AuthPage{
		Title:     "Create your workspace",
		CSRFToken: s.csrfToken(w, r),
		IsSignup:  true,
		Error:     message,
		Name:      name,
		Email:     email,
		Workspace: workspace,
	}
	s.render(w, r, status, "signup", data)
}

func validEmail(value string) bool {
	address, err := mail.ParseAddress(value)
	if err != nil || address.Address != value {
		return false
	}
	at := strings.LastIndex(value, "@")
	return at > 0 && strings.Contains(value[at+1:], ".") && !strings.ContainsAny(value, " \t\r\n")
}

func (s *Server) signupPost(w http.ResponseWriter, r *http.Request) {
	if _, ok := authFrom(r); ok {
		http.Redirect(w, r, "/dashboard", http.StatusSeeOther)
		return
	}
	if !s.validCSRF(w, r) {
		s.renderSignupError(w, r, http.StatusBadRequest, "", "", "", "Your session expired. Refresh the page and try again.")
		return
	}
	name := clean(r.PostFormValue("name"))
	email := strings.ToLower(clean(r.PostFormValue("email")))
	workspace := clean(r.PostFormValue("workspace"))
	password := r.PostFormValue("password")

	switch {
	case name == "" || len([]rune(name)) > 120:
		s.renderSignupError(w, r, http.StatusUnprocessableEntity, name, email, workspace, "Enter your full name (up to 120 characters).")
		return
	case workspace == "" || len([]rune(workspace)) > 120:
		s.renderSignupError(w, r, http.StatusUnprocessableEntity, name, email, workspace, "Enter a workspace name (up to 120 characters).")
		return
	case !validEmail(email) || len(email) > 254:
		s.renderSignupError(w, r, http.StatusUnprocessableEntity, name, email, workspace, "Enter a valid email address.")
		return
	case auth.ValidatePassword(password) != nil:
		s.renderSignupError(w, r, http.StatusUnprocessableEntity, name, email, workspace, "Password must be at least 8 characters.")
		return
	case len(password) > 256:
		s.renderSignupError(w, r, http.StatusUnprocessableEntity, name, email, workspace, "Password is too long.")
		return
	}

	hash, err := auth.HashPassword(password)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	identity, err := s.store.CreateAccount(r.Context(), name, email, hash, workspace)
	if errors.Is(err, store.ErrEmailTaken) {
		s.renderSignupError(w, r, http.StatusConflict, name, email, workspace, "An account with this email already exists. Try signing in instead.")
		return
	}
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	token, session, err := s.store.CreateSession(r.Context(), identity.User.ID, identity.Workspace.ID, s.sessionTTL)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	s.setSession(w, token, session.ExpiresAt.Unix())
	redirectFlash(w, r, "/dashboard", "Welcome to Manja CRM. Your workspace is ready.")
}

func (s *Server) logoutPost(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.renderError(w, r, http.StatusBadRequest, "Request expired", "Refresh the page and try again.")
		return
	}
	if cookie, err := r.Cookie(sessionCookie); err == nil && cookie.Value != "" {
		_ = s.store.DeleteSession(r.Context(), cookie.Value)
	}
	s.clearSession(w)
	redirectFlash(w, r, "/login", "You have been signed out.")
}
