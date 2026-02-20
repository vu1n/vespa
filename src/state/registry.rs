use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::state::{registry_path, repo_id_for_path};
use crate::types::Project;

use super::json::{read_json, write_json};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Registry {
    pub projects: Vec<RegistryEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryEntry {
    pub repo_id: String,
    pub name: String,
    pub path: String,
}

pub fn load_registry() -> Result<Registry> {
    let path = registry_path();
    Ok(read_json(&path)?.unwrap_or_default())
}

pub fn save_registry(registry: &Registry) -> Result<()> {
    let path = registry_path();
    write_json(&path, registry)
}

/// Find a unique name for a project, appending -2, -3, etc. if needed.
pub fn unique_name(registry: &Registry, base_name: &str) -> String {
    let existing: std::collections::HashSet<&str> =
        registry.projects.iter().map(|p| p.name.as_str()).collect();

    if !existing.contains(base_name) {
        return base_name.to_string();
    }

    let mut i = 2;
    loop {
        let candidate = format!("{base_name}-{i}");
        if !existing.contains(candidate.as_str()) {
            return candidate;
        }
        i += 1;
    }
}

/// Resolve a project reference: by name, repo_id prefix, path, or cwd inference.
pub fn resolve_project<'a>(registry: &'a Registry, reference: &str) -> Option<&'a RegistryEntry> {
    // Exact name match
    if let Some(entry) = registry.projects.iter().find(|p| p.name == reference) {
        return Some(entry);
    }

    // repo_id prefix match
    if let Some(entry) = registry
        .projects
        .iter()
        .find(|p| p.repo_id.starts_with(reference))
    {
        return Some(entry);
    }

    // Path match (try to resolve "." to cwd)
    let path = if reference == "." {
        std::env::current_dir()
            .ok()
            .and_then(|p| p.canonicalize().ok())
            .map(|p| p.to_string_lossy().to_string())
    } else {
        std::path::Path::new(reference)
            .canonicalize()
            .ok()
            .map(|p| p.to_string_lossy().to_string())
    };

    if let Some(ref path_str) = path {
        // Direct path match
        if let Some(entry) = registry.projects.iter().find(|p| p.path == *path_str) {
            return Some(entry);
        }

        // repo_id match from path
        if let Ok(repo_id) = repo_id_for_path(std::path::Path::new(path_str))
            && let Some(entry) = registry.projects.iter().find(|p| p.repo_id == repo_id)
        {
            return Some(entry);
        }
    }

    None
}

impl From<&Project> for RegistryEntry {
    fn from(p: &Project) -> Self {
        Self {
            repo_id: p.repo_id.clone(),
            name: p.name.clone(),
            path: p.path.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unique_name() {
        let registry = Registry {
            projects: vec![RegistryEntry {
                repo_id: "abc".to_string(),
                name: "myproject".to_string(),
                path: "/tmp/myproject".to_string(),
            }],
        };
        assert_eq!(unique_name(&registry, "other"), "other");
        assert_eq!(unique_name(&registry, "myproject"), "myproject-2");
    }

    #[test]
    fn test_resolve_by_name() {
        let registry = Registry {
            projects: vec![RegistryEntry {
                repo_id: "abc123def456".to_string(),
                name: "myproject".to_string(),
                path: "/tmp/myproject".to_string(),
            }],
        };
        let found = resolve_project(&registry, "myproject");
        assert!(found.is_some());
        assert_eq!(found.unwrap().name, "myproject");
    }

    #[test]
    fn test_resolve_by_repo_id_prefix() {
        let registry = Registry {
            projects: vec![RegistryEntry {
                repo_id: "abc123def456".to_string(),
                name: "myproject".to_string(),
                path: "/tmp/myproject".to_string(),
            }],
        };
        let found = resolve_project(&registry, "abc123");
        assert!(found.is_some());
    }
}
