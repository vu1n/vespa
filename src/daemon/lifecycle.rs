use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use tokio::net::UnixListener;
use tokio::sync::RwLock;
use tracing::{error, info};

use crate::rpc::client::RpcClient;
use crate::state;
use crate::state::registry::load_registry;
use crate::types::VespaConfig;

use super::DaemonState;

/// Run haruko in the foreground (called when `vespa daemon start --foreground`).
pub async fn run_daemon(alerts_interval_secs: u64) -> Result<()> {
    state::ensure_base_dir()?;

    let socket_path = state::socket_path();

    // Singleton enforcement
    if socket_path.exists() {
        let client = RpcClient::new(Duration::from_secs(2));
        if client.ping() {
            println!("haruko is already running");
            return Ok(());
        }

        // Socket exists but haruko is dead — check if connection was refused
        match std::os::unix::net::UnixStream::connect(&socket_path) {
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => {
                info!("stale socket detected, removing");
                std::fs::remove_file(&socket_path)?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                // Already gone
            }
            Err(_) => {
                bail!(
                    "socket exists and connection failed with unexpected error; not safe to remove"
                );
            }
            Ok(_) => {
                // Should have been caught by ping above
                bail!("haruko appears to be running (socket accepts connections)");
            }
        }
    }

    let listener = UnixListener::bind(&socket_path)
        .with_context(|| format!("failed to bind socket at {}", socket_path.display()))?;

    // Set socket permissions to user-only
    let perms = std::fs::Permissions::from_mode(0o600);
    std::fs::set_permissions(&socket_path, perms)?;

    // Write PID file
    let pid = std::process::id();
    std::fs::write(state::pid_path(), pid.to_string())?;

    info!("haruko started (pid={pid})");

    let registry = load_registry().unwrap_or_default();
    let config = VespaConfig::default();
    let state = Arc::new(RwLock::new(DaemonState::new(config, registry)));

    // Spawn alert refresh task
    let alert_state = Arc::clone(&state);
    let alert_handle = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(alerts_interval_secs));
        loop {
            interval.tick().await;
            {
                let s = alert_state.read().await;
                if !s.running {
                    break;
                }
            }
            crate::daemon::alerts::refresh_alerts(&alert_state).await;
        }
    });

    // Spawn RPC server
    let server_state = Arc::clone(&state);
    let server_handle = tokio::spawn(async move {
        if let Err(e) = crate::rpc::server::serve(listener, server_state).await {
            error!("RPC server error: {e}");
        }
    });

    // Wait for shutdown signal
    let shutdown_state = Arc::clone(&state);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let s = shutdown_state.read().await;
            if !s.running {
                info!("haruko shutdown requested");
                break;
            }
        }
        // Clean up
        let _ = std::fs::remove_file(state::socket_path());
        let _ = std::fs::remove_file(state::pid_path());
        std::process::exit(0);
    });

    tokio::select! {
        _ = server_handle => {},
        _ = alert_handle => {},
    }

    Ok(())
}

/// Start haruko as a background process (re-exec self with --foreground).
pub fn start_daemon_background() -> Result<()> {
    let exe = std::env::current_exe().context("failed to get current executable")?;

    let child = std::process::Command::new(exe)
        .args(["daemon", "start", "--foreground"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .context("failed to spawn haruko")?;

    println!("haruko started (pid={})", child.id());
    Ok(())
}

/// Ensure haruko is running. If not, start it and poll until ready.
pub fn ensure_daemon_running(timeout: Duration) -> Result<()> {
    let client = RpcClient::new(Duration::from_secs(2));
    if client.ping() {
        return Ok(());
    }

    start_daemon_background()?;

    let start = std::time::Instant::now();
    let poll_interval = Duration::from_millis(100);

    while start.elapsed() < timeout {
        std::thread::sleep(poll_interval);
        if client.ping() {
            return Ok(());
        }
    }

    bail!("haruko failed to start within {}s", timeout.as_secs())
}

/// Stop haruko by sending daemon.stop RPC.
pub fn stop_daemon() -> Result<()> {
    let client = RpcClient::with_default_timeout();
    if !client.ping() {
        println!("haruko is not running");
        return Ok(());
    }
    client.call("daemon.stop", serde_json::json!({}))?;
    println!("haruko stopped");
    Ok(())
}

/// Check haruko status.
pub fn daemon_status() -> Result<()> {
    let client = RpcClient::new(Duration::from_secs(2));
    if client.ping() {
        println!("haruko is running");
        // Print PID if available
        if let Ok(pid) = std::fs::read_to_string(state::pid_path()) {
            println!("pid: {}", pid.trim());
        }
    } else {
        println!("haruko is not running");
    }
    Ok(())
}
