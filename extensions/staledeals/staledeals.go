// Package staledeals is a reference Manja extension: a dashboard widget that
// surfaces open opportunities which have not been updated in 14+ days.
package staledeals

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"html/template"
	"time"

	"github.com/driver005/manja/pkg/extension"
)

type Extension struct{}

func New() extension.Extension { return Extension{} }

func (Extension) Descriptor() extension.Descriptor {
	return extension.Descriptor{
		ID:             "stale-deals",
		Name:           "Stale deals",
		Description:    "Adds a dashboard widget listing open opportunities that have not been updated in 14 days.",
		Version:        "1.0.0",
		DefaultEnabled: true,
	}
}

var widgetTemplate = template.Must(template.New("stale-deals").Parse(`
{{if .Deals}}
<ul class="extension-deal-list">
  {{range .Deals}}
  <li>
    <a class="extension-deal" href="/opportunities/{{.ID}}">
      <span class="extension-deal-main">
        <strong>{{.Name}}</strong>
        <small>{{if .CompanyName}}{{.CompanyName}} · {{end}}{{.StageName}}</small>
      </span>
      <span class="badge badge-soft badge-warning badge-sm">{{.Idle}}</span>
      <span class="extension-deal-arrow" aria-hidden="true">&rarr;</span>
    </a>
  </li>
  {{end}}
</ul>
{{else}}
<div class="extension-widget-empty">All open deals have been touched in the last 14 days.</div>
{{end}}
`))

type dealView struct {
	ID, Name, CompanyName, StageName, Idle string
}

func (Extension) Register(reg *extension.Registrar, deps extension.Deps) error {
	if deps.Opportunities == nil {
		return errors.New("stale-deals requires the opportunity reader service")
	}
	if deps.Now == nil {
		deps.Now = time.Now
	}
	return reg.AddWidget(extension.Widget{
		ID:       "stale-deals",
		Title:    "Stale deals",
		Subtitle: "Open opportunities with no update in 14+ days",
		Size:     extension.WidgetSizeNormal,
		Render: func(ctx context.Context, view extension.ViewContext) (template.HTML, error) {
			now := deps.Now()
			opportunities, err := deps.Opportunities.ListOpen(ctx, view.WorkspaceID, now.AddDate(0, 0, -14), 5)
			if err != nil {
				return "", err
			}
			deals := make([]dealView, 0, len(opportunities))
			for _, opportunity := range opportunities {
				days := int(now.Sub(opportunity.UpdatedAt).Hours() / 24)
				if days < 1 {
					days = 1
				}
				deals = append(deals, dealView{
					ID: opportunity.ID, Name: opportunity.Name, CompanyName: opportunity.CompanyName,
					StageName: opportunity.StageName, Idle: fmt.Sprintf("%dd idle", days),
				})
			}
			var buf bytes.Buffer
			if err := widgetTemplate.Execute(&buf, struct{ Deals []dealView }{Deals: deals}); err != nil {
				return "", err
			}
			return template.HTML(buf.String()), nil
		},
	})
}
