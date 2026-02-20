use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::tui::app::App;
use crate::tui::theme::MOCHA;

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    if !app.daemon_connected {
        let msg = Paragraph::new("Connecting to haruko...")
            .style(Style::default().fg(MOCHA.warning))
            .alignment(Alignment::Center);
        let centered = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Percentage(45),
                Constraint::Length(1),
                Constraint::Percentage(45),
            ])
            .split(area);
        frame.render_widget(msg, centered[1]);
        return;
    }

    if app.projects.is_empty() {
        let msg = Paragraph::new("No projects — run `vespa projects add <path>` to get started")
            .style(Style::default().fg(MOCHA.muted))
            .alignment(Alignment::Center);
        let centered = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Percentage(45),
                Constraint::Length(1),
                Constraint::Percentage(45),
            ])
            .split(area);
        frame.render_widget(msg, centered[1]);
        return;
    }

    let header = Row::new(vec!["Name", "Agents", "Alerts", "Path"])
        .style(Style::default().fg(MOCHA.accent).bold())
        .bottom_margin(1);

    let rows: Vec<Row> = app
        .projects
        .iter()
        .map(|p| {
            let name = p.get("name").and_then(|v| v.as_str()).unwrap_or("?");
            let agents = p
                .get("agents")
                .map(|a| {
                    let w = a.get("working").and_then(|v| v.as_u64()).unwrap_or(0);
                    let i = a.get("idle").and_then(|v| v.as_u64()).unwrap_or(0);
                    let b = a.get("blocked").and_then(|v| v.as_u64()).unwrap_or(0);
                    let d = a.get("done").and_then(|v| v.as_u64()).unwrap_or(0);
                    format!("W:{w} I:{i} B:{b} D:{d}")
                })
                .unwrap_or_else(|| "—".to_string());

            let alert_count = app
                .alerts
                .iter()
                .filter(|a| {
                    a.get("repo_id").and_then(|v| v.as_str())
                        == p.get("repo_id").and_then(|v| v.as_str())
                })
                .count();
            let alert_str = if alert_count > 0 {
                format!("{alert_count}")
            } else {
                "—".to_string()
            };

            let path = p.get("path").and_then(|v| v.as_str()).unwrap_or("?");
            // Shorten path
            let short_path = path
                .strip_prefix(&std::env::var("HOME").unwrap_or_default())
                .map(|p| format!("~{p}"))
                .unwrap_or_else(|| path.to_string());

            Row::new(vec![name.to_string(), agents, alert_str, short_path])
        })
        .collect();

    let table = Table::new(
        rows,
        [
            Constraint::Length(20),
            Constraint::Length(20),
            Constraint::Length(8),
            Constraint::Min(30),
        ],
    )
    .header(header)
    .row_highlight_style(Style::default().bg(MOCHA.selected_bg).fg(MOCHA.fg).bold())
    .highlight_symbol("▸ ")
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(MOCHA.surface1))
            .title(" Projects ")
            .title_style(Style::default().fg(MOCHA.accent).bold()),
    );

    frame.render_stateful_widget(table, area, &mut app.dashboard_state);
}
