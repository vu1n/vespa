use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::tui::app::App;
use crate::tui::theme::MOCHA;

pub fn draw(frame: &mut Frame, area: Rect, _app: &mut App) {
    // Centered popup
    let popup_area = centered_rect(60, 70, area);

    // Clear background
    frame.render_widget(Clear, popup_area);

    let help_text = vec![
        Line::from(Span::styled(
            "Keybindings",
            Style::default().fg(MOCHA.accent).bold(),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("  j/k  ↓/↑  ", Style::default().fg(MOCHA.accent)),
            Span::styled("Navigate up/down", Style::default().fg(MOCHA.fg)),
        ]),
        Line::from(vec![
            Span::styled("  Enter  l   ", Style::default().fg(MOCHA.accent)),
            Span::styled("Drill into selection", Style::default().fg(MOCHA.fg)),
        ]),
        Line::from(vec![
            Span::styled("  Esc  h  q  ", Style::default().fg(MOCHA.accent)),
            Span::styled("Go back / quit", Style::default().fg(MOCHA.fg)),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "Global",
            Style::default().fg(MOCHA.accent).bold(),
        )),
        Line::from(vec![
            Span::styled("  ?          ", Style::default().fg(MOCHA.accent)),
            Span::styled("Toggle this help", Style::default().fg(MOCHA.fg)),
        ]),
        Line::from(vec![
            Span::styled("  r          ", Style::default().fg(MOCHA.accent)),
            Span::styled("Refresh data", Style::default().fg(MOCHA.fg)),
        ]),
        Line::from(vec![
            Span::styled("  a          ", Style::default().fg(MOCHA.accent)),
            Span::styled("Go to alerts", Style::default().fg(MOCHA.fg)),
        ]),
        Line::from(vec![
            Span::styled("  L          ", Style::default().fg(MOCHA.accent)),
            Span::styled("Go to logs", Style::default().fg(MOCHA.fg)),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+c     ", Style::default().fg(MOCHA.accent)),
            Span::styled("Quit immediately", Style::default().fg(MOCHA.fg)),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "Project View",
            Style::default().fg(MOCHA.accent).bold(),
        )),
        Line::from(vec![
            Span::styled("  s          ", Style::default().fg(MOCHA.accent)),
            Span::styled("Spawn new agent", Style::default().fg(MOCHA.fg)),
        ]),
        Line::from(vec![
            Span::styled("  K          ", Style::default().fg(MOCHA.accent)),
            Span::styled("Kill selected agent", Style::default().fg(MOCHA.fg)),
        ]),
        Line::from(vec![
            Span::styled("  o          ", Style::default().fg(MOCHA.accent)),
            Span::styled("Open in zellij", Style::default().fg(MOCHA.fg)),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "Alerts View",
            Style::default().fg(MOCHA.accent).bold(),
        )),
        Line::from(vec![
            Span::styled("  Tab        ", Style::default().fg(MOCHA.accent)),
            Span::styled(
                "Cycle filter (All/High/Medium/Low)",
                Style::default().fg(MOCHA.fg),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "Logs View",
            Style::default().fg(MOCHA.accent).bold(),
        )),
        Line::from(vec![
            Span::styled("  G          ", Style::default().fg(MOCHA.accent)),
            Span::styled("Scroll to bottom", Style::default().fg(MOCHA.fg)),
        ]),
        Line::from(vec![
            Span::styled("  g          ", Style::default().fg(MOCHA.accent)),
            Span::styled("Scroll to top", Style::default().fg(MOCHA.fg)),
        ]),
    ];

    let paragraph = Paragraph::new(help_text).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(MOCHA.accent))
            .title(" Help ")
            .title_style(Style::default().fg(MOCHA.accent).bold())
            .style(Style::default().bg(MOCHA.bg))
            .padding(Padding::new(2, 2, 1, 1)),
    );

    frame.render_widget(paragraph, popup_area);
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}
