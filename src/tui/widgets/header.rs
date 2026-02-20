use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::tui::app::App;
use crate::tui::theme::MOCHA;

pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    let mut spans = vec![Span::styled(
        " vespa ",
        Style::default().fg(MOCHA.accent).bold(),
    )];

    // Breadcrumb
    let mut crumbs: Vec<String> = app.nav_stack.iter().map(|v| v.to_string()).collect();
    crumbs.push(app.current_view.to_string());

    if crumbs.len() > 1 {
        spans.push(Span::styled(" › ", Style::default().fg(MOCHA.muted)));
        let joined = crumbs.join(" › ");
        spans.push(Span::styled(joined, Style::default().fg(MOCHA.fg)));
    }

    // Add selected project/agent context
    if let Some(ref proj) = app.selected_project
        && matches!(
            app.current_view,
            crate::tui::action::ViewId::ProjectDetail | crate::tui::action::ViewId::AgentDetail
        )
    {
        spans.push(Span::styled(
            format!(" [{proj}]"),
            Style::default().fg(MOCHA.muted),
        ));
    }

    let header = Paragraph::new(Line::from(spans)).style(Style::default().bg(MOCHA.surface0));

    frame.render_widget(header, area);
}
