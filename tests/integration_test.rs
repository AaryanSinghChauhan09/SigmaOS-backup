// SPDX-License-Identifier: GPL-3.0-or-later
use backup::archive::snapshot_tree;
use backup::sigmabackupmanager::{BackupStatus, BackupType, SigmaBackupManager};
use std::fs;
use std::path::PathBuf;

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "sigmaos-backup-test-{}-{}",
        tag,
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn test_manager_lifecycle_aaa() {
    let mut m = SigmaBackupManager::new();
    assert_eq!(m.get_backups().len(), 0);
    let b = m.create_backup(
        "test".to_string(),
        BackupType::Full,
        "/src".to_string(),
        "/dst".to_string(),
    );
    assert_eq!(b.status, BackupStatus::Pending);
    assert!(b.timestamp > 0);
    m.start_backup(&b.id).unwrap();
    assert_eq!(m.get_backups()[0].status, BackupStatus::Running);
    m.complete_backup(&b.id, 42).unwrap();
    assert_eq!(m.get_backups()[0].status, BackupStatus::Completed);
    assert_eq!(m.get_backups()[0].size_bytes, 42);
}

#[test]
fn test_registry_json_roundtrip() {
    let mut m = SigmaBackupManager::new();
    m.create_backup(
        "a".to_string(),
        BackupType::Incremental,
        "/s".to_string(),
        "/d".to_string(),
    );
    let json = m.to_json().unwrap();
    let loaded = SigmaBackupManager::from_json(&json).unwrap();
    assert_eq!(loaded.get_backups().len(), 1);
    assert_eq!(loaded.get_backups()[0].name, "a");
}

#[test]
fn test_snapshot_tree_copies_contents() {
    let root = tmpdir("snap");
    let src = root.join("src");
    let dst = root.join("dst");
    fs::create_dir_all(src.join("sub")).unwrap();
    fs::write(src.join("a.txt"), b"hello").unwrap();
    fs::write(src.join("sub/b.txt"), b"world!").unwrap();

    let bytes = snapshot_tree(&src, &dst).unwrap();
    assert_eq!(bytes, 11);
    assert_eq!(fs::read(dst.join("a.txt")).unwrap(), b"hello");
    assert_eq!(fs::read(dst.join("sub/b.txt")).unwrap(), b"world!");

    let _ = fs::remove_dir_all(&root);
}
