package seed

import (
	"context"
	"errors"
	"fmt"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/driver005/manja/internal/store"
)

const (
	DemoEmail    = "demo@manja.app"
	DemoPassword = "manja-demo"
)

// Demo creates a realistic workspace once. Calling it again is a no-op.
func Demo(ctx context.Context, pool *pgxpool.Pool, st *store.Store, passwordHash string) (bool, error) {
	identity, err := st.CreateAccount(ctx, "Jordan Lee", DemoEmail, passwordHash, "Northstar Labs")
	if errors.Is(err, store.ErrEmailTaken) {
		return false, nil
	}
	if err != nil {
		return false, err
	}
	ws := identity.Workspace.ID
	actor := identity.User.ID

	stages, err := st.ListStages(ctx, ws)
	if err != nil {
		return false, err
	}
	stageID := make(map[string]string, len(stages))
	for _, stage := range stages {
		stageID[stage.Name] = stage.ID
	}

	companyIDs := map[string]string{}
	companies := []struct {
		Key string
		In  store.CompanyInput
	}{
		{"acme", store.CompanyInput{Name: "Acme Robotics", Domain: "acmerobotics.io", Industry: "Robotics", Employees: 240, City: "San Francisco", Country: "United States", Description: "Autonomous warehouse robotics for high-volume logistics operators."}},
		{"lumen", store.CompanyInput{Name: "Lumen Health", Domain: "lumenhealth.com", Industry: "Healthcare", Employees: 85, City: "Austin", Country: "United States", Description: "Patient engagement platform used by regional clinics and care networks."}},
		{"fjord", store.CompanyInput{Name: "Fjord Analytics", Domain: "fjordanalytics.no", Industry: "Software", Employees: 45, City: "Oslo", Country: "Norway", Description: "Maritime logistics intelligence for North Sea freight operators."}},
		{"solace", store.CompanyInput{Name: "Solace Coffee", Domain: "solacecoffee.co", Industry: "Retail", Employees: 32, City: "Portland", Country: "United States", Description: "Specialty coffee group with eight neighborhood locations."}},
		{"meridian", store.CompanyInput{Name: "Meridian Capital", Domain: "meridiancap.com", Industry: "Financial Services", Employees: 120, City: "New York", Country: "United States", Description: "Boutique investment firm focused on climate and industrial technology."}},
		{"halcyon", store.CompanyInput{Name: "Halcyon Energy", Domain: "halcyonenergy.com", Industry: "Energy", Employees: 310, City: "Copenhagen", Country: "Denmark", Description: "Offshore wind developer and operator across Northern Europe."}},
		{"kite", store.CompanyInput{Name: "Studio Kite", Domain: "studiokite.design", Industry: "Creative Services", Employees: 12, City: "Lisbon", Country: "Portugal", Description: "Independent brand and product studio for climate-tech companies."}},
		{"atlas", store.CompanyInput{Name: "Atlas Freight", Domain: "atlasfreight.io", Industry: "Logistics", Employees: 560, City: "Rotterdam", Country: "Netherlands", Description: "European freight network specialising in port-to-door container moves."}},
	}
	for _, c := range companies {
		id, err := st.CreateCompany(ctx, ws, actor, c.In)
		if err != nil {
			return false, fmt.Errorf("seed company %s: %w", c.Key, err)
		}
		companyIDs[c.Key] = id
	}

	peopleIDs := map[string]string{}
	people := []struct {
		Key string
		In  store.PersonInput
	}{
		{"maya", store.PersonInput{FirstName: "Maya", LastName: "Chen", Email: "maya.chen@acmerobotics.io", Phone: "+1 415 555 0142", JobTitle: "VP, Operations", CompanyID: companyIDs["acme"], City: "San Francisco", Country: "United States", Description: "Owns warehouse automation rollout and vendor selection."}},
		{"daniel", store.PersonInput{FirstName: "Daniel", LastName: "Okafor", Email: "daniel.okafor@acmerobotics.io", Phone: "+1 415 555 0177", JobTitle: "Head of Procurement", CompanyID: companyIDs["acme"], City: "San Francisco", Country: "United States", Description: "Commercial lead for renewals and master service agreements."}},
		{"sofia", store.PersonInput{FirstName: "Sofia", LastName: "Ramirez", Email: "sofia.ramirez@lumenhealth.com", Phone: "+1 512 555 0118", JobTitle: "Chief Operating Officer", CompanyID: companyIDs["lumen"], City: "Austin", Country: "United States", Description: "Executive sponsor for the patient portal programme."}},
		{"ethan", store.PersonInput{FirstName: "Ethan", LastName: "Brooks", Email: "ethan.brooks@lumenhealth.com", Phone: "+1 512 555 0163", JobTitle: "Director of IT", CompanyID: companyIDs["lumen"], City: "Austin", Country: "United States", Description: "Technical evaluator and security review owner."}},
		{"ingrid", store.PersonInput{FirstName: "Ingrid", LastName: "Solberg", Email: "ingrid@fjordanalytics.no", Phone: "+47 22 555 0190", JobTitle: "Chief Executive Officer", CompanyID: companyIDs["fjord"], City: "Oslo", Country: "Norway", Description: "Co-founder, previously head of data at a Nordic shipping group."}},
		{"jonas", store.PersonInput{FirstName: "Jonas", LastName: "Berg", Email: "jonas@fjordanalytics.no", Phone: "+47 22 555 0114", JobTitle: "Chief Technology Officer", CompanyID: companyIDs["fjord"], City: "Oslo", Country: "Norway", Description: "Leads platform architecture and data partnerships."}},
		{"nora", store.PersonInput{FirstName: "Nora", LastName: "Lindqvist", Email: "nora@solacecoffee.co", Phone: "+1 503 555 0126", JobTitle: "Founder", CompanyID: companyIDs["solace"], City: "Portland", Country: "United States", Description: "Founded Solace in 2018; active in every store opening."}},
		{"marcus", store.PersonInput{FirstName: "Marcus", LastName: "Reed", Email: "marcus.reed@meridiancap.com", Phone: "+1 212 555 0155", JobTitle: "Partner", CompanyID: companyIDs["meridian"], City: "New York", Country: "United States", Description: "Deal partner for climate and industrial investments."}},
		{"priya", store.PersonInput{FirstName: "Priya", LastName: "Nair", Email: "priya.nair@meridiancap.com", Phone: "+1 212 555 0192", JobTitle: "VP, Growth", CompanyID: companyIDs["meridian"], City: "New York", Country: "United States", Description: "Runs portfolio value creation and reporting."}},
		{"lucas", store.PersonInput{FirstName: "Lucas", LastName: "Moreau", Email: "lucas.moreau@halcyonenergy.com", Phone: "+45 33 555 0188", JobTitle: "Facilities Director", CompanyID: companyIDs["halcyon"], City: "Copenhagen", Country: "Denmark", Description: "Operational lead for offshore service hubs."}},
		{"clara", store.PersonInput{FirstName: "Clara", LastName: "Mendes", Email: "clara@studiokite.design", Phone: "+351 21 555 0134", JobTitle: "Creative Director", CompanyID: companyIDs["kite"], City: "Lisbon", Country: "Portugal", Description: "Brand strategist and co-owner."}},
		{"tom", store.PersonInput{FirstName: "Tom", LastName: "de Vries", Email: "tom.devries@atlasfreight.io", Phone: "+31 10 555 0140", JobTitle: "Logistics Manager", CompanyID: companyIDs["atlas"], City: "Rotterdam", Country: "Netherlands", Description: "Dispatch operations lead for the Benelux corridor."}},
		{"grace", store.PersonInput{FirstName: "Grace", LastName: "Park", Email: "grace.park@atlasfreight.io", Phone: "+31 10 555 0175", JobTitle: "Chief Financial Officer", CompanyID: companyIDs["atlas"], City: "Rotterdam", Country: "Netherlands", Description: "CFO and executive sponsor for operations technology."}},
	}
	for _, p := range people {
		id, err := st.CreatePerson(ctx, ws, actor, p.In)
		if err != nil {
			return false, fmt.Errorf("seed person %s: %w", p.Key, err)
		}
		peopleIDs[p.Key] = id
	}

	today := time.Now()
	dateOnly := func(days int) *time.Time {
		d := today.AddDate(0, 0, days)
		date := time.Date(d.Year(), d.Month(), d.Day(), 0, 0, 0, 0, time.UTC)
		return &date
	}

	oppIDs := map[string]string{}
	opportunities := []struct {
		Key string
		In  store.OpportunityInput
	}{
		{"acme_fleet", store.OpportunityInput{Name: "Acme fleet expansion", CompanyID: companyIDs["acme"], ContactID: peopleIDs["maya"], StageID: stageID["Qualified"], Amount: 185000, Currency: "USD", CloseDate: dateOnly(21), Description: "Expansion from two pilot sites to eleven distribution centres across the West Coast."}},
		{"acme_renewal", store.OpportunityInput{Name: "Acme pilot renewal", CompanyID: companyIDs["acme"], ContactID: peopleIDs["daniel"], StageID: stageID["Closed Won"], Amount: 48000, Currency: "USD", CloseDate: dateOnly(-10), Description: "Annual renewal for the original two-site automation pilot."}},
		{"lumen_portal", store.OpportunityInput{Name: "Lumen patient portal rollout", CompanyID: companyIDs["lumen"], ContactID: peopleIDs["sofia"], StageID: stageID["Proposal"], Amount: 92000, Currency: "USD", CloseDate: dateOnly(30), Description: "White-glove rollout to 24 clinics with SSO and HL7 integration."}},
		{"lumen_analytics", store.OpportunityInput{Name: "Lumen analytics add-on", CompanyID: companyIDs["lumen"], ContactID: peopleIDs["ethan"], StageID: stageID["Negotiation"], Amount: 36500, Currency: "USD", CloseDate: dateOnly(12), Description: "Population health dashboards and quarterly outcomes reporting."}},
		{"fjord_platform", store.OpportunityInput{Name: "Fjord data platform", CompanyID: companyIDs["fjord"], ContactID: peopleIDs["ingrid"], StageID: stageID["Proposal"], Amount: 145000, Currency: "USD", CloseDate: dateOnly(45), Description: "Multi-year platform licence with vessel telemetry ingestion."}},
		{"fjord_onboarding", store.OpportunityInput{Name: "Fjord onboarding services", CompanyID: companyIDs["fjord"], ContactID: peopleIDs["jonas"], StageID: stageID["New"], Amount: 24000, Currency: "USD", CloseDate: dateOnly(60), Description: "Implementation sprint covering data migration and team training."}},
		{"solace_upgrade", store.OpportunityInput{Name: "Solace multi-site upgrade", CompanyID: companyIDs["solace"], ContactID: peopleIDs["nora"], StageID: stageID["New"], Amount: 58000, Currency: "USD", CloseDate: dateOnly(38), Description: "Point-of-sale refresh for eight locations plus central inventory reporting."}},
		{"meridian_workspace", store.OpportunityInput{Name: "Meridian advisory workspace", CompanyID: companyIDs["meridian"], ContactID: peopleIDs["marcus"], StageID: stageID["Negotiation"], Amount: 210000, Currency: "USD", CloseDate: dateOnly(18), Description: "Secure deal workspace for 45 investment professionals with audit history."}},
		{"meridian_reporting", store.OpportunityInput{Name: "Meridian portfolio reporting", CompanyID: companyIDs["meridian"], ContactID: peopleIDs["priya"], StageID: stageID["Qualified"], Amount: 64000, Currency: "USD", CloseDate: dateOnly(35), Description: "Automated quarterly reporting across the climate fund portfolio."}},
		{"halcyon_wind", store.OpportunityInput{Name: "Halcyon wind farm rollout", CompanyID: companyIDs["halcyon"], ContactID: peopleIDs["lucas"], StageID: stageID["Proposal"], Amount: 320000, Currency: "USD", CloseDate: dateOnly(52), Description: "Site operations module for three offshore wind farms."}},
		{"kite_retainer", store.OpportunityInput{Name: "Studio Kite annual retainer", CompanyID: companyIDs["kite"], ContactID: peopleIDs["clara"], StageID: stageID["Closed Won"], Amount: 18500, Currency: "USD", CloseDate: dateOnly(-5), Description: "Ongoing brand and product design retainer, billed monthly."}},
		{"atlas_dispatch", store.OpportunityInput{Name: "Atlas dispatch modernisation", CompanyID: companyIDs["atlas"], ContactID: peopleIDs["tom"], StageID: stageID["Qualified"], Amount: 275000, Currency: "USD", CloseDate: dateOnly(40), Description: "Replace legacy dispatch tooling across 14 European terminals."}},
		{"atlas_sensors", store.OpportunityInput{Name: "Atlas warehouse sensors", CompanyID: companyIDs["atlas"], ContactID: peopleIDs["grace"], StageID: stageID["Closed Lost"], Amount: 88000, Currency: "USD", CloseDate: dateOnly(-20), Description: "Pilot for yard visibility sensors. Lost to an incumbent vendor on price."}},
	}
	for _, o := range opportunities {
		id, err := st.CreateOpportunity(ctx, ws, actor, o.In)
		if err != nil {
			return false, fmt.Errorf("seed opportunity %s: %w", o.Key, err)
		}
		oppIDs[o.Key] = id
	}

	notes := []struct {
		RelType, RelID, Body string
	}{
		{"company", companyIDs["acme"], "Maya confirmed the board approved the fleet expansion budget. Legal review starts next week; procurement wants a mutual DPA before signature."},
		{"opportunity", oppIDs["acme_fleet"], "Site survey at the Fresno hub is complete. Their ops team flagged two dock layouts that need custom sensor mounting."},
		{"opportunity", oppIDs["lumen_portal"], "Security questionnaire returned with no major findings. Ethan is waiting on our updated SOC 2 report before scheduling the technical deep dive."},
		{"person", peopleIDs["sofia"], "Prefers a short weekly written update over another recurring call. Copy Ethan on anything related to security."},
		{"company", companyIDs["meridian"], "Procurement wants annual billing with a quarterly true-up for seat count. Marcus is aligned on the number, legal is reviewing the security addendum."},
		{"opportunity", oppIDs["fjord_platform"], "Ingrid wants a phased rollout: two vessels in Q1, the rest after the ice season. Asked for a customer reference in maritime logistics."},
		{"company", companyIDs["atlas"], "Grace is open to revisiting after the incumbent contract renews in six months. Keep the dispatch modernisation thread warm."},
	}
	for _, n := range notes {
		if _, err := st.CreateNote(ctx, ws, actor, n.RelType, n.RelID, n.Body); err != nil {
			return false, fmt.Errorf("seed note: %w", err)
		}
	}

	tasks := []struct {
		In   store.TaskInput
		Done bool
	}{
		{In: store.TaskInput{Title: "Send updated proposal to Maya Chen", Description: "Include the revised eleven-site pricing table and implementation timeline.", DueDate: dateOnly(1), RelatedType: "opportunity", RelatedID: oppIDs["acme_fleet"]}},
		{In: store.TaskInput{Title: "Follow up on Lumen security review", Description: "Share the SOC 2 bridge letter and confirm a time for the technical deep dive.", DueDate: dateOnly(2), RelatedType: "opportunity", RelatedID: oppIDs["lumen_portal"]}},
		{In: store.TaskInput{Title: "Prepare QBR deck for Meridian", Description: "Pull adoption metrics from the pilot workspace and outline the annual plan.", DueDate: dateOnly(4), RelatedType: "company", RelatedID: companyIDs["meridian"]}},
		{In: store.TaskInput{Title: "Call Sofia about rollout timeline", Description: "Confirm clinic go-live sequencing before the steering committee meets.", DueDate: dateOnly(-2), RelatedType: "opportunity", RelatedID: oppIDs["lumen_portal"]}},
		{In: store.TaskInput{Title: "Review Atlas contract redlines", Description: "Legal flagged liability caps and data residency. Send a consolidated response.", DueDate: dateOnly(6), RelatedType: "opportunity", RelatedID: oppIDs["atlas_dispatch"]}},
		{In: store.TaskInput{Title: "Confirm Acme pilot kickoff", Description: "Book the room and send the onboarding checklist.", DueDate: dateOnly(-4), RelatedType: "company", RelatedID: companyIDs["acme"]}, Done: true},
		{In: store.TaskInput{Title: "Send thank-you note to Clara", Description: "Reference the launch timeline she shared for the new brand system.", DueDate: dateOnly(-6), RelatedType: "person", RelatedID: peopleIDs["clara"]}, Done: true},
	}
	for _, task := range tasks {
		id, err := st.CreateTask(ctx, ws, actor, task.In)
		if err != nil {
			return false, fmt.Errorf("seed task: %w", err)
		}
		if task.Done {
			if _, err := st.ToggleTask(ctx, ws, actor, id); err != nil {
				return false, fmt.Errorf("complete seed task: %w", err)
			}
		}
	}

	// Spread activity timestamps across the last two weeks so the feed reads naturally.
	if _, err := pool.Exec(ctx, `
		UPDATE activities
		SET created_at = now() - (random() * interval '13 days') - interval '5 minutes'
		WHERE workspace_id = $1`, ws); err != nil {
		return false, fmt.Errorf("backdate seed activities: %w", err)
	}
	return true, nil
}
