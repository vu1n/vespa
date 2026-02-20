use anyhow::Result;
use clap::Parser;
use serde_json::json;

use vespa::cli::{Cli, Commands, DaemonAction, ProjectsAction};
use vespa::daemon::lifecycle;
use vespa::rpc::client::RpcClient;
use vespa::state;

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        // No subcommand → launch TUI
        None => {
            vespa::tui::run().await?;
        }

        // Daemon lifecycle
        Some(Commands::Daemon { action }) => match action {
            DaemonAction::Start { foreground } => {
                if foreground {
                    setup_daemon_logging()?;
                    lifecycle::run_daemon(30).await?;
                } else {
                    state::ensure_base_dir()?;
                    lifecycle::start_daemon_background()?;
                }
            }
            DaemonAction::Stop => {
                lifecycle::stop_daemon()?;
            }
            DaemonAction::Status => {
                lifecycle::daemon_status()?;
            }
        },

        // Project management
        Some(Commands::Projects { action }) => {
            lifecycle::ensure_daemon_running(std::time::Duration::from_secs(5))?;
            let client = RpcClient::with_default_timeout();

            match action {
                ProjectsAction::Add { path, name, base } => {
                    let mut params = json!({"path": path});
                    if let Some(n) = name {
                        params["name"] = json!(n);
                    }
                    if let Some(b) = base {
                        params["base"] = json!(b);
                    }
                    let result = client.call("projects.add", params)?;
                    let name = result.get("name").and_then(|v| v.as_str()).unwrap_or("?");
                    let repo_id = result
                        .get("repo_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("?");
                    println!("added project '{name}' (repo_id={repo_id})");
                }
                ProjectsAction::List => {
                    let result = client.call("projects.list", json!({}))?;
                    if let Some(projects) = result.get("projects").and_then(|v| v.as_array()) {
                        if projects.is_empty() {
                            println!("no projects");
                        } else {
                            for p in projects {
                                let name = p.get("name").and_then(|v| v.as_str()).unwrap_or("?");
                                let path = p.get("path").and_then(|v| v.as_str()).unwrap_or("?");
                                let repo_id =
                                    p.get("repo_id").and_then(|v| v.as_str()).unwrap_or("?");
                                println!("{name}  {repo_id}  {path}");
                            }
                        }
                    }
                }
                ProjectsAction::Remove { project } => {
                    let result = client.call("projects.remove", json!({"project": project}))?;
                    let removed = result
                        .get("removed")
                        .and_then(|v| v.as_str())
                        .unwrap_or("?");
                    println!("removed project '{removed}'");
                }
            }
        }

        // Spawn agent
        Some(Commands::Spawn {
            project,
            agent,
            goal,
            base,
            status,
            no_tab,
        }) => {
            lifecycle::ensure_daemon_running(std::time::Duration::from_secs(5))?;
            let client = RpcClient::with_default_timeout();
            let mut params = json!({
                "project": project,
                "agent": agent,
                "status": status,
                "no_tab": no_tab,
            });
            if let Some(g) = goal {
                params["goal"] = json!(g);
            }
            if let Some(b) = base {
                params["base"] = json!(b);
            }
            let result = client.call("spawn-agent", params)?;
            let name = result.get("agent").and_then(|v| v.as_str()).unwrap_or("?");
            let path = result.get("path").and_then(|v| v.as_str()).unwrap_or("?");
            println!("spawned agent '{name}' at {path}");
        }

        // Kill agent
        Some(Commands::Kill {
            project,
            agent,
            hard,
            no_confirm,
        }) => {
            if !no_confirm && !hard {
                eprint!("kill agent '{agent}' in project '{project}'? [y/N] ");
                let mut input = String::new();
                std::io::stdin().read_line(&mut input)?;
                if !input.trim().eq_ignore_ascii_case("y") {
                    println!("cancelled");
                    return Ok(());
                }
            }
            lifecycle::ensure_daemon_running(std::time::Duration::from_secs(5))?;
            let client = RpcClient::with_default_timeout();
            let result = client.call(
                "kill-agent",
                json!({
                    "project": project,
                    "agent": agent,
                    "hard": hard,
                }),
            )?;
            let action = result.get("action").and_then(|v| v.as_str()).unwrap_or("?");
            println!("agent '{agent}': {action}");
        }

        // Status
        Some(Commands::Status { project }) => {
            lifecycle::ensure_daemon_running(std::time::Duration::from_secs(5))?;
            let client = RpcClient::with_default_timeout();
            let mut params = json!({});
            if let Some(p) = project {
                params["project"] = json!(p);
            }
            let result = client.call("status", params)?;
            if let Some(projects) = result.get("projects").and_then(|v| v.as_array()) {
                for p in projects {
                    let name = p.get("name").and_then(|v| v.as_str()).unwrap_or("?");
                    let agents = p.get("agents");
                    let total = agents
                        .and_then(|a| a.get("total"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    let working = agents
                        .and_then(|a| a.get("working"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    let idle = agents
                        .and_then(|a| a.get("idle"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    let blocked = agents
                        .and_then(|a| a.get("blocked"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    let done = agents
                        .and_then(|a| a.get("done"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    println!("{name}: {total} agents (W:{working} I:{idle} B:{blocked} D:{done})");
                }
            }
        }

        // Alerts
        Some(Commands::Alerts { project }) => {
            lifecycle::ensure_daemon_running(std::time::Duration::from_secs(5))?;
            let client = RpcClient::with_default_timeout();
            let mut params = json!({});
            if let Some(p) = project {
                params["project"] = json!(p);
            }
            let result = client.call("alerts", params)?;
            if let Some(alerts) = result.get("alerts").and_then(|v| v.as_array()) {
                if alerts.is_empty() {
                    println!("no alerts");
                } else {
                    for a in alerts {
                        let severity = a.get("severity").and_then(|v| v.as_str()).unwrap_or("?");
                        let alert_type =
                            a.get("alert_type").and_then(|v| v.as_str()).unwrap_or("?");
                        let message = a.get("message").and_then(|v| v.as_str()).unwrap_or("?");
                        println!("[{severity}] {alert_type}: {message}");
                    }
                }
            }
        }

        // Logs
        Some(Commands::Logs) => {
            let path = state::daemon_log_path();
            println!("{}", path.display());
        }

        // Paths
        Some(Commands::Paths) => {
            state::print_paths();
        }
    }

    Ok(())
}

fn setup_daemon_logging() -> Result<()> {
    use tracing_subscriber::EnvFilter;

    let log_path = state::daemon_log_path();
    if let Some(parent) = log_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let file_appender =
        tracing_appender::rolling::never(log_path.parent().unwrap(), log_path.file_name().unwrap());

    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("vespa=info".parse()?))
        .with_writer(file_appender)
        .with_ansi(false)
        .init();

    Ok(())
}
