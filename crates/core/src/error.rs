//! Typed errors surfaced to the UI as readable messages.

use std::path::PathBuf;

/// Error type shared by every core operation. Messages are user-facing.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("file not found: {0}")]
    NotFound(String),
    #[error("unsupported file type: {0}")]
    UnsupportedFormat(String),
    #[error("invalid library: {0}")]
    InvalidLibrary(String),
    #[error("could not read metadata: {0}")]
    Metadata(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("invalid Kindle settings: {0}")]
    InvalidSettings(String),
    #[error("file is {size} bytes, over the {limit} byte limit")]
    TooLarge { size: u64, limit: u64 },
    #[error("SMTP failure: {0}")]
    Smtp(String),
}

impl CoreError {
    /// Build the standard missing-file error for a path, keeping the path visible.
    pub fn not_found(path: &std::path::Path) -> Self {
        CoreError::NotFound(path.display().to_string())
    }

    /// Build a metadata error for a path with a detail string.
    pub fn metadata_at(path: &std::path::Path, detail: impl std::fmt::Display) -> Self {
        CoreError::Metadata(format!("{}: {detail}", path.display()))
    }
}

/// Convenience alias used across the crate.
pub type Result<T> = std::result::Result<T, CoreError>;

/// Re-export for callers that need the path builder.
pub type PathBufError = (PathBuf, CoreError);
