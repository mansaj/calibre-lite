//! Domain types shared by the library, the index and the UI boundary.

use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;

/// Distinguish "field absent" (`None`) from JSON `null` (`Some(None)`), so
/// `{"series": null}` clears a field while `{}` leaves it unchanged.
fn double_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

/// A book identity: the directory name inside the library folder.
pub type BookId = String;

/// Bibliographic fields the user sees and can edit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookMeta {
    pub title: String,
    pub author: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series_index: Option<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub isbn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pubdate: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comments: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub identifiers: BTreeMap<String, String>,
    /// v0.3 sidecars stored one `tag`; fold it into `tags` on load and never write it.
    #[serde(rename = "tag", default, skip_serializing_if = "Option::is_none")]
    pub legacy_tag: Option<String>,
    /// File name of the cover image inside the book directory, when one exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
}

impl Default for BookMeta {
    fn default() -> Self {
        Self {
            title: String::new(),
            author: "Unknown author".to_string(),
            series: None,
            series_index: None,
            tags: Vec::new(),
            year: None,
            publisher: None,
            language: None,
            isbn: None,
            rating: None,
            pubdate: None,
            comments: None,
            identifiers: BTreeMap::new(),
            legacy_tag: None,
            cover: None,
        }
    }
}

impl BookMeta {
    /// Start a book's metadata with the two required fields.
    pub fn new(title: impl Into<String>, author: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            author: author.into(),
            ..Default::default()
        }
    }

    /// Move a legacy single `tag` into `tags` (called after loading a v0.3 sidecar).
    pub fn fold_legacy_tag(&mut self) {
        if let Some(tag) = self.legacy_tag.take() {
            let tag = tag.trim().to_string();
            if !tag.is_empty() && !self.tags.iter().any(|t| t == &tag) {
                self.tags.insert(0, tag);
            }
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Book {
    pub id: BookId,
    pub meta: BookMeta,
    pub formats: Vec<FormatFile>,
    /// RFC 3339 timestamp of first import.
    pub added_at: String,
}

/// Fields a user may change; `None` leaves the current value alone.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MetaPatch {
    pub title: Option<String>,
    pub author: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    pub series: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub series_index: Option<Option<f32>>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub year: Option<Option<i32>>,
    #[serde(default, deserialize_with = "double_option")]
    pub publisher: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub language: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub isbn: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub rating: Option<Option<f32>>,
    #[serde(default, deserialize_with = "double_option")]
    pub pubdate: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub comments: Option<Option<String>>,
    #[serde(default)]
    pub identifiers: Option<BTreeMap<String, String>>,
    /// Deprecated single-tag patch kept for old callers: maps onto `tags`.
    #[serde(default, deserialize_with = "double_option")]
    pub tag: Option<Option<String>>,
}

/// Sidecar file kept inside each book directory so edits survive an index rebuild.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sidecar {
    #[serde(flatten)]
    pub meta: BookMeta,
    pub added_at: String,
}

/// Extracted metadata plus an optional cover image ready to be written into a book directory.
#[derive(Debug, Clone, PartialEq)]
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

/// A metadata candidate returned by a bibliographic source (merged across sources).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    /// Primary source key (kept for compatibility; `sources` lists every contributor).
    pub source: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub isbn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series_index: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pubdate: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comments: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub identifiers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_preview: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub field_sources: BTreeMap<String, String>,
    #[serde(default)]
    pub has_cover: bool,
    #[serde(default)]
    pub has_summary: bool,
    #[serde(default)]
    pub relevance: u32,
}

/// One downloadable cover candidate from a source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverOption {
    /// Source key: `openlibrary` or `googlebooks`.
    pub source: String,
    /// Human label, e.g. "Open Library" or "Open Library (ISBN)".
    pub label: String,
    pub url: String,
    pub width: u32,
    pub height: u32,
    /// Image source for the picker: a `data:` URL in tests, or the remote URL in production.
    pub preview: String,
}

/// Covers-only fetch result (used by the Change cover dialog).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoverFetchOutcome {
    pub covers: Vec<CoverOption>,
    pub errors: Vec<SourceFailure>,
}

/// A metadata source that failed during a fetch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceFailure {
    pub source: String,
    pub message: String,
}

/// Everything a metadata download produces for one book.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FetchOutcome {
    pub candidates: Vec<Candidate>,
    pub covers: Vec<CoverOption>,
    pub errors: Vec<SourceFailure>,
}

/// Which bibliographic sources are enabled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetadataSources {
    #[serde(default = "default_true")]
    pub google_books: bool,
    #[serde(default = "default_true")]
    pub open_library: bool,
    #[serde(default = "default_true")]
    pub internet_archive: bool,
}

fn default_true() -> bool {
    true
}

impl Default for MetadataSources {
    fn default() -> Self {
        Self {
            google_books: true,
            open_library: true,
            internet_archive: true,
        }
    }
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
    /// Enabled metadata download sources.
    #[serde(default)]
    pub metadata_sources: MetadataSources,
    /// Optional Google Books API key used to raise the anonymous daily quota.
    #[serde(default)]
    pub google_api_key: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            library_path: None,
            kindle: KindleSettings::default(),
            max_attachment_bytes: default_max_attachment_bytes(),
            auto_fetch_metadata: false,
            watch_folder: None,
            metadata_sources: MetadataSources::default(),
            google_api_key: None,
        }
    }
}

/// One folder sitting in the library trash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashEntry {
    /// Folder name inside `.calibre-lite/trash/` (the key passed back to restore).
    pub entry: String,
    pub book_id: String,
    pub title: String,
    pub author: String,
    pub formats: Vec<String>,
    pub bytes: u64,
    pub trashed_at: i64,
    /// `removed` for a normal delete, `merged` for a duplicate merged away.
    pub reason: String,
}

/// Manifest stored next to a trashed folder as `<entry>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashManifest {
    pub book_id: String,
    pub trashed_at: i64,
    pub reason: String,
}
