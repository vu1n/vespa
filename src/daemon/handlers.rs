use std::sync::Arc;

use serde_json::{Value, json};
use tokio::sync::RwLock;
use tracing::info;

use crate::rpc::protocol::{RpcRequest, RpcResponse};

use super::DaemonState;

/// Dispatch an RPC request to the appropriate handler.
pub async fn dispatch(req: &RpcRequest, state: &Arc<RwLock<DaemonState>>) -> RpcResponse {
    info!("RPC: {} (id={})", req.method, req.id);

    match req.method.as_str() {
        "daemon.ping" => handle_ping(req),
        "daemon.stop" => handle_stop(req, state).await,
        "projects.add" => handle_projects_add(req, state).await,
        "projects.list" => handle_projects_list(req, state).await,
        "projects.remove" => handle_projects_remove(req, state).await,
        "spawn-agent" => handle_spawn_agent(req, state).await,
        "kill-agent" => handle_kill_agent(req, state).await,
        "status" => handle_status(req, state).await,
        "agent-status" => handle_agent_status(req, state).await,
        "alerts" => handle_alerts(req, state).await,
        "logs.list" => handle_logs_list(req),
        _ => RpcResponse::error(&req.id, &format!("unknown method: {}", req.method)),
    }
}

fn handle_ping(req: &RpcRequest) -> RpcResponse {
    RpcResponse::success(&req.id, json!({"status": "ok"}))
}

async fn handle_stop(req: &RpcRequest, state: &Arc<RwLock<DaemonState>>) -> RpcResponse {
    {
        let mut s = state.write().await;
        s.running = false;
    }
    RpcResponse::success(&req.id, json!({"status": "stopping"}))
}

async fn handle_projects_add(req: &RpcRequest, state: &Arc<RwLock<DaemonState>>) -> RpcResponse {
    let path = match req.params.get("path").and_then(|v| v.as_str()) {
        Some(p) => p,
        None => return RpcResponse::error(&req.id, "missing 'path' parameter"),
    };
    let name_override = req.params.get("name").and_then(|v| v.as_str());
    let base_rev = req
        .params
        .get("base")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let path_buf = std::path::Path::new(path);
    let canonical = match path_buf.canonicalize() {
        Ok(p) => p,
        Err(e) => return RpcResponse::error(&req.id, &format!("invalid path: {e}")),
    };

    if !crate::jj::is_git_repo(&canonical) {
        return RpcResponse::error(&req.id, "path is not a git repository");
    }

    let repo_id = match crate::state::repo_id_for_path(&canonical) {
        Ok(id) => id,
        Err(e) => return RpcResponse::error(&req.id, &format!("failed to compute repo_id: {e}")),
    };

    let mut s = state.write().await;

    // Check for duplicate
    if s.registry.projects.iter().any(|p| p.repo_id == repo_id) {
        return RpcResponse::error(&req.id, "project already registered");
    }

    let dir_name = canonical
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "project".to_string());
    let base_name = name_override.unwrap_or(&dir_name);
    let name = crate::state::registry::unique_name(&s.registry, base_name);

    let config = &s.config;
    let base = base_rev.unwrap_or_else(|| config.default_base_rev.clone());

    let project = crate::types::Project::new(
        repo_id.clone(),
        name.clone(),
        canonical.to_string_lossy().to_string(),
        base,
    );

    // Create project directories
    let project_dir = crate::state::project_dir(&repo_id);
    if let Err(e) = std::fs::create_dir_all(&project_dir) {
        return RpcResponse::error(&req.id, &format!("failed to create project dir: {e}"));
    }
    if let Err(e) = std::fs::create_dir_all(crate::state::agents_dir(&repo_id)) {
        return RpcResponse::error(&req.id, &format!("failed to create agents dir: {e}"));
    }
    if let Err(e) = std::fs::create_dir_all(crate::state::workspaces_dir(&repo_id)) {
        return RpcResponse::error(&req.id, &format!("failed to create workspaces dir: {e}"));
    }

    // Write meta.json
    let meta = crate::types::project::ProjectMeta {
        project: project.clone(),
    };
    if let Err(e) = crate::state::json::write_json(&crate::state::meta_json_path(&repo_id), &meta) {
        return RpcResponse::error(&req.id, &format!("failed to write meta.json: {e}"));
    }

    // Bootstrap jj anchor
    let anchor = crate::state::anchor_dir(&repo_id);
    if let Err(e) = crate::jj::bootstrap_anchor(&canonical, &anchor) {
        return RpcResponse::error(&req.id, &format!("failed to bootstrap anchor: {e}"));
    }

    // Update registry
    let entry = crate::state::registry::RegistryEntry::from(&project);
    s.registry.projects.push(entry);
    if let Err(e) = crate::state::registry::save_registry(&s.registry) {
        return RpcResponse::error(&req.id, &format!("failed to save registry: {e}"));
    }

    RpcResponse::success(
        &req.id,
        json!({
            "repo_id": repo_id,
            "name": name,
        }),
    )
}

async fn handle_projects_list(req: &RpcRequest, state: &Arc<RwLock<DaemonState>>) -> RpcResponse {
    let s = state.read().await;
    let projects: Vec<Value> = s
        .registry
        .projects
        .iter()
        .map(|p| {
            json!({
                "repo_id": p.repo_id,
                "name": p.name,
                "path": p.path,
            })
        })
        .collect();
    RpcResponse::success(&req.id, json!({"projects": projects}))
}

async fn handle_projects_remove(req: &RpcRequest, state: &Arc<RwLock<DaemonState>>) -> RpcResponse {
    let reference = match req.params.get("project").and_then(|v| v.as_str()) {
        Some(p) => p.to_string(),
        None => return RpcResponse::error(&req.id, "missing 'project' parameter"),
    };

    let mut s = state.write().await;
    let idx = s.registry.projects.iter().position(|p| {
        p.name == reference || p.repo_id.starts_with(&reference) || p.path == reference
    });

    match idx {
        Some(i) => {
            let removed = s.registry.projects.remove(i);
            if let Err(e) = crate::state::registry::save_registry(&s.registry) {
                return RpcResponse::error(&req.id, &format!("failed to save registry: {e}"));
            }
            RpcResponse::success(&req.id, json!({"removed": removed.name}))
        }
        None => RpcResponse::error(&req.id, &format!("project not found: {reference}")),
    }
}

async fn handle_spawn_agent(req: &RpcRequest, state: &Arc<RwLock<DaemonState>>) -> RpcResponse {
    let project_ref = match req.params.get("project").and_then(|v| v.as_str()) {
        Some(p) => p.to_string(),
        None => return RpcResponse::error(&req.id, "missing 'project' parameter"),
    };
    let agent_raw = match req.params.get("agent").and_then(|v| v.as_str()) {
        Some(a) => a.to_string(),
        None => return RpcResponse::error(&req.id, "missing 'agent' parameter"),
    };
    let goal = req
        .params
        .get("goal")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let base_override = req
        .params
        .get("base")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let status_str = req
        .params
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("idle");
    let no_tab = req
        .params
        .get("no_tab")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let s = state.read().await;
    let entry = match crate::state::registry::resolve_project(&s.registry, &project_ref) {
        Some(e) => e.clone(),
        None => return RpcResponse::error(&req.id, &format!("project not found: {project_ref}")),
    };
    drop(s);

    let agent_name = crate::state::agents::normalize_agent_name(&agent_raw);
    let repo_id = &entry.repo_id;

    // Check if agent already exists
    if crate::state::agent_json_path(repo_id, &agent_name).exists() {
        return RpcResponse::error(&req.id, &format!("agent already exists: {agent_name}"));
    }

    let base_rev = base_override.unwrap_or_else(|| {
        // Load project meta for base rev
        let meta_path = crate::state::meta_json_path(repo_id);
        crate::state::json::read_json::<crate::types::project::ProjectMeta>(&meta_path)
            .ok()
            .flatten()
            .map(|m| m.project.base_rev)
            .unwrap_or_else(|| "trunk()".to_string())
    });

    let status: crate::types::AgentStatus = match status_str {
        "idle" => crate::types::AgentStatus::Idle,
        "working" => crate::types::AgentStatus::Working,
        "blocked" => crate::types::AgentStatus::Blocked,
        "done" => crate::types::AgentStatus::Done,
        _ => return RpcResponse::error(&req.id, &format!("invalid status: {status_str}")),
    };

    // Create workspace via jj
    let anchor = crate::state::anchor_dir(repo_id);
    let ws_path = crate::state::workspaces_dir(repo_id).join(&agent_name);
    if let Err(e) = crate::jj::add_workspace(&anchor, &ws_path, &agent_name) {
        return RpcResponse::error(&req.id, &format!("failed to create workspace: {e}"));
    }

    // Write agent JSON
    let mut agent = crate::types::Agent::new(
        agent_name.clone(),
        ws_path.to_string_lossy().to_string(),
        goal,
        base_rev,
    );
    agent.status = status;

    if let Err(e) = crate::state::agents::save_agent(repo_id, &agent) {
        return RpcResponse::error(&req.id, &format!("failed to save agent: {e}"));
    }

    // Optionally create zellij tab
    if !no_tab && crate::zellij::is_available() {
        let session = crate::zellij::project_session_name(&entry.name);
        let _ = crate::zellij::create_agent_tab(&session, &agent_name, &ws_path.to_string_lossy());
    }

    RpcResponse::success(
        &req.id,
        json!({
            "agent": agent_name,
            "path": ws_path.to_string_lossy(),
        }),
    )
}

async fn handle_kill_agent(req: &RpcRequest, state: &Arc<RwLock<DaemonState>>) -> RpcResponse {
    let project_ref = match req.params.get("project").and_then(|v| v.as_str()) {
        Some(p) => p.to_string(),
        None => return RpcResponse::error(&req.id, "missing 'project' parameter"),
    };
    let agent_name = match req.params.get("agent").and_then(|v| v.as_str()) {
        Some(a) => a.to_string(),
        None => return RpcResponse::error(&req.id, "missing 'agent' parameter"),
    };
    let hard = req
        .params
        .get("hard")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let s = state.read().await;
    let entry = match crate::state::registry::resolve_project(&s.registry, &project_ref) {
        Some(e) => e.clone(),
        None => return RpcResponse::error(&req.id, &format!("project not found: {project_ref}")),
    };
    drop(s);

    let repo_id = &entry.repo_id;

    // Normalize agent name for lookup
    let normalized = crate::state::agents::normalize_agent_name(&agent_name);
    let lookup_name = if crate::state::agent_json_path(repo_id, &normalized).exists() {
        normalized
    } else if crate::state::agent_json_path(repo_id, &agent_name).exists() {
        agent_name.clone()
    } else {
        return RpcResponse::error(&req.id, &format!("agent not found: {agent_name}"));
    };

    if hard {
        if let Err(e) = crate::state::agents::trash_agent(repo_id, &lookup_name) {
            return RpcResponse::error(&req.id, &format!("failed to trash agent: {e}"));
        }
        RpcResponse::success(&req.id, json!({"action": "trashed", "agent": lookup_name}))
    } else {
        // Soft kill: set status=blocked + note
        match crate::state::agents::load_agent(repo_id, &lookup_name) {
            Ok(Some(mut agent)) => {
                agent.status = crate::types::AgentStatus::Blocked;
                agent.notes = Some("killed (soft)".to_string());
                agent.updated_at = chrono::Utc::now();
                if let Err(e) = crate::state::agents::save_agent(repo_id, &agent) {
                    return RpcResponse::error(&req.id, &format!("failed to save agent: {e}"));
                }
                RpcResponse::success(&req.id, json!({"action": "blocked", "agent": lookup_name}))
            }
            Ok(None) => RpcResponse::error(&req.id, &format!("agent not found: {lookup_name}")),
            Err(e) => RpcResponse::error(&req.id, &format!("failed to load agent: {e}")),
        }
    }
}

async fn handle_status(req: &RpcRequest, state: &Arc<RwLock<DaemonState>>) -> RpcResponse {
    let project_ref = req
        .params
        .get("project")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let s = state.read().await;

    let entries: Vec<_> = if let Some(ref pref) = project_ref {
        match crate::state::registry::resolve_project(&s.registry, pref) {
            Some(e) => vec![e.clone()],
            None => return RpcResponse::error(&req.id, &format!("project not found: {pref}")),
        }
    } else {
        s.registry.projects.clone()
    };
    drop(s);

    let mut results = Vec::new();
    for entry in &entries {
        let agents = crate::state::agents::load_agent_states(&entry.repo_id).unwrap_or_default();
        let counts = crate::state::agents::count_by_status(&agents);
        results.push(json!({
            "name": entry.name,
            "repo_id": entry.repo_id,
            "path": entry.path,
            "agents": {
                "total": agents.len(),
                "working": counts.working,
                "idle": counts.idle,
                "blocked": counts.blocked,
                "done": counts.done,
            },
        }));
    }

    RpcResponse::success(&req.id, json!({"projects": results}))
}

async fn handle_agent_status(req: &RpcRequest, state: &Arc<RwLock<DaemonState>>) -> RpcResponse {
    let project_ref = match req.params.get("project").and_then(|v| v.as_str()) {
        Some(p) => p.to_string(),
        None => return RpcResponse::error(&req.id, "missing 'project' parameter"),
    };
    let agent_name = match req.params.get("agent").and_then(|v| v.as_str()) {
        Some(a) => a.to_string(),
        None => return RpcResponse::error(&req.id, "missing 'agent' parameter"),
    };

    let s = state.read().await;
    let entry = match crate::state::registry::resolve_project(&s.registry, &project_ref) {
        Some(e) => e.clone(),
        None => return RpcResponse::error(&req.id, &format!("project not found: {project_ref}")),
    };
    drop(s);

    match crate::state::agents::load_agent(&entry.repo_id, &agent_name) {
        Ok(Some(agent)) => RpcResponse::success(&req.id, serde_json::to_value(&agent).unwrap()),
        Ok(None) => RpcResponse::error(&req.id, &format!("agent not found: {agent_name}")),
        Err(e) => RpcResponse::error(&req.id, &format!("failed to load agent: {e}")),
    }
}

async fn handle_alerts(req: &RpcRequest, state: &Arc<RwLock<DaemonState>>) -> RpcResponse {
    let project_ref = req
        .params
        .get("project")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let s = state.read().await;

    let repo_ids: Vec<String> = if let Some(ref pref) = project_ref {
        match crate::state::registry::resolve_project(&s.registry, pref) {
            Some(e) => vec![e.repo_id.clone()],
            None => return RpcResponse::error(&req.id, &format!("project not found: {pref}")),
        }
    } else {
        s.registry
            .projects
            .iter()
            .map(|p| p.repo_id.clone())
            .collect()
    };

    let mut all_alerts = Vec::new();
    for repo_id in &repo_ids {
        if let Some(cached) = s.alert_cache.get(repo_id) {
            all_alerts.extend(cached.alerts.iter().cloned());
        }
    }

    RpcResponse::success(&req.id, json!({"alerts": all_alerts}))
}

fn handle_logs_list(req: &RpcRequest) -> RpcResponse {
    RpcResponse::success(
        &req.id,
        json!({"path": crate::state::daemon_log_path().to_string_lossy()}),
    )
}
