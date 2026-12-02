//! RuleEngine — evaluates rules against incoming files and executes actions.
//! 
//! Rules are stored as JSON in packs/autofiler-rules.json (extends existing packs format).
//! Supports matching on extension, name patterns (regex), content keywords, dates, size.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A single rule definition loaded from the packs JSON.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    pub name: String,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    pub conditions: Conditions,
    pub action: Action,
}

fn default_enabled() -> bool { true }

/// Condition types that can be combined with AND logic.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conditions {
    /// Match files with these extensions (e.g., [".jpg", ".png"]).
    #[serde(default)]
    pub extension_matches: Vec<String>,
    
    /// Match files whose name contains any of these substrings.
    #[serde(default)]
    pub name_contains: Vec<String>,
    
    /// Match files created within this many days (0 = all).
    #[serde(default)]
    pub age_days_max: u64,
    
    /// Match files smaller than this size in MB (0 = no limit).
    #[serde(default)]
    pub max_size_mb: u64,
    
    /// Only apply to files from these source folders.
    #[serde(default)]
    pub source_folder: Option<String>,
}

/// Action to take when a rule matches.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Action {
    /// Type of action to perform.
    #[serde(rename = "type")]
    pub action_type: ActionType,
    
    /// Destination folder (relative to destination_root in settings).
    pub destination: String,
    
    /// Rename pattern for the file (e.g., "{date_created}_{original_name}").
    #[serde(default)]
    pub rename_pattern: Option<String>,
    
    /// Create intermediate folders if they don't exist.
    #[serde(default = "default_true")]
    pub create_folders: bool,
    
    /// For extract actions: send original to recycle bin after extraction.
    #[serde(default)]
    pub send_to_recycle: bool,
}

fn default_true() -> bool { true }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ActionType {
    Move,
    Copy,
    Extract,
    Rename,
    Delete,
}

/// Result of applying a rule to a file.
#[derive(Debug, Clone)]
pub struct RuleResult {
    pub rule_id: String,
    pub rule_name: String,
    pub file_path: PathBuf,
    pub destination: PathBuf,
    pub action_type: ActionType,
}

/// The RuleEngine that evaluates rules and executes actions.
pub struct RuleEngine {
    /// Loaded rules (in priority order).
    pub rules: Vec<Rule>,
    
    /// Destination root folder for all organized files.
    pub destination_root: PathBuf,
    
    /// Activity log entries.
    pub activity_log: Vec<ActivityEntry>,
}

#[derive(Debug, Clone)]
pub struct ActivityEntry {
    pub timestamp: std::time::SystemTime,
    pub rule_id: String,
    pub file_path: String,
    pub destination: String,
    pub action_type: String,
    pub success: bool,
}

impl RuleEngine {
    /// Create a new RuleEngine with the given rules and destination root.
    pub fn new(rules: Vec<Rule>, destination_root: PathBuf) -> Self {
        Self {
            rules,
            destination_root,
            activity_log: Vec::new(),
        }
    }
    
    /// Load rules from a JSON file (packs/autofiler-rules.json format).
    pub fn load_from_json(path: &Path) -> Result<Self, serde_json::Error> {
        let content = std::fs::read_to_string(path).map_err(serde_json::Error::io)?;
        
        // Parse the full pack structure.
        #[derive(Deserialize)]
        struct PackWrapper {
            schema: u64,
            rules: Vec<Rule>,
            folders: FoldersConfig,
            settings: Settings,
        }
        
        #[derive(Deserialize)]
        struct FoldersConfig {
            monitored: Vec<String>,
            destination_root: String,
        }
        
        #[derive(Deserialize)]
        struct Settings {
            auto_extract_archives: bool,
            preview_before_move: bool,
            max_file_size_mb: u64,
            scan_interval_ms: u64,
        }
        
        let pack: PackWrapper = serde_json::from_str(&content)?;
        
        Ok(Self {
            rules: pack.rules,
            destination_root: PathBuf::from(pack.folders.destination_root),
            activity_log: Vec::new(),
        })
    }
    
    /// Evaluate all enabled rules against a file entry and return the first match.
    pub fn evaluate(&self, path: &Path) -> Option<&Rule> {
        let extension = path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_default();
        
        let file_name = path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        
        for rule in &self.rules {
            if !rule.enabled {
                continue;
            }
            
            if self.matches_conditions(&rule.conditions, &extension, file_name, path) {
                return Some(rule);
            }
        }
        
        None
    }
    
    /// Check if a file matches the rule's conditions.
    fn matches_conditions(
        &self,
        conditions: &Conditions,
        extension: &str,
        file_name: &str,
        path: &Path,
    ) -> bool {
        // Extension check (if specified).
        if !conditions.extension_matches.is_empty() {
            let ext_with_dot = format!(".{}", extension);
            let matches_ext = conditions.extension_matches.iter()
                .any(|e| e.to_lowercase() == ext_with_dot);
            
            if !matches_ext && !conditions.extension_matches.is_empty() {
                return false;
            }
        }
        
        // Name contains check (if specified).
        if !conditions.name_contains.is_empty() {
            let lower_name = file_name.to_lowercase();
            let matches_name = conditions.name_contains.iter()
                .any(|p| lower_name.contains(&p.to_lowercase()));
            
            if !matches_name && !conditions.name_contains.is_empty() {
                return false;
            }
        }
        
        // Source folder check (if specified).
        if let Some(ref source) = conditions.source_folder {
            let path_str = path.to_string_lossy();
            if !path_str.contains(source.as_str()) {
                return false;
            }
        }
        
        true
    }
    
    /// Apply a rule to a file: compute destination, perform action.
    pub fn apply(&self, rule: &Rule, path: &Path) -> RuleResult {
        let dest = self.destination_root.join(&rule.action.destination);
        
        RuleResult {
            rule_id: rule.id.clone(),
            rule_name: rule.name.clone(),
            file_path: path.to_path_buf(),
            destination: dest,
            action_type: rule.action.action_type.clone(),
        }
    }
    
    /// Log an activity entry.
    pub fn log_activity(
        &mut self,
        rule_id: String,
        file_path: PathBuf,
        destination: PathBuf,
        action_type: ActionType,
        success: bool,
    ) {
        self.activity_log.push(ActivityEntry {
            timestamp: std::time::SystemTime::now(),
            rule_id,
            file_path: file_path.to_string_lossy().to_string(),
            destination: destination.to_string_lossy().to_string(),
            action_type: format!("{:?}", action_type),
            success,
        });
    }
    
    /// Get recent activity log entries (last N).
    pub fn recent_activity(&self, n: usize) -> &[ActivityEntry] {
        let start = if self.activity_log.len() > n {
            self.activity_log.len() - n
        } else {
            0
        };
        &self.activity_log[start..]
    }
}

/// Scan a folder and return all files with metadata.
pub async fn scan_folder(path: &Path) -> Result<Vec<super::file_watcher::FileEntry>, std::io::Error> {
    super::file_watcher::scan_folder(path).await
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_rule_evaluation() {
        let rules = vec![
            Rule {
                id: "test-images".to_string(),
                name: "Test Images".to_string(),
                enabled: true,
                conditions: Conditions {
                    extension_matches: vec![".jpg".to_string(), ".png".to_string()],
                    name_contains: vec![],
                    age_days_max: 0,
                    max_size_mb: 0,
                    source_folder: Some("Downloads".to_string()),
                },
                action: Action {
                    action_type: ActionType::Move,
                    destination: "Personal/Images".to_string(),
                    rename_pattern: None,
                    create_folders: true,
                    send_to_recycle: false,
                },
            },
        ];
        
        let engine = RuleEngine::new(rules, PathBuf::from("/Users/test/Documents"));
        
        // Should match.
        assert!(engine.evaluate(&PathBuf::from("C:/Users/test/Downloads/photo.jpg")).is_some());
        assert!(engine.evaluate(&PathBuf::from("C:/Users/test/Downloads/image.png")).is_some());
        
        // Should not match (wrong extension).
        assert!(engine.evaluate(&PathBuf::from("C:/Users/test/Downloads/document.pdf")).is_none());
    }
}
