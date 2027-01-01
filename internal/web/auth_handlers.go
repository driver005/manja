package web

import (
	"errors"
	"net/http"
	"net/mail"
	"net/url"
	"strings"
	"time"

	"github.com/driver005/manja/internal/auth"
	"github.com/driver005/manja/internal/store"
)

// safeNext returns a local path suitable for post-login redirects, or "" for
// anything that could leave the site (absolute URLs, protocol-relative paths,
// backslashes, or control characters).
func safeNext(raw string) string {
	raw = strings.TrimSpace(raw)
	if raw == "" || !strings.HasPrefix(raw, "/") || strings.HasPrefix(raw, "//") {
		return ""
	}
	if strings.ContainsAny(raw, "\\\r\n\t") {
		return ""
	}
	parsed, err := url.Parse(raw)
	if err != nil || parsed.Scheme != "" || parsed.Host != "" {
		return ""
	}
	if !strings.HasPrefix(parsed.Path, "/") || strings.HasPrefix(parsed.Path, "//") {
		return ""
	}
	return raw
}

func nextDestination(r *http.Request) string {
	if next := safeNext(r.PostFormValue("next")); next != "" {
		return next
	}
	return "/dashboard"
}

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
	next := safeNext(r.URL.Query().Get("next"))
	if _, ok := authFrom(r); ok {
		http.Redirect(w, r, nextOrDashboard(next), http.StatusSeeOther)
		return
	}
	data := AuthPage{
		Title:     "Sign in",
		CSRFToken: s.csrfToken(w, r),
		Theme:     s.themeFromRequest(r),
		Flash:     r.URL.Query().Get("flash"),
		ShowDemo:  s.demoAvailable(r),
		Next:      next,
	}
	s.render(w, r, http.StatusOK, "login", data)
}

func nextOrDashboard(next string) string {
	if safeNext(next) != "" {
		return next
	}
	return "/dashboard"
}

func (s *Server) renderLoginError(w http.ResponseWriter, r *http.Request, status int, email, message, next string) {
	data := AuthPage{
		Title:     "Sign in",
		CSRFToken: s.csrfToken(w, r),
		Theme:     s.themeFromRequest(r),
		Error:     message,
		Email:     email,
		ShowDemo:  s.demoAvailable(r),
		Next:      safeNext(next),
	}
	s.render(w, r, status, "login", data)
}

func (s *Server) forgotPasswordPage(w http.ResponseWriter, r *http.Request) {
	data := AuthPage{Title: "Reset password", CSRFToken: s.csrfToken(w, r), Theme: s.themeFromRequest(r), Flash: r.URL.Query().Get("flash")}
	s.render(w, r, http.StatusOK, "forgot_password", data)
}

func (s *Server) forgotPasswordPost(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.render(w, r, http.StatusBadRequest, "forgot_password", AuthPage{Title: "Reset password", CSRFToken: s.csrfToken(w, r), Theme: s.themeFromRequest(r), Error: "Your session expired. Refresh and try again."})
		return
	}
	email := strings.ToLower(clean(r.PostFormValue("email")))
	if !validEmail(email) {
		s.render(w, r, http.StatusUnprocessableEntity, "forgot_password", AuthPage{Title: "Reset password", CSRFToken: s.csrfToken(w, r), Theme: s.themeFromRequest(r), Error: "Enter a valid email address.", Email: email})
		return
	}
	token, _, err := s.store.CreatePasswordReset(r.Context(), email, time.Hour)
	if err == nil {
		link := s.baseURLForRequest(r) + "/reset-password?token=" + url.QueryEscape(token)
		if s.mailer != nil {
			body := "Reset your Manja CRM password:\n\n" + link + "\n\nThis link expires in 1 hour. If you didn't request this, ignore this email."
			if sendErr := s.mailer.Send(r.Context(), email, "Reset your Manja CRM password", body); sendErr != nil {
				s.logger.Error("send password reset email", "error", sendErr, "email", email)
			}
		} else {
			s.logger.Info("password reset link (mailer disabled)", "email", email, "link", link)
		}
	} else if !errors.Is(err, store.ErrNotFound) {
		s.handleStoreError(w, r, err)
		return
	}
	redirectFlash(w, r, "/login", "If an account exists for that email, a password reset link was sent.")
}

func (s *Server) resetPasswordPage(w http.ResponseWriter, r *http.Request) {
	token := clean(r.URL.Query().Get("token"))
	data := AuthPage{Title: "Choose a new password", CSRFToken: s.csrfToken(w, r), Theme: s.themeFromRequest(r), Token: token}
	if token == "" { data.Error = "Reset link is missing or invalid." }
	s.render(w, r, http.StatusOK, "reset_password", data)
}

func (s *Server) resetPasswordPost(w http.ResponseWriter, r *http.Request) {
	if !s.validCSRF(w, r) {
		s.render(w, r, http.StatusBadRequest, "reset_password", AuthPage{Title: "Choose a new password", CSRFToken: s.csrfToken(w, r), Theme: s.themeFromRequest(r), Error: "Your session expired. Refresh and try again."})
		return
	}
	token := clean(r.PostFormValue("token"))
	password := r.PostFormValue("password")
	confirm := r.PostFormValue("confirm_password")
	page := AuthPage{Title: "Choose a new password", CSRFToken: s.csrfToken(w, r), Theme: s.themeFromRequest(r), Token: token}
	switch {
	case token == "":
		page.Error = "Reset link is missing or invalid."
	case auth.ValidatePassword(password) != nil:
		page.Error = "Password must be at least 8 characters."
	case password != confirm:
		page.Error = "Passwords do not match."
	}
	if page.Error != "" {
		s.render(w, r, http.StatusUnprocessableEntity, "reset_password", page)
		return
	}
	hash, err := auth.HashPassword(password)
	if err != nil { s.handleStoreError(w, r, err); return }
	if err := s.store.ConsumePasswordReset(r.Context(), token, hash); err != nil {
		if errors.Is(err, store.ErrNotFound) {
			page.Error = "This reset link is invalid or expired."
			s.render(w, r, http.StatusUnprocessableEntity, "reset_password", page)
			return
		}
		s.handleStoreError(w, r, err); return
	}
	redirectFlash(w, r, "/login", "Password updated. Sign in with your new password.")
}

func (s *Server) baseURLForRequest(r *http.Request) string {
	if s.configuredBaseURL != "" { return s.configuredBaseURL }
	scheme := "http"
	if r.TLS != nil || strings.EqualFold(r.Header.Get("X-Forwarded-Proto"), "https") { scheme = "https" }
	host := r.Host
	if host == "" { host = "localhost" }
	return scheme + "://" + host
}

func (s *Server) loginPost(w http.ResponseWriter, r *http.Request) {
	next := safeNext(r.PostFormValue("next"))
	if _, ok := authFrom(r); ok {
		http.Redirect(w, r, nextOrDashboard(next), http.StatusSeeOther)
		return
	}
	if !s.validCSRF(w, r) {
		s.renderLoginError(w, r, http.StatusBadRequest, "", "Your session expired. Refresh the page and try again.", next)
		return
	}
	email := strings.ToLower(clean(r.PostFormValue("email")))
	password := r.PostFormValue("password")
	if email == "" || password == "" {
		s.renderLoginError(w, r, http.StatusUnprocessableEntity, email, "Enter your email and password.", next)
		return
	}

	identity, passwordHash, err := s.store.LoginIdentity(r.Context(), email)
	if err != nil && !errors.Is(err, store.ErrNotFound) {
		s.handleStoreError(w, r, err)
		return
	}
	if err != nil || !auth.VerifyPassword(password, passwordHash) {
		s.renderLoginError(w, r, http.StatusUnauthorized, email, "Incorrect email or password.", next)
		return
	}

	token, session, err := s.store.CreateSession(r.Context(), identity.User.ID, identity.Workspace.ID, s.sessionTTL)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	s.setSession(w, token, session.ExpiresAt.Unix())
	http.Redirect(w, r, nextOrDashboard(next), http.StatusSeeOther)
}

func (s *Server) signupPage(w http.ResponseWriter, r *http.Request) {
	next := safeNext(r.URL.Query().Get("next"))
	if _, ok := authFrom(r); ok {
		http.Redirect(w, r, nextOrDashboard(next), http.StatusSeeOther)
		return
	}
	data := AuthPage{
		Title:     "Create your workspace",
		CSRFToken: s.csrfToken(w, r),
		Theme:     s.themeFromRequest(r),
		IsSignup:  true,
		Next:      next,
	}
	s.render(w, r, http.StatusOK, "signup", data)
}

func (s *Server) renderSignupError(w http.ResponseWriter, r *http.Request, status int, name, email, workspace, message, next string) {
	data := AuthPage{
		Title:     "Create your workspace",
		CSRFToken: s.csrfToken(w, r),
		Theme:     s.themeFromRequest(r),
		IsSignup:  true,
		Error:     message,
		Name:      name,
		Email:     email,
		Workspace: workspace,
		Next:      safeNext(next),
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
	next := safeNext(r.PostFormValue("next"))
	if _, ok := authFrom(r); ok {
		http.Redirect(w, r, nextOrDashboard(next), http.StatusSeeOther)
		return
	}
	if !s.validCSRF(w, r) {
		s.renderSignupError(w, r, http.StatusBadRequest, "", "", "", "Your session expired. Refresh the page and try again.", next)
		return
	}
	name := clean(r.PostFormValue("name"))
	email := strings.ToLower(clean(r.PostFormValue("email")))
	workspace := clean(r.PostFormValue("workspace"))
	password := r.PostFormValue("password")

	switch {
	case name == "" || len([]rune(name)) > 120:
		s.renderSignupError(w, r, http.StatusUnprocessableEntity, name, email, workspace, "Enter your full name (up to 120 characters).", next)
		return
	case workspace == "" || len([]rune(workspace)) > 120:
		s.renderSignupError(w, r, http.StatusUnprocessableEntity, name, email, workspace, "Enter a workspace name (up to 120 characters).", next)
		return
	case !validEmail(email) || len(email) > 254:
		s.renderSignupError(w, r, http.StatusUnprocessableEntity, name, email, workspace, "Enter a valid email address.", next)
		return
	case auth.ValidatePassword(password) != nil:
		s.renderSignupError(w, r, http.StatusUnprocessableEntity, name, email, workspace, "Password must be at least 8 characters.", next)
		return
	case len(password) > 256:
		s.renderSignupError(w, r, http.StatusUnprocessableEntity, name, email, workspace, "Password is too long.", next)
		return
	}

	hash, err := auth.HashPassword(password)
	if err != nil {
		s.handleStoreError(w, r, err)
		return
	}
	identity, err := s.store.CreateAccount(r.Context(), name, email, hash, workspace)
	if errors.Is(err, store.ErrEmailTaken) {
		s.renderSignupError(w, r, http.StatusConflict, name, email, workspace, "An account with this email already exists. Try signing in instead.", next)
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
	if next != "" {
		http.Redirect(w, r, next, http.StatusSeeOther)
		return
	}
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
