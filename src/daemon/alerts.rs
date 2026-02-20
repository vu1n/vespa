use std::sync::Arc;

use chrono::Utc;
use tokio::sync::RwLock;
use tracing::{debug, warn};

use crate::state;
use crate::types::{AgentStatus, Alert, AlertType, Severity, VerifyResult};

use super::{CachedAlerts, CachedChangedFiles, DaemonState};

const CHANGED_FILES_TTL_SECS: i64 = 20;

/// Compute alerts for all projects and update the cache.
pub async fn refresh_alerts(state: &Arc<RwLock<DaemonState>>) {
    let (repo_ids, config) = {
        let s = state.read().await;
        let ids: Vec<String> = s
            .registry
            .projects
            .iter()
            .map(|p| p.repo_id.clone())
            .collect();
        (ids, s.config.clone())
    };

    for repo_id in &repo_ids {
        let alerts = compute_alerts_for_project(repo_id, &config, state).await;
        let mut s = state.write().await;
        s.alert_cache.insert(
            repo_id.clone(),
            CachedAlerts {
                alerts,
                computed_at: Utc::now(),
            },
        );
    }
}

async fn compute_alerts_for_project(
    repo_id: &str,
    config: &crate::types::VespaConfig,
    state: &Arc<RwLock<DaemonState>>,
) -> Vec<Alert> {
    let mut alerts = Vec::new();

    let agents = match state::agents::load_agent_states(repo_id) {
        Ok(a) => a,
        Err(e) => {
            warn!("failed to load agents for {repo_id}: {e}");
            return alerts;
        }
    };

    let meta = state::json::read_json::<crate::types::project::ProjectMeta>(
        &state::meta_json_path(repo_id),
    )
    .ok()
    .flatten();

    let now = Utc::now();
    let stale_threshold = chrono::Duration::minutes(config.stale_minutes as i64);

    for agent in &agents {
        // verify_failed: agent.last_verify is Some AND result == "fail"
        if let Some(ref verify) = agent.last_verify
            && verify.result == VerifyResult::Fail
        {
            alerts.push(Alert {
                alert_type: AlertType::VerifyFailed,
                severity: Severity::High,
                agent: Some(agent.name.clone()),
                agents: None,
                files: None,
                message: format!("Agent {} has a failing verification", agent.name),
                repo_id: repo_id.to_string(),
                timestamp: now,
            });
        }

        // stale_agent: status==working AND updated_at < (now - stale_minutes)
        if agent.status == AgentStatus::Working
            && now.signed_duration_since(agent.updated_at) > stale_threshold
        {
            alerts.push(Alert {
                alert_type: AlertType::StaleAgent,
                severity: Severity::Medium,
                agent: Some(agent.name.clone()),
                agents: None,
                files: None,
                message: format!(
                    "Agent {} has been working for over {} minutes without update",
                    agent.name, config.stale_minutes
                ),
                repo_id: repo_id.to_string(),
                timestamp: now,
            });
        }

        // divergence: agent.base_rev != project.base_rev
        if let Some(ref m) = meta
            && agent.base_rev != m.project.base_rev
        {
            alerts.push(Alert {
                alert_type: AlertType::Divergence,
                severity: Severity::Low,
                agent: Some(agent.name.clone()),
                agents: None,
                files: None,
                message: format!(
                    "Agent {} base ({}) differs from project base ({})",
                    agent.name, agent.base_rev, m.project.base_rev
                ),
                repo_id: repo_id.to_string(),
                timestamp: now,
            });
        }
    }

    // overlap: two agents edited same files
    let mut agent_files: Vec<(String, Vec<String>)> = Vec::new();
    for agent in &agents {
        if agent.status == AgentStatus::Done {
            continue;
        }
        let files = get_changed_files(repo_id, &agent.name, &agent.base_rev, state).await;
        if !files.is_empty() {
            agent_files.push((agent.name.clone(), files));
        }
    }

    for i in 0..agent_files.len() {
        for j in (i + 1)..agent_files.len() {
            let overlap: Vec<String> = agent_files[i]
                .1
                .iter()
                .filter(|f| agent_files[j].1.contains(f))
                .cloned()
                .collect();
            if !overlap.is_empty() {
                alerts.push(Alert {
                    alert_type: AlertType::Overlap,
                    severity: Severity::Medium,
                    agent: None,
                    agents: Some(vec![agent_files[i].0.clone(), agent_files[j].0.clone()]),
                    files: Some(overlap.clone()),
                    message: format!(
                        "Agents {} and {} both modified: {}",
                        agent_files[i].0,
                        agent_files[j].0,
                        overlap.join(", ")
                    ),
                    repo_id: repo_id.to_string(),
                    timestamp: now,
                });
            }
        }
    }

    debug!("computed {} alerts for project {}", alerts.len(), repo_id);
    alerts
}

async fn get_changed_files(
    repo_id: &str,
    agent_name: &str,
    base_rev: &str,
    state: &Arc<RwLock<DaemonState>>,
) -> Vec<String> {
    let cache_key = (repo_id.to_string(), agent_name.to_string());
    let now = Utc::now();

    // Check cache
    {
        let s = state.read().await;
        if let Some(cached) = s.changed_files_cache.get(&cache_key)
            && now.signed_duration_since(cached.computed_at)
                < chrono::Duration::seconds(CHANGED_FILES_TTL_SECS)
        {
            return cached.files.clone();
        }
    }

    // Compute
    let ws_path = state::workspaces_dir(repo_id).join(agent_name);
    let files = crate::jj::diff_name_only(&ws_path, base_rev, "@").unwrap_or_default();

    // Cache result
    {
        let mut s = state.write().await;
        s.changed_files_cache.insert(
            cache_key,
            CachedChangedFiles {
                files: files.clone(),
                computed_at: now,
            },
        );
    }

    files
}
