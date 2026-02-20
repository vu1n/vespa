use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub repo_id: String,
    pub name: String,
    pub path: String,
    pub base_rev: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Project {
    pub fn new(repo_id: String, name: String, path: String, base_rev: String) -> Self {
        let now = Utc::now();
        Self {
            repo_id,
            name,
            path,
            base_rev,
            created_at: now,
            updated_at: now,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectMeta {
    pub project: Project,
}
