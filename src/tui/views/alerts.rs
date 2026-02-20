use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::tui::app::App;
use crate::tui::theme::MOCHA;

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    let alerts = app.filtered_alerts();

    if alerts.is_empty() {
        let msg = Paragraph::new(format!(
            "No {} alerts",
            app.alert_filter.label().to_lowercase()
        ))
        .style(Style::default().fg(MOCHA.muted))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(MOCHA.surface1))
                .title(format!(" Alerts [{}] ", app.alert_filter.label()))
                .title_style(Style::default().fg(MOCHA.warning).bold()),
        );
        frame.render_widget(msg, area);
        return;
    }

    let header = Row::new(vec!["Severity", "Type", "Agent(s)", "Message"])
        .style(Style::default().fg(MOCHA.accent).bold())
        .bottom_margin(1);

    let rows: Vec<Row> = alerts
        .iter()
        .map(|a| {
            let severity = a.get("severity").and_then(|v| v.as_str()).unwrap_or("?");
            let alert_type = a.get("alert_type").and_then(|v| v.as_str()).unwrap_or("?");
            let agent = a
                .get("agent")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .or_else(|| {
                    a.get("agents").and_then(|v| v.as_array()).map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                })
                .unwrap_or_else(|| "—".to_string());
            let message = a.get("message").and_then(|v| v.as_str()).unwrap_or("?");

            let style = match severity {
                "high" => Style::default().fg(MOCHA.error),
                "medium" => Style::default().fg(MOCHA.warning),
                "low" => Style::default().fg(MOCHA.muted),
                _ => Style::default().fg(MOCHA.fg),
            };

            Row::new(vec![
                Cell::from(severity.to_string()).style(style),
                Cell::from(alert_type.to_string()),
                Cell::from(agent),
                Cell::from(message.to_string()),
            ])
        })
        .collect();

    let table = Table::new(
        rows,
        [
            Constraint::Length(10),
            Constraint::Length(16),
            Constraint::Length(20),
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
            .title(format!(
                " Alerts [{}] — Tab to filter ",
                app.alert_filter.label()
            ))
            .title_style(Style::default().fg(MOCHA.warning).bold()),
    );

    frame.render_stateful_widget(table, area, &mut app.alerts_state);
}
