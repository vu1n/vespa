use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::tui::app::App;
use crate::tui::theme::MOCHA;

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    let project_name = app.selected_project.as_deref().unwrap_or("?");

    // Horizontal split: agents table (60%) | project info (40%)
    let h_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(area);

    // Vertical split on left: agents table (70%) | alerts (30%)
    let v_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(70), Constraint::Percentage(30)])
        .split(h_chunks[0]);

    // Agents table
    let agents = app.current_agents();

    if agents.is_empty() {
        let msg = Paragraph::new("No agents — press 's' to spawn one")
            .style(Style::default().fg(MOCHA.muted))
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(MOCHA.surface1))
                    .title(format!(" Agents [{project_name}] "))
                    .title_style(Style::default().fg(MOCHA.accent).bold()),
            );
        frame.render_widget(msg, v_chunks[0]);
    } else {
        let header = Row::new(vec!["Name", "Status", "Goal", "Age"])
            .style(Style::default().fg(MOCHA.accent).bold())
            .bottom_margin(1);

        let rows: Vec<Row> = agents
            .iter()
            .map(|a| {
                let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("?");
                let status = a.get("status").and_then(|v| v.as_str()).unwrap_or("?");
                let goal = a.get("goal").and_then(|v| v.as_str()).unwrap_or("—");
                let goal_short = if goal.len() > 40 {
                    format!("{}...", &goal[..37])
                } else {
                    goal.to_string()
                };

                let created = a
                    .get("created_at")
                    .and_then(|v| v.as_str())
                    .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                    .map(|dt| {
                        let dur = chrono::Utc::now().signed_duration_since(dt);
                        if dur.num_days() > 0 {
                            format!("{}d", dur.num_days())
                        } else if dur.num_hours() > 0 {
                            format!("{}h", dur.num_hours())
                        } else {
                            format!("{}m", dur.num_minutes())
                        }
                    })
                    .unwrap_or_else(|| "?".to_string());

                let (status_symbol, status_style) = status_indicator(status, app.tick_count);

                Row::new(vec![
                    Cell::from(name.to_string()),
                    Cell::from(status_symbol).style(status_style),
                    Cell::from(goal_short),
                    Cell::from(created),
                ])
            })
            .collect();

        let table = Table::new(
            rows,
            [
                Constraint::Length(20),
                Constraint::Length(10),
                Constraint::Min(20),
                Constraint::Length(6),
            ],
        )
        .header(header)
        .row_highlight_style(Style::default().bg(MOCHA.selected_bg).fg(MOCHA.fg).bold())
        .highlight_symbol("▸ ")
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(MOCHA.surface1))
                .title(format!(" Agents [{project_name}] "))
                .title_style(Style::default().fg(MOCHA.accent).bold()),
        );

        frame.render_stateful_widget(table, v_chunks[0], &mut app.project_agent_state);
    }

    // Project alerts (bottom left)
    let project_alerts: Vec<&serde_json::Value> = app
        .alerts
        .iter()
        .filter(|a| {
            let Some(ref proj) = app.selected_project else {
                return false;
            };
            let proj_entry = app
                .projects
                .iter()
                .find(|p| p.get("name").and_then(|v| v.as_str()) == Some(proj));
            if let Some(entry) = proj_entry {
                a.get("repo_id").and_then(|v| v.as_str())
                    == entry.get("repo_id").and_then(|v| v.as_str())
            } else {
                false
            }
        })
        .collect();

    let alert_items: Vec<ListItem> = project_alerts
        .iter()
        .map(|a| {
            let severity = a.get("severity").and_then(|v| v.as_str()).unwrap_or("?");
            let msg = a.get("message").and_then(|v| v.as_str()).unwrap_or("?");
            let style = match severity {
                "high" => Style::default().fg(MOCHA.error),
                "medium" => Style::default().fg(MOCHA.warning),
                "low" => Style::default().fg(MOCHA.muted),
                _ => Style::default().fg(MOCHA.fg),
            };
            ListItem::new(format!("[{severity}] {msg}")).style(style)
        })
        .collect();

    let alerts_list = List::new(alert_items).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(MOCHA.surface1))
            .title(" Alerts ")
            .title_style(Style::default().fg(MOCHA.warning).bold()),
    );
    frame.render_widget(alerts_list, v_chunks[1]);

    // Project info (right panel)
    let project = app
        .projects
        .iter()
        .find(|p| p.get("name").and_then(|v| v.as_str()) == app.selected_project.as_deref());

    let info_text = if let Some(p) = project {
        let name = p.get("name").and_then(|v| v.as_str()).unwrap_or("?");
        let path = p.get("path").and_then(|v| v.as_str()).unwrap_or("?");
        let repo_id = p.get("repo_id").and_then(|v| v.as_str()).unwrap_or("?");
        let agents = p.get("agents");
        let total = agents
            .and_then(|a| a.get("total"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);

        vec![
            Line::from(vec![
                Span::styled("Name:    ", Style::default().fg(MOCHA.muted)),
                Span::styled(name, Style::default().fg(MOCHA.fg)),
            ]),
            Line::from(vec![
                Span::styled("Path:    ", Style::default().fg(MOCHA.muted)),
                Span::styled(path, Style::default().fg(MOCHA.fg)),
            ]),
            Line::from(vec![
                Span::styled("Repo ID: ", Style::default().fg(MOCHA.muted)),
                Span::styled(repo_id, Style::default().fg(MOCHA.fg)),
            ]),
            Line::from(vec![
                Span::styled("Agents:  ", Style::default().fg(MOCHA.muted)),
                Span::styled(total.to_string(), Style::default().fg(MOCHA.fg)),
            ]),
            Line::from(vec![
                Span::styled("Alerts:  ", Style::default().fg(MOCHA.muted)),
                Span::styled(
                    project_alerts.len().to_string(),
                    if project_alerts.is_empty() {
                        Style::default().fg(MOCHA.fg)
                    } else {
                        Style::default().fg(MOCHA.warning)
                    },
                ),
            ]),
        ]
    } else {
        vec![Line::from("No project selected").style(Style::default().fg(MOCHA.muted))]
    };

    let info = Paragraph::new(info_text).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(MOCHA.surface1))
            .title(" Project Info ")
            .title_style(Style::default().fg(MOCHA.accent).bold())
            .padding(Padding::new(1, 1, 1, 0)),
    );
    frame.render_widget(info, h_chunks[1]);
}

const SPINNER_FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

fn status_indicator(status: &str, tick: u64) -> (String, Style) {
    match status {
        "working" => {
            let frame = SPINNER_FRAMES[(tick as usize) % SPINNER_FRAMES.len()];
            (
                format!("{frame} working"),
                Style::default().fg(MOCHA.success),
            )
        }
        "idle" => ("○ idle".to_string(), Style::default().fg(MOCHA.muted)),
        "blocked" => ("✗ blocked".to_string(), Style::default().fg(MOCHA.error)),
        "done" => ("✓ done".to_string(), Style::default().fg(MOCHA.accent)),
        other => (other.to_string(), Style::default().fg(MOCHA.fg)),
    }
}
