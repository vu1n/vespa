pub mod agents;
pub mod json;
pub mod registry;

use std::path::PathBuf;
use std::sync::LazyLock;

/// Base directory for all vespa data.
/// Uses $VESPA_DATA_DIR if set, otherwise ~/.local/share/vespa/
/// (hardcoded XDG convention, same as zellij — not dirs::data_dir() which gives ~/Library/Application Support/ on macOS)
pub static VESPA_BASE_DIR: LazyLock<PathBuf> = LazyLock::new(|| {
    if let Ok(dir) = std::env::var("VESPA_DATA_DIR") {
        PathBuf::from(dir)
    } else {
        let home = std::env::var("HOME").expect("HOME not set");
        PathBuf::from(home).join(".local/share/vespa")
    }
});

/// Ensure the base directory exists.
pub fn ensure_base_dir() -> std::io::Result<()> {
    std::fs::create_dir_all(VESPA_BASE_DIR.as_path())
}

pub fn socket_path() -> PathBuf {
    VESPA_BASE_DIR.join("haruko.sock")
}

pub fn pid_path() -> PathBuf {
    VESPA_BASE_DIR.join("haruko.pid")
}

pub fn daemon_log_path() -> PathBuf {
    VESPA_BASE_DIR.join("haruko.log")
}

pub fn layouts_dir() -> PathBuf {
    VESPA_BASE_DIR.join("layouts")
}

pub fn projects_dir() -> PathBuf {
    VESPA_BASE_DIR.join("projects")
}

pub fn registry_path() -> PathBuf {
    VESPA_BASE_DIR.join("registry.json")
}

pub fn project_dir(repo_id: &str) -> PathBuf {
    projects_dir().join(repo_id)
}

pub fn anchor_dir(repo_id: &str) -> PathBuf {
    project_dir(repo_id).join("anchor")
}

pub fn workspaces_dir(repo_id: &str) -> PathBuf {
    project_dir(repo_id).join("workspaces")
}

pub fn agents_dir(repo_id: &str) -> PathBuf {
    project_dir(repo_id).join("agents")
}

pub fn agent_json_path(repo_id: &str, agent_name: &str) -> PathBuf {
    agents_dir(repo_id).join(format!("{agent_name}.json"))
}

pub fn trash_dir(repo_id: &str) -> PathBuf {
    project_dir(repo_id).join(".vespa-trash")
}

pub fn meta_json_path(repo_id: &str) -> PathBuf {
    project_dir(repo_id).join("meta.json")
}

/// Compute a repo_id from a canonical path: sha256(path)[:12]
pub fn repo_id_for_path(path: &std::path::Path) -> anyhow::Result<String> {
    use sha2::{Digest, Sha256};
    let canonical = path.canonicalize()?;
    let mut hasher = Sha256::new();
    hasher.update(canonical.to_string_lossy().as_bytes());
    let result = hasher.finalize();
    Ok(hex::encode(result)[..12].to_string())
}

/// Print all resolved paths for debugging.
pub fn print_paths() {
    println!("base_dir:    {}", VESPA_BASE_DIR.display());
    println!("socket:      {}", socket_path().display());
    println!("pid:         {}", pid_path().display());
    println!("daemon_log:  {}", daemon_log_path().display());
    println!("layouts:     {}", layouts_dir().display());
    println!("projects:    {}", projects_dir().display());
    println!("registry:    {}", registry_path().display());
}
