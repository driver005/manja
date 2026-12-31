package store

import (
	"context"
	"fmt"
	"time"
)

func (s *Store) GetPipelineAnalytics(ctx context.Context, workspaceID string) (PipelineAnalytics, error) {
	var pa PipelineAnalytics
	rows, err := s.pool.Query(ctx, `
		SELECT ps.id::text, ps.name, ps.color, ps.is_won, ps.is_lost,
		       COUNT(o.id)::int, COALESCE(SUM(o.amount), 0)::float8
		FROM pipeline_stages ps
		LEFT JOIN opportunities o ON o.stage_id = ps.id AND o.workspace_id = $1 AND o.archived_at IS NULL
		WHERE ps.workspace_id = $1
		GROUP BY ps.id
		ORDER BY ps.position, ps.created_at`, workspaceID)
	if err != nil {
		return pa, fmt.Errorf("pipeline analytics: %w", err)
	}
	defer rows.Close()

	pa.Stages = make([]PipelineStageStats, 0)
	for rows.Next() {
		var st PipelineStageStats
		if err := rows.Scan(&st.StageID, &st.StageName, &st.StageColor, &st.IsWon, &st.IsLost, &st.Count, &st.TotalValue); err != nil {
			return pa, err
		}
		if st.Count > 0 {
			st.AvgValue = st.TotalValue / float64(st.Count)
		}
		pa.Stages = append(pa.Stages, st)
		if err := rows.Err(); err != nil {
			return pa, err
		}
		if st.IsWon {
			pa.TotalWon += st.Count
		} else if st.IsLost {
			pa.TotalLost += st.Count
		} else {
			pa.TotalOpen += st.Count
			pa.TotalValue += st.TotalValue
		}
	}
	if pa.TotalOpen > 0 {
		pa.AvgDealSize = pa.TotalValue / float64(pa.TotalOpen)
	}
	totalClosed := pa.TotalWon + pa.TotalLost
	if totalClosed > 0 {
		pa.WinRate = float64(pa.TotalWon) / float64(totalClosed) * 100
		pa.LossRate = float64(pa.TotalLost) / float64(totalClosed) * 100
	}
	return pa, nil
}

func (s *Store) GetRevenueAnalytics(ctx context.Context, workspaceID string, months int) (RevenueAnalytics, error) {
	if months <= 0 {
		months = 12
	}
	var ra RevenueAnalytics
	// build month list
	now := time.Now().UTC()
	startMonth := time.Date(now.Year(), now.Month(), 1, 0, 0, 0, 0, time.UTC).AddDate(0, -(months - 1), 0)
	endMonth := time.Date(now.Year(), now.Month(), 1, 0, 0, 0, 0, time.UTC)

	// map of month -> stats
	type ms struct {
		wonCount  int
		wonValue  float64
		lostCount int
		lostValue float64
	}
	data := map[string]*ms{}

	rows, err := s.pool.Query(ctx, `
		SELECT to_char(date_trunc('month', o.closed_at), 'YYYY-MM') AS m,
		       ps.is_won, ps.is_lost,
		       COUNT(o.id)::int, COALESCE(SUM(o.amount), 0)::float8
		FROM opportunities o
		JOIN pipeline_stages ps ON ps.id = o.stage_id
		WHERE o.workspace_id = $1 AND o.archived_at IS NULL
		  AND o.closed_at IS NOT NULL
		  AND o.closed_at >= $2
		  AND o.closed_at < $3
		GROUP BY 1, 2, 3`, workspaceID, startMonth, endMonth.AddDate(0, 1, 0))
	if err != nil {
		return ra, fmt.Errorf("revenue analytics: %w", err)
	}
	defer rows.Close()
	for rows.Next() {
		var m string
		var isWon, isLost bool
		var cnt int
		var val float64
		if err := rows.Scan(&m, &isWon, &isLost, &cnt, &val); err != nil {
			return ra, err
		}
		if data[m] == nil {
			data[m] = &ms{}
		}
		if isWon {
			data[m].wonCount += cnt
			data[m].wonValue += val
		} else if isLost {
			data[m].lostCount += cnt
			data[m].lostValue += val
		}
	}
	if err := rows.Err(); err != nil {
		return ra, err
	}

	ra.Months = make([]RevenueByMonth, 0, months)
	cur := startMonth
	for i := 0; i < months; i++ {
		key := cur.Format("2006-01")
		rb := RevenueByMonth{Month: key}
		if d, ok := data[key]; ok {
			rb.WonCount = d.wonCount
			rb.WonValue = d.wonValue
			rb.LostCount = d.lostCount
			rb.LostValue = d.lostValue
		}
		ra.Months = append(ra.Months, rb)
		ra.TotalWonValue += rb.WonValue
		ra.TotalLostValue += rb.LostValue
		cur = cur.AddDate(0, 1, 0)
	}
	if months > 0 {
		ra.AvgMonthlyRevenue = ra.TotalWonValue / float64(months)
	}
	_ = endMonth
	return ra, nil
}

func (s *Store) GetConversionFunnel(ctx context.Context, workspaceID string) ([]ConversionFunnel, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT ps.name, COUNT(o.id)::int
		FROM pipeline_stages ps
		LEFT JOIN opportunities o ON o.stage_id = ps.id AND o.workspace_id = $1 AND o.archived_at IS NULL
		WHERE ps.workspace_id = $1
		GROUP BY ps.id, ps.name, ps.position
		ORDER BY ps.position, ps.created_at`, workspaceID)
	if err != nil {
		return nil, fmt.Errorf("conversion funnel: %w", err)
	}
	defer rows.Close()

	type row struct {
		stage string
		count int
	}
	collected := make([]row, 0)
	for rows.Next() {
		var r row
		if err := rows.Scan(&r.stage, &r.count); err != nil {
			return nil, err
		}
		collected = append(collected, r)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}

	funnel := make([]ConversionFunnel, 0, len(collected))
	var prevCount int
	for i, r := range collected {
		cf := ConversionFunnel{Stage: r.stage, Count: r.count}
		if i == 0 {
			cf.ConversionRate = 100
		} else if prevCount > 0 {
			cf.ConversionRate = float64(r.count) / float64(prevCount) * 100
		} else {
			cf.ConversionRate = 0
		}
		prevCount = r.count
		funnel = append(funnel, cf)
	}
	return funnel, nil
}

func (s *Store) GetTopCompanies(ctx context.Context, workspaceID string, limit int) ([]TopCompany, error) {
	if limit <= 0 {
		limit = 10
	}
	rows, err := s.pool.Query(ctx, `
		SELECT c.id::text, c.name,
		       COUNT(o.id) FILTER (WHERE NOT ps.is_won AND NOT ps.is_lost)::int AS open_deals,
		       COALESCE(SUM(o.amount) FILTER (WHERE NOT ps.is_won AND NOT ps.is_lost), 0)::float8 AS total_value,
		       COUNT(o.id) FILTER (WHERE ps.is_won)::int AS won_deals
		FROM companies c
		LEFT JOIN opportunities o ON o.company_id = c.id AND o.workspace_id = $1 AND o.archived_at IS NULL
		LEFT JOIN pipeline_stages ps ON ps.id = o.stage_id
		WHERE c.workspace_id = $1 AND c.archived_at IS NULL
		GROUP BY c.id, c.name
		ORDER BY total_value DESC, open_deals DESC, c.name
		LIMIT $2`, workspaceID, limit)
	if err != nil {
		return nil, fmt.Errorf("top companies: %w", err)
	}
	defer rows.Close()

	result := make([]TopCompany, 0)
	for rows.Next() {
		var tc TopCompany
		if err := rows.Scan(&tc.CompanyID, &tc.CompanyName, &tc.OpenDeals, &tc.TotalValue, &tc.WonDeals); err != nil {
			return nil, err
		}
		result = append(result, tc)
	}
	return result, rows.Err()
}

func (s *Store) GetTopPerformers(ctx context.Context, workspaceID string, limit int) ([]TopPerformer, error) {
	if limit <= 0 {
		limit = 10
	}
	rows, err := s.pool.Query(ctx, `
		SELECT COALESCE(o.owner_id::text, '') AS owner_id,
		       COALESCE(u.name, 'Unassigned') AS owner_name,
		       COUNT(o.id) FILTER (WHERE NOT ps.is_won AND NOT ps.is_lost)::int AS open_deals,
		       COUNT(o.id) FILTER (WHERE ps.is_won)::int AS won_deals,
		       COUNT(o.id) FILTER (WHERE ps.is_lost)::int AS lost_deals,
		       COALESCE(SUM(o.amount) FILTER (WHERE ps.is_won), 0)::float8 AS total_value
		FROM opportunities o
		JOIN pipeline_stages ps ON ps.id = o.stage_id
		LEFT JOIN users u ON u.id = o.owner_id
		WHERE o.workspace_id = $1 AND o.archived_at IS NULL
		GROUP BY o.owner_id, u.name
		ORDER BY won_deals DESC, total_value DESC, owner_name
		LIMIT $2`, workspaceID, limit)
	if err != nil {
		return nil, fmt.Errorf("top performers: %w", err)
	}
	defer rows.Close()

	result := make([]TopPerformer, 0)
	for rows.Next() {
		var tp TopPerformer
		var lostDeals int
		if err := rows.Scan(&tp.OwnerID, &tp.OwnerName, &tp.OpenDeals, &tp.WonDeals, &lostDeals, &tp.TotalValue); err != nil {
			return nil, err
		}
		closed := tp.WonDeals + lostDeals
		if closed > 0 {
			tp.WinRate = float64(tp.WonDeals) / float64(closed) * 100
		}
		result = append(result, tp)
	}
	return result, rows.Err()
}

func (s *Store) GetRecentActivityCount(ctx context.Context, workspaceID string, days int) (int, error) {
	if days <= 0 {
		days = 7
	}
	var count int
	err := s.pool.QueryRow(ctx, `
		SELECT COUNT(*)::int FROM activities
		WHERE workspace_id = $1 AND created_at >= now() - ($2::int * interval '1 day')`,
		workspaceID, days).Scan(&count)
	if err != nil {
		return 0, fmt.Errorf("recent activity count: %w", err)
	}
	return count, nil
}

func (s *Store) GetAnalyticsSummary(ctx context.Context, workspaceID string) (AnalyticsSummary, error) {
	var summary AnalyticsSummary
	pa, err := s.GetPipelineAnalytics(ctx, workspaceID)
	if err != nil {
		return summary, err
	}
	summary.Pipeline = pa

	ra, err := s.GetRevenueAnalytics(ctx, workspaceID, 12)
	if err != nil {
		return summary, err
	}
	summary.Revenue = ra

	funnel, err := s.GetConversionFunnel(ctx, workspaceID)
	if err != nil {
		return summary, err
	}
	summary.Funnel = funnel

	tc, err := s.GetTopCompanies(ctx, workspaceID, 5)
	if err != nil {
		return summary, err
	}
	summary.TopCompanies = tc

	tp, err := s.GetTopPerformers(ctx, workspaceID, 5)
	if err != nil {
		return summary, err
	}
	summary.TopPerformers = tp

	rac, err := s.GetRecentActivityCount(ctx, workspaceID, 7)
	if err != nil {
		return summary, err
	}
	summary.RecentActivityCount = rac

	var overdue int
	err = s.pool.QueryRow(ctx, `
		SELECT COUNT(*)::int FROM tasks
		WHERE workspace_id = $1 AND status = 'open' AND due_date < CURRENT_DATE`,
		workspaceID).Scan(&overdue)
	if err != nil {
		return summary, fmt.Errorf("overdue tasks: %w", err)
	}
	summary.OverdueTasks = overdue

	if summary.TopCompanies == nil {
		summary.TopCompanies = []TopCompany{}
	}
	if summary.TopPerformers == nil {
		summary.TopPerformers = []TopPerformer{}
	}
	if summary.Funnel == nil {
		summary.Funnel = []ConversionFunnel{}
	}
	if summary.Pipeline.Stages == nil {
		summary.Pipeline.Stages = []PipelineStageStats{}
	}
	if summary.Revenue.Months == nil {
		summary.Revenue.Months = []RevenueByMonth{}
	}
	return summary, nil
}
