//! Domain types shared by the library, the index and the UI boundary.

use serde::{Deserialize, Serialize};

/// A book identity: the directory name inside the library folder.
pub type BookId = String;

/// Bibliographic fields the user sees and can edit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookMeta {
    pub title: String,
    pub author: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// File name of the cover image inside the book directory, when one exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
}

impl BookMeta {
    /// Start a book's metadata with the two required fields.
    pub fn new(title: impl Into<String>, author: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            author: author.into(),
            series: None,
            tag: None,
            cover: None,
        }
    }
}

/// One file format of a book.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormatFile {
    /// Lower-case extension without the dot, e.g. `epub`.
    pub ext: String,
    /// File name inside the book directory.
    pub filename: String,
    pub bytes: u64,
}

/// A library entry: metadata plus every format file attached to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Book {
    pub id: BookId,
    pub meta: BookMeta,
    pub formats: Vec<FormatFile>,
    /// RFC 3339 timestamp of first import.
    pub added_at: String,
}

/// Fields a user may change; `None` leaves the current value alone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetaPatch {
    pub title: Option<String>,
    pub author: Option<String>,
    pub series: Option<Option<String>>,
    pub tag: Option<Option<String>>,
}

/// Sidecar file kept inside each book directory so edits survive an index rebuild.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sidecar {
    #[serde(flatten)]
    pub meta: BookMeta,
    pub added_at: String,
}

/// Extracted metadata plus an optional cover image ready to be written into a book directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extracted {
    pub meta: BookMeta,
    pub cover: Option<CoverImage>,
}

/// A cover image and its file extension (without the dot).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverImage {
    pub ext: String,
    pub data: Vec<u8>,
}

/// A metadata candidate returned by a bibliographic source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub source: String,
}

/// Kindle delivery settings, minus the SMTP password which lives in the OS keychain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KindleSettings {
    pub kindle_address: String,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_user: String,
}

impl Default for KindleSettings {
    fn default() -> Self {
        Self {
            kindle_address: String::new(),
            smtp_host: String::new(),
            smtp_port: 465,
            smtp_user: String::new(),
        }
    }
}

/// Persisted app settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub library_path: Option<String>,
    #[serde(default)]
    pub kindle: KindleSettings,
}
