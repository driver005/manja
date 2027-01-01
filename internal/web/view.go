package web

import (
	"html/template"
	"time"

	"github.com/driver005/manja/internal/store"
	"github.com/driver005/manja/pkg/extension"
)

type AuthView struct {
	Name      string
	Email     string
	Workspace string
	Role      string
	Initials  string
}

// Page carries the fields shared by every authenticated layout.
type Page struct {
	Title              string
	Active             string
	CSRFToken          string
	Theme              string
	Auth               *AuthView
	Flash              string
	Path               string
	ExtensionNav       []extension.NavItem
	Workspaces         []store.WorkspaceMembership
	CurrentWorkspaceID string
	SavedViews         []store.SavedViewLink
	SavedViewPath      string
	SavedViewID        string
	SavedViewName      string
	SavedViewFilters   []string
}

type ExtensionSetting struct {
	ID          string
	Name        string
	Description string
	Version     string
	Enabled     bool
}

type RenderedWidget struct {
	ID, ExtensionID, Title, Subtitle string
	Size                             extension.WidgetSize
	Body                             template.HTML
}

type AuthPage struct {
	Title     string
	CSRFToken string
	Theme     string
	Error     string
	Flash     string
	IsSignup  bool
	ShowDemo  bool
	Name      string
	Email     string
	Workspace string
	Next      string
	Token     string
}

type ErrorPage struct {
	Title   string
	Message string
	Code    string
}

// WebSocketConfig carries client-side WebSocket settings for templates.
type WebSocketConfig struct {
	URL   string
	Token string
}

type DashboardPage struct {
	Page
	Dashboard store.Dashboard
	Greeting  string
	Today     string
	Widgets   []RenderedWidget
}

type AnalyticsPage struct {
	Page
	Pipeline            store.PipelineAnalytics
	Revenue             store.RevenueAnalytics
	Funnel              []store.ConversionFunnel
	TopCompanies        []store.TopCompany
	TopPerformers       []store.TopPerformer
	RecentActivityCount int
	OverdueTasks        int
}

type AuditPage struct {
	Page
	Events  []store.AuditEvent
	Total   int
	Filters store.AuditEventFilter
	Actors  []struct {
		ID   string
		Name string
	}
	EntityTypes []string
	Actions     []string
	PageNum     int
	PageSize    int
}

type ReportingPage struct {
	Page
	Reports    []store.ReportDefinition
	RecentRuns []store.ReportRun
}

type ReportRunPage struct {
	Page
	Run        store.ReportRun
	Definition store.ReportDefinition
	Reports    []store.ReportDefinition
	RecentRuns []store.ReportRun
}

type CompanyGroup struct {
	Label     string
	Companies []store.Company
}

type CompaniesPage struct {
	Page
	Companies []store.Company
	Groups    []CompanyGroup
	Search    string
	Sort      string
	GroupBy   string
	Industry  string
	City      string
	Country   string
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

type CustomFieldInput struct {
	Key       string
	Label     string
	FieldType string
	Options   []string
	Value     string
	Checked   bool
	Error     string
}

type CustomFieldView struct {
	Key    string
	Label  string
	Value  string
	IsBool bool
	IsTrue bool
}

type CustomFieldGroup struct {
	EntityType  string
	EntityLabel string
	Fields      []store.CustomFieldDefinition
}

type CompanyFormPage struct {
	Page
	Form         CompanyForm
	Errors       map[string]string
	IsEdit       bool
	ActionURL    string
	CancelURL    string
	CustomFields []CustomFieldInput
}

type CompanyPage struct {
	Page
	Company       store.Company
	People        []store.Person
	Opportunities []store.Opportunity
	Notes         []store.Note
	Activities    []store.Activity
	Attachments   []store.Attachment
	Interactions  []store.Interaction
	NoteError     string
	CustomFields  []CustomFieldView
}

type PersonGroup struct {
	Label  string
	People []store.Person
}

type PeoplePage struct {
	Page
	People  []store.Person
	Groups  []PersonGroup
	Search  string
	Sort    string
	GroupBy string
	JobTitle string
	City     string
	Country  string
	Total   int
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
	Form         PersonForm
	Errors       map[string]string
	IsEdit       bool
	ActionURL    string
	CancelURL    string
	Companies    []store.Option
	CustomFields []CustomFieldInput
}

type PersonPage struct {
	Page
	Person        store.Person
	Opportunities []store.Opportunity
	Notes         []store.Note
	Activities    []store.Activity
	Attachments   []store.Attachment
	Interactions  []store.Interaction
	NoteError     string
	CustomFields  []CustomFieldView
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
	Form         OpportunityForm
	Errors       map[string]string
	IsEdit       bool
	ActionURL    string
	CancelURL    string
	Stages       []store.Stage
	Companies    []store.Option
	People       []store.Option
	Currencies   []string
	CustomFields []CustomFieldInput
}

type OpportunityPage struct {
	Page
	Opportunity  store.Opportunity
	Stages       []store.Stage
	Notes        []store.Note
	Activities   []store.Activity
	Attachments  []store.Attachment
	Interactions []store.Interaction
	NoteError    string
	StageError   string
	CustomFields []CustomFieldView
}

type BoardColumn struct {
	Stage         store.Stage
	Opportunities []store.Opportunity
}

type CalendarDay struct {
	Date          time.Time
	Day           int
	InMonth       bool
	IsToday       bool
	Opportunities []store.Opportunity
}

type CalendarView struct {
	Weeks        [][]CalendarDay
	MonthLabel   string
	PrevMonth    string
	NextMonth    string
	CurrentMonth string
	Undated      []store.Opportunity
}

type OpportunityGroup struct {
	Label         string
	Opportunities []store.Opportunity
}

type OpportunitiesPage struct {
	Page
	Opportunities []store.Opportunity
	Groups        []OpportunityGroup
	Columns       []BoardColumn
	Stages        []store.Stage
	Search        string
	View          string
	GroupBy       string
	Status        string
	Total         int
	TotalValue    float64
	Calendar      CalendarView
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

type SearchPage struct {
	Query         string
	Companies     []store.Company
	People        []store.Person
	Opportunities []store.Opportunity
	CustomObjects []store.CustomObjectHit
	Total         int
}

type ImportPage struct {
	Page
	Entity    string
	Plural    string
	Columns   []ImportColumn
	Errors    []string
	ActionURL string
	SampleURL string
	BackURL   string
	History   []store.Activity
}

type ImportHistoryPage struct {
	Page
	Items      []store.Activity
	FilterType string
}

type SettingsForm struct {
	AccountName   string
	WorkspaceName string
	ProfileError  string
	StageName     string
	StageColor    string
	StageError    string
	FieldEntity   string
	FieldLabel    string
	FieldType     string
	FieldOptions  string
	FieldError    string
}

type SettingsPage struct {
	Page
	AccountName       string
	AccountEmail      string
	WorkspaceName     string
	WorkspaceSlug     string
	Role              string
	Stages            []store.Stage
	ProfileError      string
	StageError        string
	StageName         string
	StageColor        string
	Colors            []string
	Extensions        []ExtensionSetting
	CustomFieldGroups []CustomFieldGroup
	FieldEntity       string
	FieldLabel        string
	FieldType         string
	FieldOptions      string
	FieldError        string
}

type NotificationsPage struct {
	Page
	Notifications []store.Notification
	UnreadCount   int
	UnreadOnly    bool
}

type SSOPage struct {
	Page
	Providers     []store.SSOProvider
	ProviderType  string
	Name          string
	IssuerURL     string
	ClientID      string
	ClientSecret  string
	Scopes        string
	IdPEntityID   string
	IdPSSOURL     string
	IdPCert       string
	SPEntityID    string
	AutoProvision bool
	DefaultRole   string
	EditID        string
	Error         string
}

type ProviderSyncPage struct {
	Page
	Providers           []store.SyncProvider
	ProviderType        string
	Name                string
	Host                string
	Port                string
	Username            string
	Password            string
	UseTLS              bool
	Mailbox             string
	CalendarURL         string
	SyncIntervalMinutes string
	Enabled             bool
	Error               string
}

type SlackTeamsPage struct {
	Page
	Configs                []store.SlackTeamsConfig
	ProviderType           string
	Name                   string
	WebhookURL             string
	BotToken               string
	ChannelID              string
	Enabled                bool
	NotifyOnNewCompany     bool
	NotifyOnNewPerson      bool
	NotifyOnNewOpportunity bool
	NotifyOnStageChange    bool
	NotifyOnTaskDue        bool
	NotifyOnNoteAdded      bool
	EditID                 string
	Error                  string
}

type BillingPage struct {
	Page
	Subscription    store.WorkspaceSubscription
	HasSubscription bool
	Plans           []store.BillingPlan
	UsageUsers      int
	UsageCompanies  int
	UsageOpps       int
}
