use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VespaConfig {
    pub default_base_rev: String,
    pub stale_minutes: u64,
}

impl Default for VespaConfig {
    fn default() -> Self {
        Self {
            default_base_rev: "trunk()".to_string(),
            stale_minutes: 60,
        }
    }
}
