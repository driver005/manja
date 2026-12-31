package store

import (
	"context"
	"crypto/rand"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
	"github.com/jackc/pgx/v5/pgxpool"
)

var (
	ErrNotFound   = errors.New("not found")
	ErrEmailTaken = errors.New("email already registered")
)

// Store owns all PostgreSQL access. Every domain query is scoped by workspace.
type Store struct {
	pool *pgxpool.Pool
}

func New(pool *pgxpool.Pool) *Store { return &Store{pool: pool} }

func (s *Store) Ping(ctx context.Context) error { return s.pool.Ping(ctx) }

type Workspace struct {
	ID        string
	Name      string
	Slug      string
	CreatedAt time.Time
}

type User struct {
	ID        string
	Email     string
	Name      string
	CreatedAt time.Time
}

type Identity struct {
	User      User
	Workspace Workspace
	Role      string
}

type Session struct {
	ID          string
	UserID      string
	WorkspaceID string
	CSRFToken   string
	ExpiresAt   time.Time
}

type Stage struct {
	ID               string
	Name             string
	Position         int
	Color            string
	IsWon            bool
	IsLost           bool
	OpportunityCount int
	TotalValue       float64
}

type Option struct {
	ID   string
	Name string
}

type Company struct {
	ID           string
	Name         string
	Domain       string
	Industry     string
	Employees    int
	City         string
	Country      string
	Description  string
	CustomFields map[string]any
	CreatedAt    time.Time
	UpdatedAt    time.Time
	PeopleCount  int
	OpenPipeline float64
}

type Person struct {
	ID           string
	FirstName    string
	LastName     string
	Email        string
	Phone        string
	JobTitle     string
	CompanyID    string
	CompanyName  string
	City         string
	Country      string
	Description  string
	CustomFields map[string]any
	CreatedAt    time.Time
	UpdatedAt    time.Time
}

func (p Person) FullName() string {
	return strings.TrimSpace(p.FirstName + " " + p.LastName)
}

type Opportunity struct {
	ID           string
	Name         string
	CompanyID    string
	CompanyName  string
	ContactID    string
	ContactName  string
	StageID      string
	StageName    string
	StageColor   string
	StageIsWon   bool
	StageIsLost  bool
	OwnerID      string
	OwnerName    string
	Amount       float64
	Currency     string
	CloseDate    *time.Time
	Description  string
	CustomFields map[string]any
	CreatedAt    time.Time
	UpdatedAt    time.Time
	ClosedAt     *time.Time
}

type Note struct {
	ID            string
	Body          string
	AuthorID      string
	AuthorName    string
	CompanyID     string
	PersonID      string
	OpportunityID string
	CreatedAt     time.Time
}

type Task struct {
	ID           string
	Title        string
	Description  string
	Status       string
	DueDate      *time.Time
	AssigneeID   string
	AssigneeName string
	RelatedType  string
	RelatedID    string
	RelatedName  string
	CreatedAt    time.Time
	CompletedAt  *time.Time
}

type Activity struct {
	ID        string
	Type      string
	Summary   string
	ActorName string
	CreatedAt time.Time
}

type AuditEvent struct {
	ID             string
	WorkspaceID    string
	ActorID        string
	ActorName      string
	Action         string
	EntityType     string
	EntityID       string
	EntityName     string
	BeforeSnapshot map[string]any
	AfterSnapshot  map[string]any
	IPAddress      string
	UserAgent      string
	CreatedAt      time.Time
}

type AuditEventFilter struct {
	ActorID    string
	EntityType string
	Action     string
	DateFrom   string
	DateTo     string
	Search     string
}

type Interaction struct {
	ID              string
	WorkspaceID     string
	EntityType      string
	EntityID        string
	InteractionType string
	Direction       string
	Subject         string
	Body            string
	FromAddress     string
	ToAddress       string
	OccurredAt      time.Time
	DurationMinutes *int
	Provider        string
	ExternalID      string
	CreatedBy       string
	CreatedByName   string
	CreatedAt       time.Time
}

type Attachment struct {
	ID             string
	WorkspaceID    string
	EntityType     string
	EntityID       string
	FileName       string
	ContentType    string
	FileSize       int64
	UploadedBy     string
	UploadedByName string
	CreatedAt      time.Time
}

type DashboardStats struct {
	OpenPipeline      float64
	WonThisQuarter    float64
	Companies         int
	People            int
	OpenOpportunities int
	OpenTasks         int
	OverdueTasks      int
}

type Dashboard struct {
	Stats          DashboardStats
	Stages         []Stage
	RecentOpps     []Opportunity
	RecentActivity []Activity
	UpcomingTasks  []Task
}

type PipelineStageStats struct {
	StageID    string
	StageName  string
	StageColor string
	IsWon      bool
	IsLost     bool
	Count      int
	TotalValue float64
	AvgValue   float64
}

type PipelineAnalytics struct {
	Stages      []PipelineStageStats
	TotalOpen   int
	TotalWon    int
	TotalLost   int
	TotalValue  float64
	AvgDealSize float64
	WinRate     float64
	LossRate    float64
}

type RevenueByMonth struct {
	Month     string
	WonCount  int
	WonValue  float64
	LostCount int
	LostValue float64
}

type RevenueAnalytics struct {
	Months            []RevenueByMonth
	TotalWonValue     float64
	TotalLostValue    float64
	AvgMonthlyRevenue float64
}

type ConversionFunnel struct {
	Stage          string
	Count          int
	ConversionRate float64
}

type ActivityStats struct {
	Type  string
	Count int
}

type TopCompany struct {
	CompanyID   string
	CompanyName string
	OpenDeals   int
	TotalValue  float64
	WonDeals    int
}

type TopPerformer struct {
	OwnerID    string
	OwnerName  string
	OpenDeals  int
	WonDeals   int
	TotalValue float64
	WinRate    float64
}

type AnalyticsSummary struct {
	Pipeline            PipelineAnalytics
	Revenue             RevenueAnalytics
	Funnel              []ConversionFunnel
	TopCompanies        []TopCompany
	TopPerformers       []TopPerformer
	RecentActivityCount int
	OverdueTasks        int
}
type querier interface {
	Exec(ctx context.Context, sql string, arguments ...any) (pgconn.CommandTag, error)
	Query(ctx context.Context, sql string, args ...any) (pgx.Rows, error)
	QueryRow(ctx context.Context, sql string, args ...any) pgx.Row
}

func randomToken(n int) (string, error) {
	buf := make([]byte, n)
	if _, err := rand.Read(buf); err != nil {
		return "", fmt.Errorf("generate random token: %w", err)
	}
	return base64.RawURLEncoding.EncodeToString(buf), nil
}

func slugify(value string) string {
	var b strings.Builder
	lastDash := false
	for _, r := range strings.ToLower(strings.TrimSpace(value)) {
		switch {
		case r >= 'a' && r <= 'z', r >= '0' && r <= '9':
			b.WriteRune(r)
			lastDash = false
		case !lastDash && b.Len() > 0:
			b.WriteByte('-')
			lastDash = true
		}
	}
	return strings.Trim(b.String(), "-")
}

func relationColumn(relationType string) (string, error) {
	switch relationType {
	case "company":
		return "company_id", nil
	case "person":
		return "person_id", nil
	case "opportunity":
		return "opportunity_id", nil
	default:
		return "", fmt.Errorf("unknown relation type %q", relationType)
	}
}

func nullableID(id string) any {
	if id == "" {
		return nil
	}
	return id
}

func customFieldsParam(fields map[string]any) ([]byte, error) {
	if fields == nil {
		fields = map[string]any{}
	}
	raw, err := json.Marshal(fields)
	if err != nil {
		return nil, fmt.Errorf("encode custom fields: %w", err)
	}
	return raw, nil
}

func decodeCustomFields(raw []byte) (map[string]any, error) {
	fields := map[string]any{}
	if len(raw) == 0 {
		return fields, nil
	}
	if err := json.Unmarshal(raw, &fields); err != nil {
		return nil, fmt.Errorf("decode custom fields: %w", err)
	}
	if fields == nil {
		fields = map[string]any{}
	}
	return fields, nil
}

func isUniqueViolation(err error) bool {
	var pgErr *pgconn.PgError
	return errors.As(err, &pgErr) && pgErr.Code == "23505"
}

func isForeignKeyViolation(err error) bool {
	var pgErr *pgconn.PgError
	return errors.As(err, &pgErr) && pgErr.Code == "23503"
}

// relationTargets verifies that a related record exists in the workspace and
// returns the matching activity/note columns.
func relationTargets(ctx context.Context, q querier, workspaceID, relationType, relationID string) (companyID, personID, opportunityID string, err error) {
	switch relationType {
	case "company":
		err = q.QueryRow(ctx, `SELECT id::text FROM companies WHERE id = $1 AND workspace_id = $2 AND archived_at IS NULL`, relationID, workspaceID).Scan(&companyID)
	case "person":
		err = q.QueryRow(ctx, `SELECT id::text FROM people WHERE id = $1 AND workspace_id = $2 AND archived_at IS NULL`, relationID, workspaceID).Scan(&personID)
	case "opportunity":
		err = q.QueryRow(ctx, `SELECT id::text FROM opportunities WHERE id = $1 AND workspace_id = $2 AND archived_at IS NULL`, relationID, workspaceID).Scan(&opportunityID)
	default:
		return "", "", "", fmt.Errorf("unknown relation type %q", relationType)
	}
	if errors.Is(err, pgx.ErrNoRows) {
		return "", "", "", ErrNotFound
	}
	if err != nil {
		return "", "", "", err
	}
	return companyID, personID, opportunityID, nil
}

func logActivity(ctx context.Context, q querier, workspaceID, actorID, activityType, summary, companyID, personID, opportunityID string) error {
	_, err := q.Exec(ctx, `
		INSERT INTO activities (workspace_id, actor_id, type, summary, company_id, person_id, opportunity_id)
		VALUES ($1, $2, $3, $4, $5, $6, $7)`,
		workspaceID, nullableID(actorID), activityType, summary,
		nullableID(companyID), nullableID(personID), nullableID(opportunityID),
	)
	if err != nil {
		return fmt.Errorf("log activity: %w", err)
	}
	return nil
}

type SSOProvider struct {
	ID             string
	WorkspaceID    string
	ProviderType   string
	Name           string
	Enabled        bool
	IssuerURL      string
	ClientID       string
	ClientSecret   string
	Scopes         string
	IdPEntityID    string
	IdPSSOURL      string
	IdPCertificate string
	SPEntityID     string
	AutoProvision  bool
	DefaultRole    string
	CreatedAt      time.Time
	UpdatedAt      time.Time
}

type SSOIdentity struct {
	ID          string
	WorkspaceID string
	UserID      string
	ProviderID  string
	ExternalID  string
	Email       string
	Name        string
	CreatedAt   time.Time
	UpdatedAt   time.Time
}

type SyncProvider struct {
	ID                  string
	WorkspaceID         string
	ProviderType        string
	Name                string
	Enabled             bool
	Host                string
	Port                int
	Username            string
	Password            string
	UseTLS              bool
	Mailbox             string
	CalendarURL         string
	SyncIntervalMinutes int
	LastSyncAt          time.Time
	LastSyncStatus      string
	LastSyncError       string
	SyncCursor          string
	CreatedAt           time.Time
	UpdatedAt           time.Time
}

type SyncedMessage struct {
	ID            string
	WorkspaceID   string
	ProviderID    string
	ExternalID    string
	Subject       string
	FromAddress   string
	ToAddress     string
	BodyPreview   string
	OccurredAt    time.Time
	InteractionID string
	CreatedAt     time.Time
}

type SyncedEvent struct {
	ID            string
	WorkspaceID   string
	ProviderID    string
	ExternalID    string
	Title         string
	Description   string
	StartTime     time.Time
	EndTime       time.Time
	Location      string
	Attendees     string
	InteractionID string
	CreatedAt     time.Time
}

type BillingPlan struct {
	ID               string
	Name             string
	Slug             string
	PriceCents       int
	BillingInterval  string
	MaxUsers         int
	MaxCompanies     int
	MaxOpportunities int
	Features         []string
	IsActive         bool
	CreatedAt        time.Time
}

type WorkspaceSubscription struct {
	ID                            string
	WorkspaceID                   string
	PlanID                        string
	Plan                          BillingPlan
	Status                        string
	TrialEndsAt                   *time.Time
	CurrentPeriodStart            time.Time
	CurrentPeriodEnd              time.Time
	CanceledAt                    *time.Time
	PaymentProvider               string
	PaymentProviderSubscriptionID string
	CreatedAt                     time.Time
	UpdatedAt                     time.Time
}

type UsageRecord struct {
	ID          string
	WorkspaceID string
	Metric      string
	Value       int
	RecordedAt  time.Time
}

type SlackTeamsConfig struct {
	ID                     string
	WorkspaceID            string
	ProviderType           string
	Name                   string
	Enabled                bool
	WebhookURL             string
	BotToken               string
	ChannelID              string
	NotifyOnNewCompany     bool
	NotifyOnNewPerson      bool
	NotifyOnNewOpportunity bool
	NotifyOnStageChange    bool
	NotifyOnTaskDue        bool
	NotifyOnNoteAdded      bool
	LastNotificationAt     time.Time
	CreatedAt              time.Time
	UpdatedAt              time.Time
}

type SlackTeamsMessage struct {
	ID                string
	WorkspaceID       string
	ConfigID          string
	Channel           string
	MessageType       string
	Content           string
	ExternalMessageID string
	Status            string
	ErrorMessage      string
	CreatedAt         time.Time
}

type ReportDefinition struct {
	ID            string
	WorkspaceID   string
	Name          string
	Description   string
	ReportType    string
	Config        map[string]any
	Schedule      string
	Enabled       bool
	CreatedBy     string
	CreatedByName string
	CreatedAt     time.Time
	UpdatedAt     time.Time
}

type ReportRun struct {
	ID           string
	WorkspaceID  string
	ReportID     string
	ReportName   string
	Status       string
	Result       map[string]any
	ErrorMessage string
	StartedAt    *time.Time
	CompletedAt  *time.Time
	CreatedAt    time.Time
}

type ReportFilter struct {
	ReportType string
	CreatedBy  string
}
