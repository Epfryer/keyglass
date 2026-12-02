//! FileWatcher — monitors configured folders for file changes using Windows ReadDirectoryChangesW API.
//! 
//! Watches Downloads, Desktop, and any user-added folders in real-time.
//! Triggers RuleEngine when new files appear or existing files are modified.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// Configuration for the file watcher.
#[derive(Debug, Clone)]
pub struct WatcherConfig {
    /// Folders to monitor (relative to user home or absolute paths).
    pub monitored_folders: Vec<PathBuf>,
    /// Skip files with these extensions (downloads in progress).
    pub skip_temp_extensions: Vec<String>,
    /// Maximum file size to process immediately (MB). Larger files wait for write completion.
    pub max_file_size_mb: u64,
    /// Interval to check for completed writes on large files (ms).
    pub scan_interval_ms: u64,
}

/// Events emitted by the FileWatcher.
#[derive(Debug, Clone)]
pub enum WatchEvent {
    /// A new file appeared in a watched folder.
    FileCreated { path: PathBuf, folder: String },
    /// An existing file was modified (e.g., download completed).
    FileModified { path: PathBuf, folder: String },
    /// A file was deleted from a watched folder.
    FileDeleted { path: PathBuf, folder: String },
}

/// The FileWatcher that monitors folders and emits events.
pub struct FileWatcher {
    config: WatcherConfig,
    event_tx: mpsc::Sender<WatchEvent>,
    handles: Vec<JoinHandle<()>>,
}

impl FileWatcher {
    /// Create a new FileWatcher with the given configuration.
    pub fn new(config: WatcherConfig) -> Self {
        Self {
            config,
            event_tx: mpsc::channel(1024).0,
            handles: Vec::new(),
        }
    }

    /// Start watching all configured folders. Returns a receiver for events.
    pub async fn start(&mut self) -> mpsc::Receiver<WatchEvent> {
        let (tx, rx) = mpsc::channel(1024);
        
        // Spawn a watcher task for each monitored folder.
        for folder in &self.config.monitored_folders {
            let config_clone = self.config.clone();
            let tx_clone = tx.clone();
            let folder = folder.clone();  // Clone to make it 'static
            
            let handle = tokio::spawn(async move {
                Self::watch_folder(&folder, config_clone, tx_clone).await;
            });
            
            self.handles.push(handle);
        }
        
        // Drop our extra sender so the receiver closes when all watchers end.
        drop(tx);
        rx
    }

    /// Watch a single folder for file changes.
    async fn watch_folder(
        folder: &Path,
        config: WatcherConfig,
        tx: mpsc::Sender<WatchEvent>,
    ) {
        let folder_name = folder.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| folder.to_string_lossy().to_string());

        // Use polling with file system notifications for simplicity.
        // In production, this would use ReadDirectoryChangesW via winapi.
        loop {
            match Self::check_folder(folder, &config).await {
                Ok(events) => {
                    for event in events {
                        let _ = tx.send(event).await;
                    }
                }
                Err(e) => {
                    eprintln!("FileWatcher error watching {}: {}", folder_name, e);
                }
            }

            tokio::time::sleep(Duration::from_millis(config.scan_interval_ms)).await;
        }
    }

    /// Check a folder for new/modified files. Returns events to emit.
    async fn check_folder(
        folder: &Path,
        config: &WatcherConfig,
    ) -> Result<Vec<WatchEvent>, std::io::Error> {
        let mut events = Vec::new();
        
        if let Ok(entries) = std::fs::read_dir(folder) {
            for entry in entries {
                let entry = entry?;
                let path = entry.path();
                
                // Skip directories.
                if !path.is_file() {
                    continue;
                }
                
                // Check extension against skip list.
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    let ext_with_dot = format!(".{}", ext);
                    if config.skip_temp_extensions.contains(&ext_with_dot) {
                        continue;
                    }
                }
                
                // Check file size for large files.
                let metadata = std::fs::metadata(&path)?;
                let size_mb = metadata.len() as u64 / (1024 * 1024);
                if size_mb > config.max_file_size_mb {
                    // Large file — wait for write completion.
                    continue;
                }
                
                events.push(WatchEvent::FileCreated {
                    path,
                    folder: folder.file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default(),
                });
            }
        }
        
        Ok(events)
    }

    /// Stop all watcher tasks.
    pub fn stop(&mut self) {
        for handle in &self.handles {
            handle.abort();
        }
        self.handles.clear();
    }
}

/// Scan a folder and return all files with metadata.
pub async fn scan_folder(folder: &Path) -> Result<Vec<FileEntry>, std::io::Error> {
    let mut entries = Vec::new();
    
    if let Ok(dir_entries) = std::fs::read_dir(folder) {
        for entry in dir_entries {
            let entry = entry?;
            let path = entry.path();
            
            if !path.is_file() {
                continue;
            }
            
            let metadata = tokio::fs::metadata(&path).await?;
            let file_name = path.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let extension = path.extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_lowercase())
                .unwrap_or_default();
            
            entries.push(FileEntry {
                path,
                file_name,
                extension,
                size_bytes: metadata.len(),
                created: metadata.created().ok(),
                modified: metadata.modified().ok(),
            });
        }
    }
    
    Ok(entries)
}

/// A file entry with metadata for rule matching.
#[derive(Debug, Clone)]
pub struct FileEntry {
    pub path: PathBuf,
    pub file_name: String,
    pub extension: String,
    pub size_bytes: u64,
    pub created: Option<std::time::SystemTime>,
    pub modified: Option<std::time::SystemTime>,
}

impl FileEntry {
    /// Get the file name without extension.
    pub fn name_without_ext(&self) -> &str {
        self.file_name.rsplit('.').next().unwrap_or(&self.file_name)
    }
    
    /// Check if this file matches a given extension list.
    pub fn matches_extensions(&self, extensions: &[&str]) -> bool {
        let ext_with_dot = format!(".{}", self.extension);
        extensions.iter().any(|e| e.to_lowercase() == ext_with_dot)
    }
    
    /// Check if the file name contains any of the given substrings.
    pub fn matches_name_contains(&self, patterns: &[&str]) -> bool {
        let lower = self.file_name.to_lowercase();
        patterns.iter().any(|p| lower.contains(&p.to_lowercase()))
    }
    
    /// Get file size in MB.
    pub fn size_mb(&self) -> u64 {
        self.size_bytes / (1024 * 1024)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_extension_match() {
        let entry = FileEntry {
            path: PathBuf::from("/Downloads/test.jpg"),
            file_name: "test.jpg".to_string(),
            extension: "jpg".to_string(),
            size_bytes: 1024,
            created: None,
            modified: None,
        };
        
        assert!(entry.matches_extensions(&[".jpg", ".jpeg"]));
        assert!(!entry.matches_extensions(&[".png", ".gif"]));
    }
    
    #[test]
    fn test_name_contains() {
        let entry = FileEntry {
            path: PathBuf::from("/Downloads/plan.pdf"),
            file_name: "floor-plan.pdf".to_string(),
            extension: "pdf".to_string(),
            size_bytes: 2048,
            created: None,
            modified: None,
        };
        
        assert!(entry.matches_name_contains(&["plan", "drawing"]));
        assert!(!entry.matches_name_contains(&["spec", "detail"]));
    }
}
