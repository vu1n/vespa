use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentStatus {
    Idle,
    Working,
    Blocked,
    Done,
}

impl std::fmt::Display for AgentStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Idle => write!(f, "idle"),
            Self::Working => write!(f, "working"),
            Self::Blocked => write!(f, "blocked"),
            Self::Done => write!(f, "done"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VerifyResult {
    Pass,
    Fail,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyInfo {
    pub result: VerifyResult,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanInfo {
    pub summary: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Agent {
    pub name: String,
    pub path: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub goal: String,
    pub base_rev: String,
    pub last_head: Option<String>,
    pub status: AgentStatus,
    pub last_plan: Option<PlanInfo>,
    pub last_verify: Option<VerifyInfo>,
    pub notes: Option<String>,
}

impl Agent {
    pub fn new(name: String, path: String, goal: String, base_rev: String) -> Self {
        let now = Utc::now();
        Self {
            name,
            path,
            created_at: now,
            updated_at: now,
            goal,
            base_rev,
            last_head: None,
            status: AgentStatus::Idle,
            last_plan: None,
            last_verify: None,
            notes: None,
        }
    }
}
