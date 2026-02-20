pub mod alerts;
pub mod handlers;
pub mod lifecycle;

use std::collections::HashMap;

use crate::state::registry::Registry;
use crate::types::{Alert, VespaConfig};

/// Core daemon state, shared across all connections via Arc<RwLock<>>.
pub struct DaemonState {
    pub config: VespaConfig,
    pub registry: Registry,
    pub running: bool,
    pub alert_cache: HashMap<String, CachedAlerts>,
    pub changed_files_cache: HashMap<(String, String), CachedChangedFiles>,
}

pub struct CachedAlerts {
    pub alerts: Vec<Alert>,
    pub computed_at: chrono::DateTime<chrono::Utc>,
}

pub struct CachedChangedFiles {
    pub files: Vec<String>,
    pub computed_at: chrono::DateTime<chrono::Utc>,
}

impl DaemonState {
    pub fn new(config: VespaConfig, registry: Registry) -> Self {
        Self {
            config,
            registry,
            running: true,
            alert_cache: HashMap::new(),
            changed_files_cache: HashMap::new(),
        }
    }
}
