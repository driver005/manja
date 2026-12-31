package store

import (
	"context"
	"encoding/json"
	"fmt"

	"github.com/jackc/pgx/v5"
)

func (s *Store) ListReportDefinitions(ctx context.Context, workspaceID string, filter ...ReportFilter) ([]ReportDefinition, error) {
	query := `
		SELECT rd.id::text, rd.workspace_id::text, rd.name, rd.description, rd.report_type, rd.config, COALESCE(rd.schedule,''), rd.enabled, COALESCE(rd.created_by::text,''), COALESCE(u.name,''), rd.created_at, rd.updated_at
		FROM report_definitions rd
		LEFT JOIN users u ON u.id = rd.created_by
		WHERE rd.workspace_id = $1`
	args := []any{workspaceID}
	if len(filter) > 0 {
		f := filter[0]
		if f.ReportType != "" {
			args = append(args, f.ReportType)
			query += fmt.Sprintf(` AND report_type = $%d`, len(args))
		}
		if f.CreatedBy != "" {
			args = append(args, f.CreatedBy)
			query += fmt.Sprintf(` AND created_by = $%d`, len(args))
		}
	}
	query += ` ORDER BY created_at DESC`
	rows, err := s.pool.Query(ctx, query, args...)
	if err != nil {
		return nil, fmt.Errorf("list report definitions: %w", err)
	}
	defer rows.Close()
	out := make([]ReportDefinition, 0)
	for rows.Next() {
		var rd ReportDefinition
		var cfg []byte
		if err := rows.Scan(&rd.ID, &rd.WorkspaceID, &rd.Name, &rd.Description, &rd.ReportType, &cfg, &rd.Schedule, &rd.Enabled, &rd.CreatedBy, &rd.CreatedByName, &rd.CreatedAt, &rd.UpdatedAt); err != nil {
			return nil, fmt.Errorf("scan report definition: %w", err)
		}
		if len(cfg) > 0 {
			_ = json.Unmarshal(cfg, &rd.Config)
		}
		if rd.Config == nil {
			rd.Config = map[string]any{}
		}
		out = append(out, rd)
	}
	return out, rows.Err()
}

func (s *Store) GetReportDefinition(ctx context.Context, workspaceID, id string) (ReportDefinition, error) {
	var rd ReportDefinition
	var cfg []byte
	err := s.pool.QueryRow(ctx, `
		SELECT rd.id::text, rd.workspace_id::text, rd.name, rd.description, rd.report_type, rd.config, COALESCE(rd.schedule,''), rd.enabled, COALESCE(rd.created_by::text,''), COALESCE(u.name,''), rd.created_at, rd.updated_at
		FROM report_definitions rd
		LEFT JOIN users u ON u.id = rd.created_by
		WHERE rd.id = $1 AND rd.workspace_id = $2`, id, workspaceID).Scan(
		&rd.ID, &rd.WorkspaceID, &rd.Name, &rd.Description, &rd.ReportType, &cfg, &rd.Schedule, &rd.Enabled, &rd.CreatedBy, &rd.CreatedByName, &rd.CreatedAt, &rd.UpdatedAt)
	if err != nil {
		if err == pgx.ErrNoRows {
			return rd, ErrNotFound
		}
		return rd, fmt.Errorf("get report definition: %w", err)
	}
	if len(cfg) > 0 {
		_ = json.Unmarshal(cfg, &rd.Config)
	}
	if rd.Config == nil {
		rd.Config = map[string]any{}
	}
	return rd, nil
}

func (s *Store) CreateReportDefinition(ctx context.Context, def ReportDefinition) (string, error) {
	cfg, _ := json.Marshal(def.Config)
	if def.Config == nil {
		cfg = []byte("{}")
	}
	var sched any
	if def.Schedule != "" {
		sched = def.Schedule
	}
	var id string
	err := s.pool.QueryRow(ctx, `
		INSERT INTO report_definitions (workspace_id, name, description, report_type, config, schedule, enabled, created_by)
		VALUES ($1,$2,$3,$4,$5::jsonb,$6,$7,NULLIF($8,'')::uuid)
		RETURNING id::text`,
		def.WorkspaceID, def.Name, def.Description, def.ReportType, string(cfg), sched, def.Enabled, def.CreatedBy,
	).Scan(&id)
	if err != nil {
		return "", fmt.Errorf("create report definition: %w", err)
	}
	return id, nil
}

func (s *Store) UpdateReportDefinition(ctx context.Context, workspaceID, id string, updates map[string]any) error {
	if v, ok := updates["name"]; ok {
		_, _ = s.pool.Exec(ctx, `UPDATE report_definitions SET name=$1, updated_at=now() WHERE id=$2 AND workspace_id=$3`, v, id, workspaceID)
	}
	if v, ok := updates["description"]; ok {
		_, _ = s.pool.Exec(ctx, `UPDATE report_definitions SET description=$1, updated_at=now() WHERE id=$2 AND workspace_id=$3`, v, id, workspaceID)
	}
	if v, ok := updates["report_type"]; ok {
		_, _ = s.pool.Exec(ctx, `UPDATE report_definitions SET report_type=$1, updated_at=now() WHERE id=$2 AND workspace_id=$3`, v, id, workspaceID)
	}
	if v, ok := updates["config"]; ok {
		b, _ := json.Marshal(v)
		_, _ = s.pool.Exec(ctx, `UPDATE report_definitions SET config=$1::jsonb, updated_at=now() WHERE id=$2 AND workspace_id=$3`, string(b), id, workspaceID)
	}
	if v, ok := updates["schedule"]; ok {
		_, _ = s.pool.Exec(ctx, `UPDATE report_definitions SET schedule=$1, updated_at=now() WHERE id=$2 AND workspace_id=$3`, v, id, workspaceID)
	}
	if v, ok := updates["enabled"]; ok {
		_, _ = s.pool.Exec(ctx, `UPDATE report_definitions SET enabled=$1, updated_at=now() WHERE id=$2 AND workspace_id=$3`, v, id, workspaceID)
	}
	return nil
}

func (s *Store) DeleteReportDefinition(ctx context.Context, workspaceID, id string) error {
	tag, err := s.pool.Exec(ctx, `DELETE FROM report_definitions WHERE id=$1 AND workspace_id=$2`, id, workspaceID)
	if err != nil {
		return fmt.Errorf("delete report definition: %w", err)
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

func (s *Store) ListReportRuns(ctx context.Context, workspaceID, reportID string) ([]ReportRun, error) {
	q := `SELECT id::text, workspace_id::text, report_id::text, status, result, error_message, started_at, completed_at, created_at
		FROM report_runs WHERE workspace_id = $1`
	args := []any{workspaceID}
	if reportID != "" {
		q += ` AND report_id = $2`
		args = append(args, reportID)
	}
	q += ` ORDER BY created_at DESC LIMIT 50`
	rows, err := s.pool.Query(ctx, q, args...)
	if err != nil {
		return nil, fmt.Errorf("list report runs: %w", err)
	}
	defer rows.Close()
	out := make([]ReportRun, 0)
	for rows.Next() {
		var rr ReportRun
		var res []byte
		if err := rows.Scan(&rr.ID, &rr.WorkspaceID, &rr.ReportID, &rr.Status, &res, &rr.ErrorMessage, &rr.StartedAt, &rr.CompletedAt, &rr.CreatedAt); err != nil {
			return nil, fmt.Errorf("scan report run: %w", err)
		}
		if len(res) > 0 {
			_ = json.Unmarshal(res, &rr.Result)
		}
		if rr.Result == nil {
			rr.Result = map[string]any{}
		}
		out = append(out, rr)
	}
	return out, rows.Err()
}

func (s *Store) GetReportRun(ctx context.Context, workspaceID, id string) (ReportRun, error) {
	var rr ReportRun
	var res []byte
	err := s.pool.QueryRow(ctx, `
		SELECT rr.id::text, rr.workspace_id::text, rr.report_id::text, rd.name, rr.status, rr.result, rr.error_message, rr.started_at, rr.completed_at, rr.created_at
		FROM report_runs rr
		LEFT JOIN report_definitions rd ON rd.id = rr.report_id
		WHERE rr.id = $1 AND rr.workspace_id = $2`, id, workspaceID).Scan(
		&rr.ID, &rr.WorkspaceID, &rr.ReportID, &rr.ReportName, &rr.Status, &res, &rr.ErrorMessage, &rr.StartedAt, &rr.CompletedAt, &rr.CreatedAt)
	if err != nil {
		if err == pgx.ErrNoRows {
			return rr, ErrNotFound
		}
		return rr, fmt.Errorf("get report run: %w", err)
	}
	if len(res) > 0 {
		_ = json.Unmarshal(res, &rr.Result)
	}
	if rr.Result == nil {
		rr.Result = map[string]any{}
	}
	return rr, nil
}

func (s *Store) CreateReportRun(ctx context.Context, run ReportRun) (string, error) {
	var id string
	err := s.pool.QueryRow(ctx, `
		INSERT INTO report_runs (workspace_id, report_id, status, result, error_message, started_at, completed_at)
		VALUES ($1,$2,$3,$4::jsonb,$5,$6,$7)
		RETURNING id::text`,
		run.WorkspaceID, run.ReportID, run.Status, mustJSON(run.Result), run.ErrorMessage, run.StartedAt, run.CompletedAt,
	).Scan(&id)
	if err != nil {
		return "", fmt.Errorf("create report run: %w", err)
	}
	return id, nil
}

func (s *Store) UpdateReportRun(ctx context.Context, workspaceID, id string, updates map[string]any) error {
	if v, ok := updates["status"]; ok {
		_, _ = s.pool.Exec(ctx, `UPDATE report_runs SET status=$1 WHERE id=$2 AND workspace_id=$3`, v, id, workspaceID)
	}
	if v, ok := updates["result"]; ok {
		b, _ := json.Marshal(v)
		_, _ = s.pool.Exec(ctx, `UPDATE report_runs SET result=$1::jsonb WHERE id=$2 AND workspace_id=$3`, string(b), id, workspaceID)
	}
	if v, ok := updates["error_message"]; ok {
		_, _ = s.pool.Exec(ctx, `UPDATE report_runs SET error_message=$1 WHERE id=$2 AND workspace_id=$3`, v, id, workspaceID)
	}
	if v, ok := updates["started_at"]; ok {
		_, _ = s.pool.Exec(ctx, `UPDATE report_runs SET started_at=$1 WHERE id=$2 AND workspace_id=$3`, v, id, workspaceID)
	}
	if v, ok := updates["completed_at"]; ok {
		_, _ = s.pool.Exec(ctx, `UPDATE report_runs SET completed_at=$1 WHERE id=$2 AND workspace_id=$3`, v, id, workspaceID)
	}
	return nil
}

func mustJSON(m map[string]any) string {
	if m == nil {
		return "{}"
	}
	b, _ := json.Marshal(m)
	return string(b)
}



func (s *Store) GetScheduledReports(ctx context.Context) ([]ReportDefinition, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT rd.id::text, rd.workspace_id::text, rd.name, rd.description, rd.report_type, rd.config, COALESCE(rd.schedule,''), rd.enabled, COALESCE(rd.created_by::text,''), COALESCE(u.name,''), rd.created_at, rd.updated_at
		FROM report_definitions rd
		LEFT JOIN users u ON u.id = rd.created_by
		WHERE rd.enabled = true AND rd.schedule IS NOT NULL AND rd.schedule != ''
		ORDER BY created_at DESC`)
	if err != nil {
		return nil, fmt.Errorf("list scheduled reports: %w", err)
	}
	defer rows.Close()
	out := make([]ReportDefinition, 0)
	for rows.Next() {
		var rd ReportDefinition
		var cfg []byte
		if err := rows.Scan(&rd.ID, &rd.WorkspaceID, &rd.Name, &rd.Description, &rd.ReportType, &cfg, &rd.Schedule, &rd.Enabled, &rd.CreatedBy, &rd.CreatedByName, &rd.CreatedAt, &rd.UpdatedAt); err != nil {
			return nil, fmt.Errorf("scan report definition: %w", err)
		}
		if len(cfg) > 0 {
			_ = json.Unmarshal(cfg, &rd.Config)
		}
		if rd.Config == nil {
			rd.Config = map[string]any{}
		}
		out = append(out, rd)
	}
	return out, rows.Err()
}

func (s *Store) GenerateReportData(ctx context.Context, workspaceID string, reportType string, config map[string]any) (map[string]any, error) {
	switch reportType {
	case "pipeline_summary":
		pa, err := s.GetPipelineAnalytics(ctx, workspaceID)
		if err != nil {
			return nil, err
		}
		return map[string]any{"pipeline": pa}, nil
	case "revenue_by_month":
		months := 6
		if config != nil {
			if v, ok := config["months"]; ok {
				if m, ok := v.(float64); ok && m > 0 {
					months = int(m)
				}
			}
		}
		ra, err := s.GetRevenueAnalytics(ctx, workspaceID, months)
		if err != nil {
			return nil, err
		}
		return map[string]any{"revenue": ra}, nil
	case "conversion_funnel":
		funnel, err := s.GetConversionFunnel(ctx, workspaceID)
		if err != nil {
			return nil, err
		}
		return map[string]any{"funnel": funnel}, nil
	case "top_companies":
		limit := 10
		if config != nil {
			if v, ok := config["limit"]; ok {
				if l, ok := v.(float64); ok && l > 0 {
					limit = int(l)
				}
			}
		}
		companies, err := s.GetTopCompanies(ctx, workspaceID, limit)
		if err != nil {
			return nil, err
		}
		return map[string]any{"companies": companies}, nil
	case "top_performers":
		limit := 10
		if config != nil {
			if v, ok := config["limit"]; ok {
				if l, ok := v.(float64); ok && l > 0 {
					limit = int(l)
				}
			}
		}
		performers, err := s.GetTopPerformers(ctx, workspaceID, limit)
		if err != nil {
			return nil, err
		}
		return map[string]any{"performers": performers}, nil
	case "activity_summary":
		count, err := s.GetRecentActivityCount(ctx, workspaceID, 30)
		if err != nil {
			return nil, err
		}
		return map[string]any{"recent_activity_count": count}, nil
	case "custom":
		return map[string]any{"status": "ok"}, nil
	default:
		return nil, fmt.Errorf("unknown report type: %s", reportType)
	}
}

