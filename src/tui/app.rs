use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::Result;
use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::prelude::*;
use ratatui::widgets::*;
use serde_json::Value;
use tokio::sync::mpsc;

use super::action::{Action, ViewId};
use super::event::{Event, EventLoop};
use super::views;
use super::widgets;

/// Data snapshot received from daemon via async RPC.
struct DaemonSnapshot {
    projects: Vec<Value>,
    alerts: Vec<Value>,
    connected: bool,
}

/// A status message shown temporarily in the status bar.
#[derive(Debug, Clone)]
pub struct StatusMessage {
    pub text: String,
    pub level: StatusLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusLevel {
    Info,
    Error,
}

/// Main TUI application state.
pub struct App {
    pub current_view: ViewId,
    pub nav_stack: Vec<ViewId>,
    pub running: bool,
    pub show_help: bool,

    // Data from daemon (updated asynchronously)
    pub projects: Vec<Value>,
    pub alerts: Vec<Value>,
    pub selected_project: Option<String>,
    pub selected_agent: Option<String>,

    // Cached agent data — refreshed on tick, not per-render
    pub cached_agents: Vec<Value>,

    // Selection states
    pub dashboard_state: TableState,
    pub project_agent_state: TableState,
    pub alerts_state: TableState,
    pub alert_filter: AlertFilter,

    // Logs
    pub log_scroll: u16,
    pub log_content: String,

    // Input mode for spawn agent
    pub input_mode: InputMode,
    pub input_buffer: String,
    pub input_field: InputField,
    // Stashed agent name while prompting for goal
    pub spawn_agent_name: Option<String>,

    // Connection
    pub daemon_connected: bool,

    // Spinner
    pub tick_count: u64,

    // Channel for receiving async RPC results
    data_rx: mpsc::Receiver<DaemonSnapshot>,
    data_tx: mpsc::Sender<DaemonSnapshot>,

    // Channel for status messages from background tasks
    status_rx: mpsc::Receiver<StatusMessage>,
    status_tx: mpsc::Sender<StatusMessage>,

    // Status message shown in status bar (auto-clears)
    pub status_message: Option<StatusMessage>,
    status_message_ttl: u8,

    // Guard to prevent overlapping refresh tasks
    refresh_in_flight: Arc<AtomicBool>,

    // Flag to request terminal suspend for zellij open
    pub suspend_for_zellij: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertFilter {
    All,
    High,
    Medium,
    Low,
}

impl AlertFilter {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::High,
            Self::High => Self::Medium,
            Self::Medium => Self::Low,
            Self::Low => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::High => "High",
            Self::Medium => "Medium",
            Self::Low => "Low",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Input,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputField {
    None,
    AgentName,
    AgentGoal,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        let (data_tx, data_rx) = mpsc::channel(4);
        let (status_tx, status_rx) = mpsc::channel(8);
        Self {
            current_view: ViewId::Dashboard,
            nav_stack: Vec::new(),
            running: true,
            show_help: false,
            projects: Vec::new(),
            alerts: Vec::new(),
            selected_project: None,
            selected_agent: None,
            cached_agents: Vec::new(),
            dashboard_state: TableState::default(),
            project_agent_state: TableState::default(),
            alerts_state: TableState::default(),
            alert_filter: AlertFilter::All,
            log_scroll: 0,
            log_content: String::new(),
            input_mode: InputMode::Normal,
            input_buffer: String::new(),
            input_field: InputField::None,
            spawn_agent_name: None,
            daemon_connected: false,
            tick_count: 0,
            data_rx,
            data_tx,
            status_rx,
            status_tx,
            status_message: None,
            status_message_ttl: 0,
            refresh_in_flight: Arc::new(AtomicBool::new(false)),
            suspend_for_zellij: None,
        }
    }

    pub async fn run(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    ) -> Result<()> {
        let tick_rate = Duration::from_millis(250); // 4Hz
        let render_rate = Duration::from_millis(33); // ~30fps
        let mut events = EventLoop::new(tick_rate, render_rate);

        // Kick off initial async data load
        self.request_data_refresh();

        while self.running {
            // Drain any ready daemon snapshots (non-blocking)
            while let Ok(snapshot) = self.data_rx.try_recv() {
                self.apply_snapshot(snapshot);
            }

            // Drain any status messages from background tasks
            while let Ok(msg) = self.status_rx.try_recv() {
                self.status_message_ttl = 20; // ~5s at 4Hz tick rate
                self.status_message = Some(msg);
            }

            // Handle zellij suspend request
            if let Some(session_name) = self.suspend_for_zellij.take() {
                self.open_zellij_session(terminal, &session_name)?;
                continue;
            }

            if let Some(event) = events.next().await {
                match event {
                    Event::Key(key) => {
                        let action = self.handle_key(key);
                        self.dispatch(action);
                    }
                    Event::Tick => {
                        self.tick_count += 1;
                        // Auto-clear status message after TTL
                        if self.status_message_ttl > 0 {
                            self.status_message_ttl -= 1;
                            if self.status_message_ttl == 0 {
                                self.status_message = None;
                            }
                        }
                        self.refresh_cached_agents();
                        self.request_data_refresh();
                        // Refresh logs from disk on tick (cheap read, only when viewing)
                        if self.current_view == ViewId::Logs
                            && let Ok(content) =
                                std::fs::read_to_string(crate::state::daemon_log_path())
                        {
                            self.log_content = content;
                        }
                    }
                    Event::Render => {
                        terminal.draw(|frame| self.draw(frame))?;
                    }
                    Event::Resize(_, _) => {}
                }
            }
        }

        Ok(())
    }

    /// Spawn a blocking task to fetch data from daemon.
    /// Guarded: skips if a refresh is already in-flight.
    fn request_data_refresh(&self) {
        // Skip if another refresh task is still running
        if self
            .refresh_in_flight
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }

        let tx = self.data_tx.clone();
        let flag = self.refresh_in_flight.clone();
        tokio::task::spawn_blocking(move || {
            // Drop guard ensures flag is cleared even on panic or early return
            let _guard = InFlightGuard(flag);
            let snapshot = fetch_daemon_snapshot_sync();
            let _ = tx.blocking_send(snapshot);
        });
    }

    /// Apply a daemon snapshot to app state.
    fn apply_snapshot(&mut self, snapshot: DaemonSnapshot) {
        self.daemon_connected = snapshot.connected;
        self.projects = snapshot.projects;
        self.alerts = snapshot.alerts;
        if self.dashboard_state.selected().is_none() && !self.projects.is_empty() {
            self.dashboard_state.select(Some(0));
        }
        // Refresh cached agents since projects may have changed
        self.refresh_cached_agents();
    }

    /// Refresh the cached_agents vec from disk. Called on tick.
    fn refresh_cached_agents(&mut self) {
        let Some(ref project_name) = self.selected_project else {
            self.cached_agents.clear();
            return;
        };

        let Some(project) = self
            .projects
            .iter()
            .find(|p| p.get("name").and_then(|v| v.as_str()) == Some(project_name))
        else {
            self.cached_agents.clear();
            return;
        };

        let Some(repo_id) = project.get("repo_id").and_then(|v| v.as_str()) else {
            self.cached_agents.clear();
            return;
        };

        self.cached_agents = crate::state::agents::load_agent_states(repo_id)
            .ok()
            .unwrap_or_default()
            .into_iter()
            .map(|a| serde_json::to_value(&a).unwrap_or_default())
            .collect();
    }

    /// Return cached agents (no disk IO).
    pub fn current_agents(&self) -> &[Value] {
        &self.cached_agents
    }

    fn handle_key(&mut self, key: crossterm::event::KeyEvent) -> Action {
        // Ctrl+C always quits
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return Action::Quit;
        }

        // Help overlay takes priority
        if self.show_help {
            return match key.code {
                KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') => Action::ToggleHelp,
                _ => Action::None,
            };
        }

        // Input mode: handle character input for spawn agent
        if self.input_mode == InputMode::Input {
            match key.code {
                KeyCode::Esc => {
                    self.input_mode = InputMode::Normal;
                    self.input_buffer.clear();
                    self.input_field = InputField::None;
                    self.spawn_agent_name = None;
                    return Action::None;
                }
                KeyCode::Enter => {
                    return self.handle_input_enter();
                }
                KeyCode::Backspace => {
                    self.input_buffer.pop();
                    return Action::None;
                }
                KeyCode::Char(c) => {
                    self.input_buffer.push(c);
                    return Action::None;
                }
                _ => return Action::None,
            }
        }

        // Normal mode keybindings
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => {
                if self.current_view == ViewId::Dashboard {
                    Action::Quit
                } else {
                    Action::NavigateBack
                }
            }
            KeyCode::Char('j') | KeyCode::Down => Action::SelectNext,
            KeyCode::Char('k') | KeyCode::Up => Action::SelectPrev,
            KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => Action::Enter,
            KeyCode::Char('h') | KeyCode::Left => Action::NavigateBack,
            KeyCode::Char('?') => Action::ToggleHelp,
            KeyCode::Char('r') => Action::Refresh,
            KeyCode::Char('a') => Action::NavigateTo(ViewId::Alerts),
            KeyCode::Char('L') => Action::NavigateTo(ViewId::Logs),
            KeyCode::Char('s') if self.current_view == ViewId::ProjectDetail => Action::SpawnAgent,
            KeyCode::Char('K')
                if matches!(
                    self.current_view,
                    ViewId::ProjectDetail | ViewId::AgentDetail
                ) =>
            {
                Action::KillAgent
            }
            KeyCode::Char('o')
                if matches!(
                    self.current_view,
                    ViewId::ProjectDetail | ViewId::AgentDetail
                ) =>
            {
                Action::OpenInZellij
            }
            KeyCode::Char('G') => Action::ScrollToBottom,
            KeyCode::Char('g') => Action::ScrollToTop,
            KeyCode::Tab if self.current_view == ViewId::Alerts => Action::FilterNext,
            _ => Action::None,
        }
    }

    /// Handle Enter key while in input mode (spawn agent flow).
    fn handle_input_enter(&mut self) -> Action {
        let text = self.input_buffer.trim().to_string();
        if text.is_empty() {
            return Action::None;
        }

        match self.input_field {
            InputField::AgentName => {
                // Stash name, move to goal prompt
                self.spawn_agent_name = Some(text);
                self.input_buffer.clear();
                self.input_field = InputField::AgentGoal;
                Action::None
            }
            InputField::AgentGoal => {
                // We have name + goal, do the spawn
                let agent_name = self
                    .spawn_agent_name
                    .take()
                    .unwrap_or_else(|| "agent".to_string());
                let goal = text;
                self.input_mode = InputMode::Normal;
                self.input_buffer.clear();
                self.input_field = InputField::None;

                if let Some(ref project) = self.selected_project {
                    let project = project.clone();
                    let data_tx = self.data_tx.clone();
                    let status_tx = self.status_tx.clone();
                    tokio::task::spawn_blocking(move || {
                        let client = crate::rpc::client::RpcClient::new(Duration::from_secs(10));
                        match client.call(
                            "spawn-agent",
                            serde_json::json!({
                                "project": project,
                                "agent": agent_name,
                                "goal": goal,
                                "status": "idle",
                                "no_tab": false,
                            }),
                        ) {
                            Ok(_) => {
                                let _ = status_tx.blocking_send(StatusMessage {
                                    text: "Agent spawned".to_string(),
                                    level: StatusLevel::Info,
                                });
                            }
                            Err(e) => {
                                let _ = status_tx.blocking_send(StatusMessage {
                                    text: format!("Spawn failed: {e}"),
                                    level: StatusLevel::Error,
                                });
                            }
                        }
                        // Trigger a data refresh after spawn
                        let snapshot = fetch_daemon_snapshot_sync();
                        let _ = data_tx.blocking_send(snapshot);
                    });
                }
                Action::None
            }
            InputField::None => Action::None,
        }
    }

    fn dispatch(&mut self, action: Action) {
        match action {
            Action::Quit => self.running = false,
            Action::NavigateTo(view) => {
                // #3 fix: don't push if already on the target view
                if self.current_view != view {
                    self.nav_stack.push(self.current_view);
                    self.current_view = view;
                }
            }
            Action::NavigateBack => {
                if self.input_mode == InputMode::Input {
                    self.input_mode = InputMode::Normal;
                    self.input_buffer.clear();
                    self.input_field = InputField::None;
                    self.spawn_agent_name = None;
                } else if let Some(prev) = self.nav_stack.pop() {
                    self.current_view = prev;
                }
            }
            Action::SelectNext => self.select_next(),
            Action::SelectPrev => self.select_prev(),
            Action::Enter => self.handle_enter(),
            Action::Refresh => self.request_data_refresh(),
            Action::ToggleHelp => self.show_help = !self.show_help,
            Action::ScrollToTop => self.log_scroll = 0,
            Action::ScrollToBottom => {
                let lines = self.log_content.lines().count() as u16;
                self.log_scroll = lines.saturating_sub(20);
            }
            Action::FilterNext => self.alert_filter = self.alert_filter.next(),
            Action::SpawnAgent => {
                // Enter input mode for agent name
                self.input_mode = InputMode::Input;
                self.input_field = InputField::AgentName;
                self.input_buffer.clear();
                self.spawn_agent_name = None;
            }
            Action::KillAgent => {
                self.kill_selected_agent();
            }
            Action::OpenInZellij => {
                self.initiate_open_in_zellij();
            }
            _ => {}
        }
    }

    fn select_next(&mut self) {
        match self.current_view {
            ViewId::Dashboard => {
                let len = self.projects.len();
                if len > 0 {
                    let i = self
                        .dashboard_state
                        .selected()
                        .map_or(0, |i| if i >= len - 1 { 0 } else { i + 1 });
                    self.dashboard_state.select(Some(i));
                }
            }
            ViewId::ProjectDetail => {
                let len = self.cached_agents.len();
                if len > 0 {
                    let i = self
                        .project_agent_state
                        .selected()
                        .map_or(0, |i| if i >= len - 1 { 0 } else { i + 1 });
                    self.project_agent_state.select(Some(i));
                }
            }
            ViewId::Alerts => {
                let alerts = self.filtered_alerts();
                let len = alerts.len();
                if len > 0 {
                    let i = self
                        .alerts_state
                        .selected()
                        .map_or(0, |i| if i >= len - 1 { 0 } else { i + 1 });
                    self.alerts_state.select(Some(i));
                }
            }
            ViewId::Logs => {
                self.log_scroll = self.log_scroll.saturating_add(1);
            }
            _ => {}
        }
    }

    fn select_prev(&mut self) {
        match self.current_view {
            ViewId::Dashboard => {
                let len = self.projects.len();
                if len > 0 {
                    let i = self
                        .dashboard_state
                        .selected()
                        .map_or(0, |i| if i == 0 { len - 1 } else { i - 1 });
                    self.dashboard_state.select(Some(i));
                }
            }
            ViewId::ProjectDetail => {
                let len = self.cached_agents.len();
                if len > 0 {
                    let i = self
                        .project_agent_state
                        .selected()
                        .map_or(0, |i| if i == 0 { len - 1 } else { i - 1 });
                    self.project_agent_state.select(Some(i));
                }
            }
            ViewId::Alerts => {
                let alerts = self.filtered_alerts();
                let len = alerts.len();
                if len > 0 {
                    let i = self
                        .alerts_state
                        .selected()
                        .map_or(0, |i| if i == 0 { len - 1 } else { i - 1 });
                    self.alerts_state.select(Some(i));
                }
            }
            ViewId::Logs => {
                self.log_scroll = self.log_scroll.saturating_sub(1);
            }
            _ => {}
        }
    }

    fn handle_enter(&mut self) {
        match self.current_view {
            ViewId::Dashboard => {
                if let Some(idx) = self.dashboard_state.selected()
                    && let Some(project) = self.projects.get(idx)
                {
                    self.selected_project = project
                        .get("name")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    self.project_agent_state = TableState::default();
                    self.refresh_cached_agents();
                    self.nav_stack.push(self.current_view);
                    self.current_view = ViewId::ProjectDetail;
                }
            }
            ViewId::ProjectDetail => {
                if let Some(idx) = self.project_agent_state.selected()
                    && let Some(agent) = self.cached_agents.get(idx)
                {
                    self.selected_agent = agent
                        .get("name")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    self.nav_stack.push(self.current_view);
                    self.current_view = ViewId::AgentDetail;
                }
            }
            _ => {}
        }
    }

    pub fn filtered_alerts(&self) -> Vec<Value> {
        match self.alert_filter {
            AlertFilter::All => self.alerts.clone(),
            AlertFilter::High => self
                .alerts
                .iter()
                .filter(|a| a.get("severity").and_then(|v| v.as_str()) == Some("high"))
                .cloned()
                .collect(),
            AlertFilter::Medium => self
                .alerts
                .iter()
                .filter(|a| a.get("severity").and_then(|v| v.as_str()) == Some("medium"))
                .cloned()
                .collect(),
            AlertFilter::Low => self
                .alerts
                .iter()
                .filter(|a| a.get("severity").and_then(|v| v.as_str()) == Some("low"))
                .cloned()
                .collect(),
        }
    }

    fn kill_selected_agent(&mut self) {
        let project = match &self.selected_project {
            Some(p) => p.clone(),
            None => return,
        };

        let agent = match self.current_view {
            ViewId::AgentDetail => self.selected_agent.clone(),
            ViewId::ProjectDetail => {
                if let Some(idx) = self.project_agent_state.selected() {
                    self.cached_agents.get(idx).and_then(|a| {
                        a.get("name")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string())
                    })
                } else {
                    None
                }
            }
            _ => None,
        };

        if let Some(agent_name) = agent {
            let data_tx = self.data_tx.clone();
            let status_tx = self.status_tx.clone();
            tokio::task::spawn_blocking(move || {
                let client = crate::rpc::client::RpcClient::new(Duration::from_secs(5));
                match client.call(
                    "kill-agent",
                    serde_json::json!({
                        "project": project,
                        "agent": agent_name,
                        "hard": false,
                    }),
                ) {
                    Ok(_) => {
                        let _ = status_tx.blocking_send(StatusMessage {
                            text: format!("Agent {agent_name} killed"),
                            level: StatusLevel::Info,
                        });
                    }
                    Err(e) => {
                        let _ = status_tx.blocking_send(StatusMessage {
                            text: format!("Kill failed: {e}"),
                            level: StatusLevel::Error,
                        });
                    }
                }
                // Refresh after kill
                let snapshot = fetch_daemon_snapshot_sync();
                let _ = data_tx.blocking_send(snapshot);
            });
        }
    }

    /// Prepare to suspend the TUI and open a zellij project session.
    fn initiate_open_in_zellij(&mut self) {
        let Some(ref project_name) = self.selected_project else {
            return;
        };
        let session_name = crate::zellij::project_session_name(project_name);
        self.suspend_for_zellij = Some(session_name);
    }

    /// Suspend the TUI, open zellij, resume TUI on return.
    fn open_zellij_session(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
        session_name: &str,
    ) -> Result<()> {
        // Restore terminal before handing off to zellij
        crossterm::terminal::disable_raw_mode()?;
        crossterm::execute!(
            terminal.backend_mut(),
            crossterm::terminal::LeaveAlternateScreen,
            crossterm::event::DisableMouseCapture
        )?;
        terminal.show_cursor()?;

        // Run zellij (blocking — user is now in zellij)
        if let Err(e) = crate::zellij::open_project_session(session_name) {
            self.status_message = Some(StatusMessage {
                text: format!("Zellij failed: {e}"),
                level: StatusLevel::Error,
            });
            self.status_message_ttl = 20;
        }

        // Re-enter TUI mode
        crossterm::terminal::enable_raw_mode()?;
        crossterm::execute!(
            terminal.backend_mut(),
            crossterm::terminal::EnterAlternateScreen,
            crossterm::event::EnableMouseCapture
        )?;
        terminal.clear()?;

        // Trigger a data refresh after returning
        self.request_data_refresh();
        Ok(())
    }

    fn draw(&mut self, frame: &mut Frame) {
        let main_area = if self.input_mode == InputMode::Input {
            // Reserve bottom line for input prompt
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(1), // header
                    Constraint::Min(0),    // main content
                    Constraint::Length(1), // input bar
                    Constraint::Length(1), // status bar
                ])
                .split(frame.area());

            widgets::header::draw(frame, chunks[0], self);
            self.draw_input_bar(frame, chunks[2]);
            widgets::status_bar::draw(frame, chunks[3], self);
            chunks[1]
        } else {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(1), // header
                    Constraint::Min(0),    // main content
                    Constraint::Length(1), // status bar
                ])
                .split(frame.area());

            widgets::header::draw(frame, chunks[0], self);
            widgets::status_bar::draw(frame, chunks[2], self);
            chunks[1]
        };

        // Main content
        match self.current_view {
            ViewId::Dashboard => views::dashboard::draw(frame, main_area, self),
            ViewId::ProjectDetail => views::project::draw(frame, main_area, self),
            ViewId::AgentDetail => views::agent::draw(frame, main_area, self),
            ViewId::Alerts => views::alerts::draw(frame, main_area, self),
            ViewId::Logs => views::logs::draw(frame, main_area, self),
        }

        // Help overlay
        if self.show_help {
            views::help::draw(frame, frame.area(), self);
        }
    }

    fn draw_input_bar(&self, frame: &mut Frame, area: Rect) {
        use crate::tui::theme::MOCHA;

        let prompt = match self.input_field {
            InputField::AgentName => "Agent name: ",
            InputField::AgentGoal => "Goal: ",
            InputField::None => "> ",
        };

        let line = Line::from(vec![
            Span::styled(prompt, Style::default().fg(MOCHA.accent).bold()),
            Span::styled(&self.input_buffer, Style::default().fg(MOCHA.fg)),
            Span::styled("█", Style::default().fg(MOCHA.accent)),
        ]);

        let bar = Paragraph::new(line).style(Style::default().bg(MOCHA.surface0));
        frame.render_widget(bar, area);
    }
}

/// RAII guard that clears the in-flight flag on drop.
struct InFlightGuard(Arc<AtomicBool>);

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Fetch a daemon snapshot synchronously (runs on blocking thread pool).
fn fetch_daemon_snapshot_sync() -> DaemonSnapshot {
    let client = crate::rpc::client::RpcClient::new(Duration::from_secs(2));
    let (projects, connected) = match client.call("status", serde_json::json!({})) {
        Ok(val) => {
            let projects = val
                .get("projects")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            (projects, true)
        }
        Err(_) => (Vec::new(), false),
    };

    let alerts = if connected {
        client
            .call("alerts", serde_json::json!({}))
            .ok()
            .and_then(|v| v.get("alerts").and_then(|a| a.as_array()).cloned())
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    DaemonSnapshot {
        projects,
        alerts,
        connected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_apply_snapshot_updates_state() {
        let mut app = App::new();
        assert!(!app.daemon_connected);
        assert!(app.projects.is_empty());
        assert!(app.alerts.is_empty());

        let snapshot = DaemonSnapshot {
            projects: vec![serde_json::json!({"name": "foo", "repo_id": "abc123"})],
            alerts: vec![serde_json::json!({"severity": "high", "message": "test"})],
            connected: true,
        };
        app.apply_snapshot(snapshot);

        assert!(app.daemon_connected);
        assert_eq!(app.projects.len(), 1);
        assert_eq!(app.alerts.len(), 1);
        // First project triggers auto-select
        assert_eq!(app.dashboard_state.selected(), Some(0));
    }

    #[test]
    fn test_apply_snapshot_disconnected() {
        let mut app = App::new();
        app.daemon_connected = true;

        let snapshot = DaemonSnapshot {
            projects: Vec::new(),
            alerts: Vec::new(),
            connected: false,
        };
        app.apply_snapshot(snapshot);

        assert!(!app.daemon_connected);
        assert!(app.projects.is_empty());
    }

    #[test]
    fn test_inflight_guard_prevents_overlap() {
        let flag = Arc::new(AtomicBool::new(false));

        // Acquire: simulate a running refresh
        assert!(
            flag.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
        );

        // Second acquire should fail (task already in-flight)
        assert!(
            flag.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_err()
        );

        // Drop guard clears the flag
        {
            let _guard = InFlightGuard(flag.clone());
            assert!(flag.load(Ordering::SeqCst)); // still true inside scope
        }
        assert!(!flag.load(Ordering::SeqCst)); // cleared after drop
    }

    #[test]
    fn test_inflight_guard_clears_on_panic() {
        let flag = Arc::new(AtomicBool::new(true));
        let flag2 = flag.clone();

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = InFlightGuard(flag2);
            panic!("simulated panic");
        }));

        assert!(result.is_err());
        assert!(!flag.load(Ordering::SeqCst)); // flag was cleared despite panic
    }

    #[test]
    fn test_status_message_lifecycle() {
        let mut app = App::new();
        assert!(app.status_message.is_none());

        // Simulate receiving a status message
        app.status_message = Some(StatusMessage {
            text: "Agent spawned".to_string(),
            level: StatusLevel::Info,
        });
        app.status_message_ttl = 3;

        // Tick down
        app.status_message_ttl -= 1;
        assert_eq!(app.status_message_ttl, 2);
        assert!(app.status_message.is_some());

        app.status_message_ttl -= 1;
        app.status_message_ttl -= 1;
        assert_eq!(app.status_message_ttl, 0);
        // TTL expired — main loop would clear it
        app.status_message = None;
        assert!(app.status_message.is_none());
    }

    #[test]
    fn test_status_channel_delivery() {
        let mut app = App::new();

        // Send a status message through the channel
        app.status_tx
            .try_send(StatusMessage {
                text: "Kill failed: timeout".to_string(),
                level: StatusLevel::Error,
            })
            .unwrap();

        // Drain like the main loop does
        while let Ok(msg) = app.status_rx.try_recv() {
            app.status_message_ttl = 20;
            app.status_message = Some(msg);
        }

        let msg = app.status_message.as_ref().unwrap();
        assert_eq!(msg.text, "Kill failed: timeout");
        assert_eq!(msg.level, StatusLevel::Error);
        assert_eq!(app.status_message_ttl, 20);
    }

    #[test]
    fn test_nav_stack_no_duplicate() {
        let mut app = App::new();
        assert_eq!(app.current_view, ViewId::Dashboard);

        // Navigate to Alerts
        app.dispatch(Action::NavigateTo(ViewId::Alerts));
        assert_eq!(app.current_view, ViewId::Alerts);
        assert_eq!(app.nav_stack.len(), 1);

        // Navigate to Alerts again — should NOT push duplicate
        app.dispatch(Action::NavigateTo(ViewId::Alerts));
        assert_eq!(app.current_view, ViewId::Alerts);
        assert_eq!(app.nav_stack.len(), 1);
    }

    #[test]
    fn test_cached_agents_empty_without_selection() {
        let app = App::new();
        assert!(app.current_agents().is_empty());
    }

    #[test]
    fn test_alert_filter_cycle() {
        assert_eq!(AlertFilter::All.next(), AlertFilter::High);
        assert_eq!(AlertFilter::High.next(), AlertFilter::Medium);
        assert_eq!(AlertFilter::Medium.next(), AlertFilter::Low);
        assert_eq!(AlertFilter::Low.next(), AlertFilter::All);
    }

    #[test]
    fn test_filtered_alerts() {
        let mut app = App::new();
        app.alerts = vec![
            serde_json::json!({"severity": "high", "message": "a"}),
            serde_json::json!({"severity": "medium", "message": "b"}),
            serde_json::json!({"severity": "low", "message": "c"}),
            serde_json::json!({"severity": "high", "message": "d"}),
        ];

        app.alert_filter = AlertFilter::All;
        assert_eq!(app.filtered_alerts().len(), 4);

        app.alert_filter = AlertFilter::High;
        assert_eq!(app.filtered_alerts().len(), 2);

        app.alert_filter = AlertFilter::Medium;
        assert_eq!(app.filtered_alerts().len(), 1);

        app.alert_filter = AlertFilter::Low;
        assert_eq!(app.filtered_alerts().len(), 1);
    }
}
