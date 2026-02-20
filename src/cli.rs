use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(name = "vespa", about = "Multi-agent coding cockpit", version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Manage haruko (background daemon)
    Daemon {
        #[command(subcommand)]
        action: DaemonAction,
    },

    /// Manage projects
    Projects {
        #[command(subcommand)]
        action: ProjectsAction,
    },

    /// Spawn a new agent workspace
    Spawn {
        /// Project name or reference
        project: String,
        /// Agent name
        agent: String,
        /// Goal for the agent
        #[arg(long)]
        goal: Option<String>,
        /// Base revision override
        #[arg(long)]
        base: Option<String>,
        /// Initial status
        #[arg(long, default_value = "idle")]
        status: String,
        /// Don't create a zellij tab
        #[arg(long)]
        no_tab: bool,
    },

    /// Kill an agent
    Kill {
        /// Project name or reference
        project: String,
        /// Agent name
        agent: String,
        /// Hard kill (move to trash)
        #[arg(long)]
        hard: bool,
        /// Skip confirmation
        #[arg(long)]
        no_confirm: bool,
    },

    /// Show project/agent status
    Status {
        /// Project name or reference (optional)
        project: Option<String>,
    },

    /// Show alerts
    Alerts {
        /// Project name or reference (optional)
        project: Option<String>,
    },

    /// Show haruko logs
    Logs,

    /// Print resolved data/socket/log paths
    Paths,
}

#[derive(Subcommand, Debug)]
pub enum DaemonAction {
    /// Start haruko
    Start {
        /// Run in foreground (used internally)
        #[arg(long, hide = true)]
        foreground: bool,
    },
    /// Stop haruko
    Stop,
    /// Check haruko status
    Status,
}

#[derive(Subcommand, Debug)]
pub enum ProjectsAction {
    /// Add a project
    Add {
        /// Path to git repository
        path: String,
        /// Project name (defaults to directory name)
        #[arg(long)]
        name: Option<String>,
        /// Base revision
        #[arg(long)]
        base: Option<String>,
    },
    /// List all projects
    List,
    /// Remove a project from registry
    Remove {
        /// Project name or reference
        project: String,
    },
}
