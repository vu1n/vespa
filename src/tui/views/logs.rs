use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::tui::app::App;
use crate::tui::theme::MOCHA;

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    let lines: Vec<Line> = app
        .log_content
        .lines()
        .enumerate()
        .map(|(i, line)| {
            let style = if line.contains("ERROR") {
                Style::default().fg(MOCHA.error)
            } else if line.contains("WARN") {
                Style::default().fg(MOCHA.warning)
            } else if line.contains("INFO") {
                Style::default().fg(MOCHA.accent)
            } else {
                Style::default().fg(MOCHA.fg)
            };
            Line::from(vec![
                Span::styled(format!("{:>5} ", i + 1), Style::default().fg(MOCHA.muted)),
                Span::styled(line.to_string(), style),
            ])
        })
        .collect();

    let total_lines = lines.len() as u16;

    let paragraph = Paragraph::new(lines).scroll((app.log_scroll, 0)).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(MOCHA.surface1))
            .title(format!(" Logs — {}/{} ", app.log_scroll + 1, total_lines))
            .title_style(Style::default().fg(MOCHA.accent).bold()),
    );

    frame.render_widget(paragraph, area);
}
