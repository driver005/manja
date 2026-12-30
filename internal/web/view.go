package web

import "github.com/driver005/manja/internal/store"

type AuthView struct {
	Name      string
	Email     string
	Workspace string
	Role      string
	Initials  string
}

// Page carries the fields shared by every authenticated layout.
type Page struct {
	Title     string
	Active    string
	CSRFToken string
	Auth      *AuthView
	Flash     string
}

type AuthPage struct {
	Title     string
	CSRFToken string
	Error     string
	Flash     string
	IsSignup  bool
	ShowDemo  bool
	Name      string
	Email     string
	Workspace string
}

type ErrorPage struct {
	Title   string
	Message string
	Code    string
}

type DashboardPage struct {
	Page
	Dashboard store.Dashboard
	Greeting  string
	Today     string
}

type CompaniesPage struct {
	Page
	Companies []store.Company
	Search    string
	Sort      string
	Total     int
}

type CompanyForm struct {
	Name        string
	Domain      string
	Industry    string
	Employees   int
	City        string
	Country     string
	Description string
}

type CompanyFormPage struct {
	Page
	Form      CompanyForm
	Errors    map[string]string
	IsEdit    bool
	ActionURL string
	CancelURL string
}

type CompanyPage struct {
	Page
	Company       store.Company
	People        []store.Person
	Opportunities []store.Opportunity
	Notes         []store.Note
	Activities    []store.Activity
	NoteError     string
}

type PeoplePage struct {
	Page
	People []store.Person
	Search string
	Sort   string
	Total  int
}

type PersonForm struct {
	FirstName   string
	LastName    string
	Email       string
	Phone       string
	JobTitle    string
	CompanyID   string
	City        string
	Country     string
	Description string
}

type PersonFormPage struct {
	Page
	Form      PersonForm
	Errors    map[string]string
	IsEdit    bool
	ActionURL string
	CancelURL string
	Companies []store.Option
}

type PersonPage struct {
	Page
	Person        store.Person
	Opportunities []store.Opportunity
	Notes         []store.Note
	Activities    []store.Activity
	NoteError     string
}

type OpportunityForm struct {
	Name        string
	CompanyID   string
	ContactID   string
	StageID     string
	Amount      string
	Currency    string
	CloseDate   string
	Description string
}

type OpportunityFormPage struct {
	Page
	Form       OpportunityForm
	Errors     map[string]string
	IsEdit     bool
	ActionURL  string
	CancelURL  string
	Stages     []store.Stage
	Companies  []store.Option
	People     []store.Option
	Currencies []string
}

type OpportunityPage struct {
	Page
	Opportunity store.Opportunity
	Stages      []store.Stage
	Notes       []store.Note
	Activities  []store.Activity
	NoteError   string
	StageError  string
}

type BoardColumn struct {
	Stage         store.Stage
	Opportunities []store.Opportunity
}

type OpportunitiesPage struct {
	Page
	Opportunities []store.Opportunity
	Columns       []BoardColumn
	Stages        []store.Stage
	Search        string
	View          string
	Total         int
	TotalValue    float64
}

type TaskForm struct {
	Title       string
	Description string
	DueDate     string
	RelatedTo   string
}

type TasksPage struct {
	Page
	Tasks         []store.Task
	Counts        store.TaskCounts
	Status        string
	Search        string
	Form          TaskForm
	Errors        map[string]string
	Companies     []store.Option
	People        []store.Option
	Opportunities []store.Option
	Today         string
}

type SettingsPage struct {
	Page
	AccountName   string
	AccountEmail  string
	WorkspaceName string
	WorkspaceSlug string
	Role          string
	Stages        []store.Stage
	ProfileError  string
	StageError    string
	StageName     string
	StageColor    string
	Colors        []string
}
