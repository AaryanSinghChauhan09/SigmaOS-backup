// SPDX-License-Identifier: GPL-3.0-or-later
//! Real filesystem archiving for SigmaOS-backup.
//!
//! [`snapshot_tree`] recursively copies a source tree into a snapshot
//! directory, preserving relative paths, file permissions, and
//! symlinks, and returns the total bytes copied. Copying is done
//! file-by-file with `fs::copy` so partial failures surface as `io`
//! errors rather than silent corruption.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Recursively copy `source` into `dest` (which is created if needed).
///
/// `dest` receives the *contents* of `source` when `source` is a
/// directory — i.e. `snapshot_tree(src, dst)` makes `dst` a mirror of
/// `src`. Returns total regular-file bytes copied.
pub fn snapshot_tree(source: &Path, dest: &Path) -> io::Result<u64> {
    fs::create_dir_all(dest)?;
    let mut total = 0u64;
    copy_into(source, dest, &mut total)?;
    Ok(total)
}

fn copy_into(src: &Path, dst: &Path, total: &mut u64) -> io::Result<()> {
    let meta = fs::symlink_metadata(src)?;
    let ftype = meta.file_type();

    if ftype.is_symlink() {
        let target = fs::read_link(src)?;
        // Remove a stale entry before re-creating the link.
        if fs::symlink_metadata(dst).is_ok() {
            fs::remove_file(dst)?;
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target, dst)?;
        #[cfg(not(unix))]
        {
            // Non-Unix fallback: materialize the link target's contents.
            let resolved = src.canonicalize()?;
            if resolved.is_dir() {
                fs::create_dir_all(dst)?;
                copy_into(&resolved, dst, total)?;
            } else {
                *total += fs::copy(&resolved, dst)?;
            }
        }
        return Ok(());
    }

    if ftype.is_dir() {
        fs::create_dir_all(dst)?;
        // Best-effort permission carry-over; ignore failures on exotic fs.
        let _ = fs::set_permissions(dst, meta.permissions());
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            copy_into(&entry.path(), &dst.join(entry.file_name()), total)?;
        }
        return Ok(());
    }

    if ftype.is_file() {
        *total += fs::copy(src, dst)?;
        let _ = fs::set_permissions(dst, meta.permissions());
        return Ok(());
    }

    // Sockets, fifos, devices: skip — not meaningful in a file backup.
    Ok(())
}

/// Path of the snapshot directory for a backup id under `root`.
pub fn snapshot_dir(root: &Path, backup_id: &str) -> PathBuf {
    root.join(backup_id)
}
