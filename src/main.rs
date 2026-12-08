// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-backup — backup registry + real filesystem snapshots.
//!
//! usage: sigmaos-backup <command>
//!   create <name> <src> <dest-root>   register a pending backup
//!   run <id>                          execute the snapshot now
//!   list                              list backups
//!   show <id>                         backup details
//!   delete <id>                       remove backup + snapshot data
//!
//! Registry store: $SIGMAOS_BACKUP_STORE, else
//! $XDG_DATA_HOME/sigmaos/backups.json, else
//! ~/.local/share/sigmaos/backups.json.

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use backup::archive::snapshot_tree;
use backup::sigmabackupmanager::{BackupType, SigmaBackupManager};

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("sigmaos-backup: {msg}");
    ExitCode::FAILURE
}

fn usage() -> ! {
    eprintln!(
        "usage: sigmaos-backup <command>\n\
         \n\
         commands:\n\
         \x20 create <name> <src> <dest-root>\n\
         \x20 run <id>\n\
         \x20 list\n\
         \x20 show <id>\n\
         \x20 delete <id>"
    );
    std::process::exit(2);
}

fn store_path() -> PathBuf {
    if let Ok(p) = env::var("SIGMAOS_BACKUP_STORE") {
        return PathBuf::from(p);
    }
    if let Ok(xdg) = env::var("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("sigmaos/backups.json");
    }
    if let Ok(home) = env::var("HOME") {
        return PathBuf::from(home).join(".local/share/sigmaos/backups.json");
    }
    PathBuf::from("/tmp/sigmaos-backups.json")
}

fn load() -> Result<SigmaBackupManager, String> {
    let path = store_path();
    match std::fs::read_to_string(&path) {
        Ok(text) => SigmaBackupManager::from_json(&text)
            .map_err(|e| format!("corrupt store {}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(SigmaBackupManager::new()),
        Err(e) => Err(format!("read {}: {e}", path.display())),
    }
}

fn save(m: &SigmaBackupManager) -> Result<(), String> {
    let path = store_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    std::fs::write(&path, m.to_json().map_err(|e| e.to_string())?)
        .map_err(|e| format!("write {}: {e}", path.display()))
}

fn snapshot_root(m: &SigmaBackupManager, id: &str) -> Option<PathBuf> {
    m.get_backup(id)
        .map(|b| PathBuf::from(&b.destination_path).join(&b.id))
}

fn cmd_create(args: &[String]) -> Result<(), String> {
    if args.len() < 3 {
        return Err("create requires <name> <src> <dest-root>".into());
    }
    let mut m = load()?;
    let b = m.create_backup(
        args[0].clone(),
        BackupType::Full,
        args[1].clone(),
        args[2].clone(),
    );
    save(&m)?;
    println!("created {} ({})", b.id, b.name);
    Ok(())
}

fn cmd_run(args: &[String]) -> Result<(), String> {
    let id = args.first().ok_or("run requires <id>")?;
    let mut m = load()?;
    let entry = m
        .get_backup(id)
        .ok_or_else(|| format!("no such backup: {id}"))?
        .clone();
    m.start_backup(id)?;
    save(&m)?;

    let src = PathBuf::from(&entry.source_path);
    let dst = PathBuf::from(&entry.destination_path).join(&entry.id);
    match snapshot_tree(&src, &dst) {
        Ok(bytes) => {
            m.complete_backup(id, bytes)?;
            save(&m)?;
            println!("{} completed: {} bytes -> {}", id, bytes, dst.display());
            Ok(())
        }
        Err(e) => {
            m.fail_backup(id)?;
            save(&m)?;
            Err(format!("backup {id} failed: {e}"))
        }
    }
}

fn cmd_list(m: &SigmaBackupManager) {
    if m.get_backups().is_empty() {
        println!("no backups registered");
        return;
    }
    for b in m.get_backups() {
        println!(
            "{} {:<11} {:<9} {:>12} bytes  {} -> {}",
            b.id,
            format!("{:?}", b.backup_type),
            format!("{:?}", b.status),
            b.size_bytes,
            b.source_path,
            b.destination_path
        );
    }
}

fn cmd_show(args: &[String]) -> Result<(), String> {
    let id = args.first().ok_or("show requires <id>")?;
    let m = load()?;
    let b = m
        .get_backup(id)
        .ok_or_else(|| format!("no such backup: {id}"))?;
    println!("id:          {}", b.id);
    println!("name:        {}", b.name);
    println!("type:        {:?}", b.backup_type);
    println!("status:      {:?}", b.status);
    println!("size:        {} bytes", b.size_bytes);
    println!("timestamp:   {}", b.timestamp);
    println!("source:      {}", b.source_path);
    println!("destination: {}", b.destination_path);
    if let Some(dir) = snapshot_root(&m, id) {
        println!("snapshot:    {}", dir.display());
    }
    Ok(())
}

fn cmd_delete(args: &[String]) -> Result<(), String> {
    let id = args.first().ok_or("delete requires <id>")?;
    let mut m = load()?;
    let dir = snapshot_root(&m, id);
    m.delete_backup(id)?;
    save(&m)?;
    if let Some(d) = dir {
        if d.exists() {
            std::fs::remove_dir_all(&d).map_err(|e| format!("remove {}: {e}", d.display()))?;
        }
    }
    println!("deleted {id}");
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    let result = match args[0].as_str() {
        "create" => cmd_create(&args[1..]),
        "run" => cmd_run(&args[1..]),
        "list" => match load() {
            Ok(m) => {
                cmd_list(&m);
                Ok(())
            }
            Err(e) => Err(e),
        },
        "show" => cmd_show(&args[1..]),
        "delete" => cmd_delete(&args[1..]),
        other => Err(format!("unknown command: {other}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(e),
    }
}
