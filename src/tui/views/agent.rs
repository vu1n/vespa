use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::tui::app::App;
use crate::tui::theme::MOCHA;

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    let agent_name = app.selected_agent.as_deref().unwrap_or("?");

    let agents = app.current_agents();
    let agent = agents
        .iter()
        .find(|a| a.get("name").and_then(|v| v.as_str()) == Some(agent_name));

    let lines = if let Some(a) = agent {
        let status = a.get("status").and_then(|v| v.as_str()).unwrap_or("?");
        let goal = a.get("goal").and_then(|v| v.as_str()).unwrap_or("—");
        let path = a.get("path").and_then(|v| v.as_str()).unwrap_or("?");
        let base_rev = a.get("base_rev").and_then(|v| v.as_str()).unwrap_or("?");
        let last_head = a.get("last_head").and_then(|v| v.as_str()).unwrap_or("—");
        let created = a.get("created_at").and_then(|v| v.as_str()).unwrap_or("?");
        let updated = a.get("updated_at").and_then(|v| v.as_str()).unwrap_or("?");
        let notes = a.get("notes").and_then(|v| v.as_str()).unwrap_or("—");

        let status_style = match status {
            "working" => Style::default().fg(MOCHA.success),
            "idle" => Style::default().fg(MOCHA.muted),
            "blocked" => Style::default().fg(MOCHA.error),
            "done" => Style::default().fg(MOCHA.accent),
            _ => Style::default().fg(MOCHA.fg),
        };

        vec![
            Line::from(vec![
                Span::styled("Name:      ", Style::default().fg(MOCHA.muted)),
                Span::styled(agent_name, Style::default().fg(MOCHA.fg).bold()),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("Status:    ", Style::default().fg(MOCHA.muted)),
                Span::styled(status, status_style),
            ]),
            Line::from(vec![
                Span::styled("Goal:      ", Style::default().fg(MOCHA.muted)),
                Span::styled(goal, Style::default().fg(MOCHA.fg)),
            ]),
            Line::from(vec![
                Span::styled("Path:      ", Style::default().fg(MOCHA.muted)),
                Span::styled(path, Style::default().fg(MOCHA.fg)),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("Base Rev:  ", Style::default().fg(MOCHA.muted)),
                Span::styled(base_rev, Style::default().fg(MOCHA.fg)),
            ]),
            Line::from(vec![
                Span::styled("Head:      ", Style::default().fg(MOCHA.muted)),
                Span::styled(last_head, Style::default().fg(MOCHA.fg)),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("Created:   ", Style::default().fg(MOCHA.muted)),
                Span::styled(created, Style::default().fg(MOCHA.fg)),
            ]),
            Line::from(vec![
                Span::styled("Updated:   ", Style::default().fg(MOCHA.muted)),
                Span::styled(updated, Style::default().fg(MOCHA.fg)),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("Notes:     ", Style::default().fg(MOCHA.muted)),
                Span::styled(notes, Style::default().fg(MOCHA.fg)),
            ]),
            Line::from(""),
            Line::from(""),
            Line::from(vec![
                Span::styled("  K", Style::default().fg(MOCHA.accent).bold()),
                Span::styled(" kill  ", Style::default().fg(MOCHA.muted)),
                Span::styled("  o", Style::default().fg(MOCHA.accent).bold()),
                Span::styled(" open in zellij", Style::default().fg(MOCHA.muted)),
            ]),
        ]
    } else {
        vec![Line::from("Agent not found").style(Style::default().fg(MOCHA.error))]
    };

    let paragraph = Paragraph::new(lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(MOCHA.surface1))
            .title(format!(" Agent: {agent_name} "))
            .title_style(Style::default().fg(MOCHA.accent).bold())
            .padding(Padding::new(2, 2, 1, 0)),
    );

    frame.render_widget(paragraph, area);
}
