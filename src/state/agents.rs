use anyhow::{Context, Result};

use crate::state::agents_dir;
use crate::types::Agent;

use super::json::{read_json, write_json};

/// Load all agent states for a project (glob agents/*.json).
pub fn load_agent_states(repo_id: &str) -> Result<Vec<Agent>> {
    let dir = agents_dir(repo_id);
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let mut agents = Vec::new();
    for entry in std::fs::read_dir(&dir)
        .with_context(|| format!("failed to read agents dir {}", dir.display()))?
    {
        let entry = entry?;
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "json")
            && let Some(agent) = read_json::<Agent>(&path)?
        {
            agents.push(agent);
        }
    }

    agents.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(agents)
}

/// Load a single agent by name.
pub fn load_agent(repo_id: &str, agent_name: &str) -> Result<Option<Agent>> {
    let path = crate::state::agent_json_path(repo_id, agent_name);
    read_json(&path)
}

/// Save an agent state.
pub fn save_agent(repo_id: &str, agent: &Agent) -> Result<()> {
    let path = crate::state::agent_json_path(repo_id, &agent.name);
    write_json(&path, agent)
}

/// Normalize agent name: ensure "agent-" prefix, only alphanum + ._-
pub fn normalize_agent_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '.' || c == '_' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();

    if clean.starts_with("agent-") {
        clean
    } else {
        format!("agent-{clean}")
    }
}

/// Move agent workspace + JSON to trash (recoverable).
pub fn trash_agent(repo_id: &str, agent_name: &str) -> Result<()> {
    let timestamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let trash = crate::state::trash_dir(repo_id).join(format!("{timestamp}-{agent_name}"));
    std::fs::create_dir_all(&trash)?;

    // Move agent JSON
    let json_path = crate::state::agent_json_path(repo_id, agent_name);
    if json_path.exists() {
        let dest = trash.join(format!("{agent_name}.json"));
        std::fs::rename(&json_path, &dest)?;
    }

    // Move workspace directory
    let ws_path = crate::state::workspaces_dir(repo_id).join(agent_name);
    if ws_path.exists() {
        let dest = trash.join(agent_name);
        std::fs::rename(&ws_path, &dest)?;
    }

    Ok(())
}

/// Count agents by status.
pub fn count_by_status(agents: &[Agent]) -> AgentCounts {
    let mut counts = AgentCounts::default();
    for agent in agents {
        match agent.status {
            crate::types::AgentStatus::Working => counts.working += 1,
            crate::types::AgentStatus::Idle => counts.idle += 1,
            crate::types::AgentStatus::Blocked => counts.blocked += 1,
            crate::types::AgentStatus::Done => counts.done += 1,
        }
    }
    counts
}

#[derive(Debug, Default, Clone)]
pub struct AgentCounts {
    pub working: usize,
    pub idle: usize,
    pub blocked: usize,
    pub done: usize,
}

impl std::fmt::Display for AgentCounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "W:{} I:{} B:{} D:{}",
            self.working, self.idle, self.blocked, self.done
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_agent_name() {
        assert_eq!(normalize_agent_name("api"), "agent-api");
        assert_eq!(normalize_agent_name("agent-api"), "agent-api");
        assert_eq!(normalize_agent_name("my agent"), "agent-my-agent");
        assert_eq!(normalize_agent_name("test.worker_1"), "agent-test.worker_1");
    }

    #[test]
    fn test_count_by_status() {
        use crate::types::AgentStatus;
        let agents = vec![
            Agent::new("a".into(), "/tmp/a".into(), "goal".into(), "base".into()),
            {
                let mut a = Agent::new("b".into(), "/tmp/b".into(), "goal".into(), "base".into());
                a.status = AgentStatus::Working;
                a
            },
            {
                let mut a = Agent::new("c".into(), "/tmp/c".into(), "goal".into(), "base".into());
                a.status = AgentStatus::Working;
                a
            },
        ];
        let counts = count_by_status(&agents);
        assert_eq!(counts.working, 2);
        assert_eq!(counts.idle, 1);
        assert_eq!(counts.blocked, 0);
        assert_eq!(counts.done, 0);
    }
}
