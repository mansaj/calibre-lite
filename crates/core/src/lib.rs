//! Core domain logic for Calibre Lite: library, metadata, Kindle delivery.
//!
//! This crate has no GUI dependency so every rule is testable headlessly.

pub mod calibre;
pub mod convert;
pub mod covers;
pub mod duplicates;
pub mod error;
pub mod index;
pub mod kindle;
pub mod library;
pub mod metadata;
pub mod metadata_fetch;
pub mod settings;
pub mod time;
pub mod types;
pub mod update;
pub mod usb;
pub mod util;

pub use calibre::CalibreImportResult;
pub use error::{CoreError, Result};
pub use library::Library;
pub use types::{
    AppSettings, Book, BookId, BookMeta, Candidate, CoverFetchOutcome, CoverImage, CoverOption,
    Extracted, FetchOutcome, FormatFile, KindleSettings, MetaPatch, MetadataSources, Sidecar,
    SourceFailure, TrashEntry, TrashManifest,
};
