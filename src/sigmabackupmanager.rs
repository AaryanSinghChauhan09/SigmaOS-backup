// SPDX-License-Identifier: GPL-3.0-or-later
// SigmaOS - Backup Manager
// Backup management SigmaOS-native component

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// Backup type
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BackupType {
    /// Full backup.
    Full,
    /// Incremental backup.
    Incremental,
    /// Differential backup.
    Differential,
}

/// Backup status
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BackupStatus {
    /// Backup scheduled but not started.
    Pending,
    /// Backup in progress.
    Running,
    /// Backup finished successfully.
    Completed,
    /// Backup failed.
    Failed,
}

/// Backup entry
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BackupEntry {
    /// Unique backup identifier.
    pub id: String,
    /// Human-readable backup name.
    pub name: String,
    /// Backup strategy.
    pub backup_type: BackupType,
    /// Current status.
    pub status: BackupStatus,
    /// Total size in bytes.
    pub size_bytes: u64,
    /// Creation timestamp (unix seconds).
    pub timestamp: u64,
    /// Data source path.
    pub source_path: String,
    /// Backup destination path.
    pub destination_path: String,
}

/// Backup manager
pub struct SigmaBackupManager {
    backups: Vec<BackupEntry>,
}

impl SigmaBackupManager {
    /// Create an empty backup manager.
    pub fn new() -> Self {
        Self {
            backups: Vec::new(),
        }
    }

    /// Register a new pending backup and return its entry.
    pub fn create_backup(
        &mut self,
        name: String,
        backup_type: BackupType,
        source_path: String,
        destination_path: String,
    ) -> BackupEntry {
        let backup = BackupEntry {
            id: alloc::format!("backup_{}", self.backups.len()),
            name,
            backup_type,
            status: BackupStatus::Pending,
            size_bytes: 0,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            source_path,
            destination_path,
        };
        self.backups.push(backup.clone());
        backup
    }

    /// List all backups.
    pub fn get_backups(&self) -> &[BackupEntry] {
        &self.backups
    }

    /// Replace the registry contents (used when loading a store file).
    pub fn restore(&mut self, backups: Vec<BackupEntry>) {
        self.backups = backups;
    }

    /// Serialize the registry as JSON.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(&self.backups)
    }

    /// Load a registry previously written by [`Self::to_json`].
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        let backups = serde_json::from_str(text)?;
        Ok(Self { backups })
    }

    /// Look up a backup by id.
    pub fn get_backup(&self, id: &str) -> Option<&BackupEntry> {
        self.backups.iter().find(|b| b.id == id)
    }

    /// Look up a backup by id (mutable).
    pub fn get_backup_mut(&mut self, id: &str) -> Option<&mut BackupEntry> {
        self.backups.iter_mut().find(|b| b.id == id)
    }

    /// Mark a backup as running.
    pub fn start_backup(&mut self, id: impl AsRef<str>) -> Result<(), String> {
        let id_str = id.as_ref();
        if let Some(backup) = self.get_backup_mut(id_str) {
            backup.status = BackupStatus::Running;
            Ok(())
        } else {
            Err(format!("Backup {} not found", id_str))
        }
    }

    /// Mark a backup completed with its final size.
    pub fn complete_backup(&mut self, id: impl AsRef<str>, size_bytes: u64) -> Result<(), String> {
        let id_str = id.as_ref();
        if let Some(backup) = self.get_backup_mut(id_str) {
            backup.status = BackupStatus::Completed;
            backup.size_bytes = size_bytes;
            Ok(())
        } else {
            Err(format!("Backup {} not found", id_str))
        }
    }

    /// Mark a backup as failed.
    pub fn fail_backup(&mut self, id: impl AsRef<str>) -> Result<(), String> {
        let id_str = id.as_ref();
        if let Some(backup) = self.get_backup_mut(id_str) {
            backup.status = BackupStatus::Failed;
            Ok(())
        } else {
            Err(format!("Backup {} not found", id_str))
        }
    }

    /// Remove a backup entry.
    pub fn delete_backup(&mut self, id: impl AsRef<str>) -> Result<(), String> {
        let id_str = id.as_ref();
        if let Some(idx) = self.backups.iter().position(|b| b.id == id_str) {
            self.backups.remove(idx);
            Ok(())
        } else {
            Err(format!("Backup {} not found", id_str))
        }
    }

    /// List backups of a given type.
    pub fn get_backups_by_type(&self, backup_type: BackupType) -> Vec<&BackupEntry> {
        self.backups
            .iter()
            .filter(|b| b.backup_type == backup_type)
            .collect()
    }

    /// Sum of recorded backup sizes.
    pub fn get_total_backup_size(&self) -> u64 {
        self.backups.iter().map(|b| b.size_bytes).sum()
    }
}

impl Default for SigmaBackupManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backup_manager_creation() {
        let manager = SigmaBackupManager::new();
        assert_eq!(manager.get_backups().len(), 0);
    }

    #[test]
    fn test_create_backup() {
        let mut manager = SigmaBackupManager::new();
        manager.create_backup(
            "test".to_string(),
            BackupType::Full,
            "/source".to_string(),
            "/dest".to_string(),
        );
        assert_eq!(manager.get_backups().len(), 1);
    }

    #[test]
    fn test_start_backup() {
        let mut manager = SigmaBackupManager::new();
        let backup = manager.create_backup(
            "test".to_string(),
            BackupType::Full,
            "/source".to_string(),
            "/dest".to_string(),
        );
        manager.start_backup(&backup.id).unwrap();
        assert_eq!(manager.get_backups()[0].status, BackupStatus::Running);
    }

    #[test]
    fn test_complete_backup() {
        let mut manager = SigmaBackupManager::new();
        let backup = manager.create_backup(
            "test".to_string(),
            BackupType::Full,
            "/source".to_string(),
            "/dest".to_string(),
        );
        manager.start_backup(&backup.id).unwrap();
        manager.complete_backup(&backup.id, 1000).unwrap();
        assert_eq!(manager.get_backups()[0].status, BackupStatus::Completed);
        assert_eq!(manager.get_backups()[0].size_bytes, 1000);
    }

    #[test]
    fn test_delete_backup() {
        let mut manager = SigmaBackupManager::new();
        let backup = manager.create_backup(
            "test".to_string(),
            BackupType::Full,
            "/source".to_string(),
            "/dest".to_string(),
        );
        manager.delete_backup(&backup.id).unwrap();
        assert_eq!(manager.get_backups().len(), 0);
    }

    #[test]
    fn test_backups_by_type() {
        let mut manager = SigmaBackupManager::new();
        manager.create_backup(
            "full".to_string(),
            BackupType::Full,
            "/source".to_string(),
            "/dest".to_string(),
        );
        manager.create_backup(
            "incremental".to_string(),
            BackupType::Incremental,
            "/source".to_string(),
            "/dest".to_string(),
        );
        assert_eq!(manager.get_backups_by_type(BackupType::Full).len(), 1);
    }

    #[test]
    fn test_total_backup_size() {
        let mut manager = SigmaBackupManager::new();
        let backup1 = manager.create_backup(
            "test1".to_string(),
            BackupType::Full,
            "/source".to_string(),
            "/dest".to_string(),
        );
        let backup2 = manager.create_backup(
            "test2".to_string(),
            BackupType::Full,
            "/source".to_string(),
            "/dest".to_string(),
        );
        manager.complete_backup(&backup1.id, 1000).unwrap();
        manager.complete_backup(&backup2.id, 2000).unwrap();
        assert_eq!(manager.get_total_backup_size(), 3000);
    }
}
