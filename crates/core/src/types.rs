//! Domain types shared by the library, the index and the UI boundary.

use serde::{Deserialize, Deserializer, Serialize};

/// Distinguish "field absent" (`None`) from JSON `null` (`Some(None)`), so
/// `{"series": null}` clears a field while `{}` leaves it unchanged.
fn double_option<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer).map(Some)
}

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
    #[serde(default, deserialize_with = "double_option")]
    pub series: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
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
    /// Full-size cover URL on the source site, when the candidate has a cover.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_url: Option<String>,
    /// Small cover preview inlined as a `data:` URL by fetch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_preview: Option<String>,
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

fn default_max_attachment_bytes() -> u64 {
    25 * 1024 * 1024
}

/// Persisted app settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub library_path: Option<String>,
    #[serde(default)]
    pub kindle: KindleSettings,
    /// Mail attachment ceiling for Send to Kindle; defaults to 25 MiB.
    #[serde(default = "default_max_attachment_bytes")]
    pub max_attachment_bytes: u64,
    /// Fill in missing metadata for newly imported books (off by default).
    #[serde(default)]
    pub auto_fetch_metadata: bool,
    /// Folder watched for new book files (imported automatically).
    #[serde(default)]
    pub watch_folder: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            library_path: None,
            kindle: KindleSettings::default(),
            max_attachment_bytes: default_max_attachment_bytes(),
            auto_fetch_metadata: false,
            watch_folder: None,
        }
    }
}
