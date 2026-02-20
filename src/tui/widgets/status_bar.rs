use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::tui::app::{App, StatusLevel};
use crate::tui::theme::MOCHA;

pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    // If there's a status message, show it instead of keybinding hints
    let left_span = if let Some(ref msg) = app.status_message {
        let color = match msg.level {
            StatusLevel::Info => MOCHA.success,
            StatusLevel::Error => MOCHA.error,
        };
        Span::styled(format!(" {} ", msg.text), Style::default().fg(color))
    } else {
        let hints = match app.current_view {
            crate::tui::action::ViewId::Dashboard => {
                "j/k:navigate  Enter:open  a:alerts  L:logs  ?:help  q:quit"
            }
            crate::tui::action::ViewId::ProjectDetail => {
                "j/k:navigate  Enter:detail  s:spawn  K:kill  o:zellij  q:back"
            }
            crate::tui::action::ViewId::AgentDetail => "K:kill  o:zellij  q:back",
            crate::tui::action::ViewId::Alerts => "j/k:navigate  Tab:filter  q:back",
            crate::tui::action::ViewId::Logs => "j/k:scroll  g/G:top/bottom  q:back",
        };
        Span::styled(format!(" {hints} "), Style::default().fg(MOCHA.muted))
    };

    let left_width = left_span.width() as u16;

    let connection = if app.daemon_connected {
        Span::styled(" ● ", Style::default().fg(MOCHA.success))
    } else {
        Span::styled(" ○ ", Style::default().fg(MOCHA.error))
    };

    let now = chrono::Local::now().format("%H:%M:%S").to_string();

    let line = Line::from(vec![
        left_span,
        Span::styled(
            " ".repeat(area.width.saturating_sub(left_width + 12) as usize),
            Style::default(),
        ),
        connection,
        Span::styled(format!("{now} "), Style::default().fg(MOCHA.muted)),
    ]);

    let bar = Paragraph::new(line).style(Style::default().bg(MOCHA.surface0));
    frame.render_widget(bar, area);
}

#[cfg(test)]
mod tests {
    use ratatui::backend::TestBackend;

    use super::*;
    use crate::tui::app::StatusMessage;

    fn render_status_bar(app: &App) -> String {
        let backend = TestBackend::new(80, 1);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| {
                draw(frame, frame.area(), app);
            })
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        // Collect all cells into a string
        let mut output = String::new();
        for x in 0..buf.area.width {
            let cell = &buf[(x, 0)];
            output.push_str(cell.symbol());
        }
        output
    }

    #[test]
    fn test_shows_keybinding_hints_by_default() {
        let app = App::new();
        let output = render_status_bar(&app);
        assert!(output.contains("j/k:navigate"));
        assert!(output.contains("q:quit"));
    }

    #[test]
    fn test_shows_status_message_over_hints() {
        let mut app = App::new();
        app.status_message = Some(StatusMessage {
            text: "Agent spawned".to_string(),
            level: StatusLevel::Info,
        });
        let output = render_status_bar(&app);
        assert!(output.contains("Agent spawned"));
        assert!(!output.contains("j/k:navigate"));
    }

    #[test]
    fn test_shows_error_message() {
        let mut app = App::new();
        app.status_message = Some(StatusMessage {
            text: "Kill failed: timeout".to_string(),
            level: StatusLevel::Error,
        });
        let output = render_status_bar(&app);
        assert!(output.contains("Kill failed: timeout"));
    }

    #[test]
    fn test_connection_indicator() {
        let mut app = App::new();
        let disconnected = render_status_bar(&app);
        assert!(disconnected.contains('○'));

        app.daemon_connected = true;
        let connected = render_status_bar(&app);
        assert!(connected.contains('●'));
    }
}
