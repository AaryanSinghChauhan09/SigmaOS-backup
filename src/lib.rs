//! SigmaOS backup component
#![forbid(unsafe_code)]
#![warn(missing_docs)]

/// Filesystem snapshot archiving (recursive copy, size accounting).
pub mod archive;
/// Backup registry: entries, lifecycle states, queries.
pub mod sigmabackupmanager;
