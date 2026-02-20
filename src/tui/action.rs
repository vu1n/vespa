/// Actions that can be dispatched in the TUI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Quit,
    NavigateTo(ViewId),
    NavigateBack,
    SelectNext,
    SelectPrev,
    Enter,
    Refresh,
    SpawnAgent,
    KillAgent,
    OpenInZellij,
    ToggleHelp,
    ScrollDown,
    ScrollUp,
    ScrollToTop,
    ScrollToBottom,
    FilterNext,
    Tick,
    Render,
    None,
}

/// View identifiers for navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ViewId {
    Dashboard,
    ProjectDetail,
    AgentDetail,
    Alerts,
    Logs,
}

impl std::fmt::Display for ViewId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ViewId::Dashboard => write!(f, "Dashboard"),
            ViewId::ProjectDetail => write!(f, "Project"),
            ViewId::AgentDetail => write!(f, "Agent"),
            ViewId::Alerts => write!(f, "Alerts"),
            ViewId::Logs => write!(f, "Logs"),
        }
    }
}
