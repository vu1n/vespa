use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::Command;

/// Run a jj command in the given directory, returning stdout.
pub fn run_jj(dir: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("jj")
        .args(args)
        .current_dir(dir)
        .output()
        .context("failed to execute jj")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("jj {} failed: {}", args.join(" "), stderr.trim());
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Run a git command in the given directory, returning stdout.
pub fn run_git(dir: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .context("failed to execute git")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("git {} failed: {}", args.join(" "), stderr.trim());
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Bootstrap an anchor repo: git clone --local + jj git init --colocate.
pub fn bootstrap_anchor(source: &Path, anchor: &Path) -> Result<()> {
    if anchor.exists() {
        return Ok(());
    }

    let parent = anchor.parent().context("anchor has no parent directory")?;
    std::fs::create_dir_all(parent)?;

    let output = Command::new("git")
        .args([
            "clone",
            "--local",
            &source.to_string_lossy(),
            &anchor.to_string_lossy(),
        ])
        .output()
        .context("failed to git clone")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("git clone failed: {}", stderr.trim());
    }

    run_jj(anchor, &["git", "init", "--colocate"])?;
    Ok(())
}

/// Add a jj workspace for an agent.
pub fn add_workspace(anchor: &Path, workspace_path: &Path, name: &str) -> Result<()> {
    std::fs::create_dir_all(workspace_path)?;
    run_jj(
        anchor,
        &[
            "workspace",
            "add",
            &workspace_path.to_string_lossy(),
            "--name",
            name,
        ],
    )?;
    Ok(())
}

/// Get the current head commit id.
pub fn current_head(dir: &Path) -> Result<String> {
    run_jj(dir, &["log", "-r", "@", "--no-graph", "-T", "commit_id"])
}

/// Get changed files between two revisions.
pub fn diff_name_only(dir: &Path, from: &str, to: &str) -> Result<Vec<String>> {
    let output = run_jj(dir, &["diff", "--from", from, "--to", to, "--name-only"])?;
    Ok(output
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| l.to_string())
        .collect())
}

/// Get jj status text.
pub fn status_text(dir: &Path) -> Result<String> {
    run_jj(dir, &["status"])
}

/// Get jj log graph.
pub fn log_graph(dir: &Path, revset: Option<&str>) -> Result<String> {
    let mut args = vec!["log"];
    if let Some(rev) = revset {
        args.extend(["-r", rev]);
    }
    run_jj(dir, &args)
}

/// Check if a path is a git repository.
pub fn is_git_repo(path: &Path) -> bool {
    path.join(".git").exists() || path.join(".git").is_file()
}
