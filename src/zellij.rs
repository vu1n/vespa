use anyhow::{Context, Result};
use std::process::Command;

/// Check if zellij is available on PATH.
pub fn is_available() -> bool {
    Command::new("zellij")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// List active zellij sessions.
pub fn list_sessions() -> Result<Vec<String>> {
    let output = Command::new("zellij")
        .args(["list-sessions", "--no-formatting"])
        .output()
        .context("failed to list zellij sessions")?;

    if !output.status.success() {
        return Ok(Vec::new());
    }

    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect())
}

/// Check if a specific session exists.
pub fn has_session(name: &str) -> Result<bool> {
    let sessions = list_sessions()?;
    Ok(sessions.iter().any(|s| s.starts_with(name)))
}

/// Sanitize a project name for use as a zellij session name.
pub fn sanitize_session_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// Get the zellij session name for a project.
pub fn project_session_name(project_name: &str) -> String {
    format!("vespa-{}", sanitize_session_name(project_name))
}

/// Create a new tab in a zellij session for an agent.
pub fn create_agent_tab(session: &str, agent_name: &str, cwd: &str) -> Result<()> {
    let output = Command::new("zellij")
        .args([
            "action",
            "--session",
            session,
            "new-tab",
            "--name",
            agent_name,
            "--cwd",
            cwd,
        ])
        .output()
        .context("failed to create zellij tab")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("zellij new-tab failed: {}", stderr.trim());
    }

    Ok(())
}

/// Open or attach to a project session.
pub fn open_project_session(session_name: &str) -> Result<()> {
    let status = Command::new("zellij")
        .args(["attach", session_name])
        .status()
        .context("failed to attach to zellij session")?;

    if !status.success() {
        // Session doesn't exist, create it
        let status = Command::new("zellij")
            .args(["--session", session_name])
            .status()
            .context("failed to create zellij session")?;

        if !status.success() {
            anyhow::bail!("failed to create zellij session {session_name}");
        }
    }

    Ok(())
}
