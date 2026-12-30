//! Headless application service backing the Tauri commands.
//!
//! Every method takes `&self` and is testable without a Tauri runtime.

use base64::Engine;
use calibre_lite_core::duplicates::DuplicateGroup;
use calibre_lite_core::kindle::{self, Mailer, SmtpMailer};
use calibre_lite_core::metadata_fetch::{self, HttpClient, UreqClient};
use calibre_lite_core::settings::{KeyringSecrets, SecretStore, SettingsStore};
use calibre_lite_core::usb;
use calibre_lite_core::{
    AppSettings, Book, Candidate, CoreError, KindleSettings, Library, MetaPatch,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Extensions a folder import picks up.
const IMPORTABLE: [&str; 6] = ["epub", "pdf", "docx", "txt", "mobi", "azw3"];

/// Creates a mail transport for a settings/password pair; tests inject a recorder.
pub trait MailerFactory: Send + Sync {
    fn make(&self, settings: KindleSettings, password: String) -> Box<dyn Mailer>;
}

/// Real factory that builds an SMTP mailer.
pub struct SmtpMailerFactory;

impl MailerFactory for SmtpMailerFactory {
    fn make(&self, settings: KindleSettings, password: String) -> Box<dyn Mailer> {
        Box::new(SmtpMailer::new(settings, password))
    }
}

/// Application service: settings, the open library, metadata fetch and Kindle delivery.
pub struct Service {
    settings_store: Mutex<SettingsStore>,
    secrets: Box<dyn SecretStore + Send + Sync>,
    http: Box<dyn HttpClient + Send + Sync>,
    mailers: Box<dyn MailerFactory>,
    library: Mutex<Option<Library>>,
    watch_seen: Mutex<HashMap<PathBuf, (u64, u64)>>,
    watch_seen_path: Option<PathBuf>,
}

/// Result of an import command: the refreshed library plus how many books auto-fetch filled.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportOutcome {
    pub books: Vec<Book>,
    pub auto_fetched: usize,
}

/// Result of applying a metadata candidate: the book, and whether its cover changed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyOutcome {
    pub book: Book,
    pub cover_applied: bool,
    pub cover_error: Option<String>,
}

/// Result of importing a calibre library folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibreOutcome {
    pub books: Vec<Book>,
    pub imported: usize,
    pub skipped: usize,
    pub auto_fetched: usize,
}

impl Service {
    /// Open the service for real use: settings live in `config_dir`, the password in the OS keychain.
    pub fn open(config_dir: &Path) -> Result<Self, CoreError> {
        std::fs::create_dir_all(config_dir)?;
        let settings_store = SettingsStore::open(&config_dir.join("settings.sqlite"))?;
        // A corrupt settings file must not block startup; fall back to defaults.
        let mut settings = settings_store.load().unwrap_or_default();

        let mut library = None;
        if let Some(path) = settings.library_path.clone() {
            if Path::new(&path).is_dir() {
                library = Library::open(&path).ok();
            }
            if library.is_none() {
                // Forget a missing or unreadable library so first-run setup shows again.
                settings.library_path = None;
                let _ = settings_store.save(&settings);
            }
        }
        let mut service = Self::with_parts(
            settings_store,
            Box::new(KeyringSecrets),
            Box::new(UreqClient),
            Box::new(SmtpMailerFactory),
            library,
        );
        service.watch_seen_path = Some(config_dir.join("watch-seen.json"));
        // A missing seen file leaves the map empty on purpose: files currently in
        // the watch folder are imported/merged instead of silently ignored.
        let _ = service.load_watch_seen();
        Ok(service)
    }

    /// Construct with injected parts (tests).
    pub fn with_parts(
        settings_store: SettingsStore,
        secrets: Box<dyn SecretStore + Send + Sync>,
        http: Box<dyn HttpClient + Send + Sync>,
        mailers: Box<dyn MailerFactory>,
        library: Option<Library>,
    ) -> Self {
        Self {
            settings_store: Mutex::new(settings_store),
            secrets,
            http,
            mailers,
            library: Mutex::new(library),
            watch_seen: Mutex::new(HashMap::new()),
            watch_seen_path: None,
        }
    }

    fn settings(&self) -> Result<AppSettings, CoreError> {
        self.settings_store
            .lock()
            .map_err(|_| CoreError::InvalidLibrary("settings lock poisoned".into()))?
            .load()
    }

    fn save_settings(&self, settings: &AppSettings) -> Result<(), CoreError> {
        self.settings_store
            .lock()
            .map_err(|_| CoreError::InvalidLibrary("settings lock poisoned".into()))?
            .save(settings)
    }

    fn with_library<T>(
        &self,
        f: impl FnOnce(&mut Library) -> Result<T, CoreError>,
    ) -> Result<T, CoreError> {
        let mut guard = self
            .library
            .lock()
            .map_err(|_| CoreError::InvalidLibrary("library lock poisoned".into()))?;
        match guard.as_mut() {
            Some(lib) => f(lib),
            None => Err(CoreError::InvalidLibrary("no library selected".into())),
        }
    }

    /// The remembered library folder, if a working library is open.
    pub fn library_path(&self) -> Result<Option<String>, CoreError> {
        Ok(self.settings()?.library_path)
    }

    /// Open (or create) a library at `path`, remember it, and return its books.
    pub fn set_library(&self, path: &str) -> Result<Vec<Book>, CoreError> {
        let mut library = Library::open(path)?;
        let mut books = library.list_books()?;
        if books.is_empty() {
            // A fresh index over an existing folder of books: rebuild from files and sidecars.
            books = library.rebuild_index()?;
        }
        let mut settings = self.settings()?;
        settings.library_path = Some(path.to_string());
        self.save_settings(&settings)?;
        *self
            .library
            .lock()
            .map_err(|_| CoreError::InvalidLibrary("library lock poisoned".into()))? =
            Some(library);
        Ok(books)
    }

    /// Rebuild the index from the library folder and return the books.
    pub fn rebuild_index(&self) -> Result<Vec<Book>, CoreError> {
        self.with_library(|lib| lib.rebuild_index())
    }

    /// All books in the open library.
    pub fn list_books(&self) -> Result<Vec<Book>, CoreError> {
        self.with_library(|lib| lib.list_books())
    }

    /// Auto-fill metadata for the given books when they have no author yet.
    /// HTTP runs outside the library lock so listing and edits stay responsive.
    fn auto_fetch_books(&self, ids: &[String]) -> usize {
        let mut filled = 0;
        for id in ids {
            let Ok(Some(book)) = self.with_library(|lib| lib.get_book(id)) else {
                continue;
            };
            if book.meta.author != "Unknown author" {
                continue;
            }
            let Ok(candidates) = metadata_fetch::fetch_candidates(&book.meta, self.http.as_ref())
            else {
                continue;
            };
            let Some(top) = candidates.first() else {
                continue;
            };
            // Fill empty fields only; never overwrite what the user already has.
            let meta = &book.meta;
            let patch = MetaPatch {
                author: Some(top.author.clone()),
                year: if meta.year.is_none() {
                    top.year.map(Some)
                } else {
                    None
                },
                publisher: if meta.publisher.is_none() {
                    top.publisher.clone().map(Some)
                } else {
                    None
                },
                language: if meta.language.is_none() {
                    top.language.clone().map(Some)
                } else {
                    None
                },
                isbn: if meta.isbn.is_none() {
                    top.isbn.clone().map(Some)
                } else {
                    None
                },
                tags: if meta.tags.is_empty() && !top.tags.is_empty() {
                    Some(top.tags.clone())
                } else {
                    None
                },
                ..Default::default()
            };
            if self.update_book(id, patch).is_err() {
                continue;
            }
            if meta.cover.is_none() {
                if let Some(url) = &top.cover_url {
                    if let Ok(bytes) = self.http.get_bytes(url) {
                        let _ = self.with_library(|lib| lib.apply_cover(id, &bytes));
                    }
                }
            }
            filled += 1;
        }
        filled
    }

    /// Copy files into the library and return the refreshed book list.
    pub fn import_files(&self, paths: &[String]) -> Result<ImportOutcome, CoreError> {
        let paths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
        let auto = self.settings()?.auto_fetch_metadata;
        let imported = self.with_library(|lib| lib.import_files(&paths))?;
        let mut auto_fetched = 0;
        if auto {
            let ids: Vec<String> = imported.iter().map(|b| b.id.clone()).collect();
            auto_fetched = self.auto_fetch_books(&ids);
        }
        Ok(ImportOutcome {
            books: self.list_books()?,
            auto_fetched,
        })
    }

    /// Import every book file under a folder (recursively) and return the refreshed book list.
    pub fn import_folder(&self, folder: &str) -> Result<ImportOutcome, CoreError> {
        let root = PathBuf::from(folder);
        if !root.is_dir() {
            return Err(CoreError::not_found(&root));
        }
        let mut paths = Vec::new();
        collect_book_files(&root, &mut paths, 8)?;
        paths.sort();
        let auto = self.settings()?.auto_fetch_metadata;
        let imported_ids = self.with_library(|lib| {
            let mut first_error: Option<CoreError> = None;
            let mut imported_ids: Vec<String> = Vec::new();
            for path in &paths {
                match lib.import_files(std::slice::from_ref(path)) {
                    Ok(books) => imported_ids.extend(books.into_iter().map(|b| b.id)),
                    Err(e) => {
                        if first_error.is_none() {
                            first_error = Some(e);
                        }
                    }
                }
            }
            if let Some(e) = first_error {
                return Err(e);
            }
            Ok(imported_ids)
        })?;
        let mut auto_fetched = 0;
        if auto {
            auto_fetched = self.auto_fetch_books(&imported_ids);
        }
        Ok(ImportOutcome {
            books: self.list_books()?,
            auto_fetched,
        })
    }

    /// Import an existing calibre library folder into a (new) Calibre Lite library.
    pub fn import_calibre(
        &self,
        calibre_folder: &str,
        library_path: &str,
    ) -> Result<CalibreOutcome, CoreError> {
        let source = PathBuf::from(calibre_folder);
        if !source.is_dir() {
            return Err(CoreError::not_found(&source));
        }
        // Refuse a destination inside the calibre folder itself (scanning would loop).
        let source_canon = source.canonicalize().unwrap_or_else(|_| source.clone());
        let dest_path = PathBuf::from(library_path);
        let dest_canon = dest_path.canonicalize().unwrap_or_else(|_| {
            match (
                dest_path.parent().and_then(|p| p.canonicalize().ok()),
                dest_path.file_name(),
            ) {
                (Some(parent), Some(name)) => parent.join(name),
                _ => dest_path.clone(),
            }
        });
        if dest_canon == source_canon || dest_canon.starts_with(&source_canon) {
            return Err(CoreError::InvalidLibrary(
                "choose a library folder outside the calibre library folder".into(),
            ));
        }
        if !calibre_lite_core::calibre::contains_books(&source)? {
            return Err(CoreError::Metadata(
                "no books found in that calibre folder — is it your calibre library?".to_string(),
            ));
        }
        let dest_existed = dest_path.exists();
        let mut library = Library::open(library_path)?;
        let result = library.import_calibre(&source)?;
        if result.imported == 0 {
            if !dest_existed {
                let _ = std::fs::remove_dir_all(library_path);
            }
            return Err(CoreError::Metadata(format!(
                "no books could be imported from that calibre folder ({} skipped)",
                result.skipped
            )));
        }
        let mut settings = self.settings()?;
        settings.library_path = Some(library_path.to_string());
        self.save_settings(&settings)?;
        *self
            .library
            .lock()
            .map_err(|_| CoreError::InvalidLibrary("library lock poisoned".into()))? =
            Some(library);
        let auto = self.settings()?.auto_fetch_metadata;
        let mut auto_fetched = 0;
        if auto {
            let ids: Vec<String> = self
                .list_books()?
                .into_iter()
                .filter(|b| b.meta.author == "Unknown author")
                .map(|b| b.id)
                .collect();
            auto_fetched = self.auto_fetch_books(&ids);
        }
        Ok(CalibreOutcome {
            books: self.list_books()?,
            imported: result.imported,
            skipped: result.skipped,
            auto_fetched,
        })
    }

    /// Download a candidate cover URL and apply it to a book; text fields are applied
    /// separately through `update_book` per chosen field.
    pub fn apply_cover_url(&self, id: &str, url: &str) -> Result<ApplyOutcome, CoreError> {
        let book = self
            .with_library(|lib| lib.get_book(id))?
            .ok_or_else(|| CoreError::InvalidLibrary(format!("no such book: {id}")))?;
        match self.http.get_bytes(url) {
            Ok(bytes) => match self.with_library(|lib| lib.apply_cover(id, &bytes)) {
                Ok(book) => Ok(ApplyOutcome {
                    book,
                    cover_applied: true,
                    cover_error: None,
                }),
                Err(e) => Ok(ApplyOutcome {
                    book,
                    cover_applied: false,
                    cover_error: Some(e.to_string()),
                }),
            },
            Err(e) => Ok(ApplyOutcome {
                book,
                cover_applied: false,
                cover_error: Some(format!("cover download failed: {e}")),
            }),
        }
    }

    /// All app settings (used by the Settings sheet).
    pub fn get_settings(&self) -> Result<AppSettings, CoreError> {
        self.settings()
    }

    /// Turn auto-fetch of missing metadata for new imports on or off.
    pub fn set_auto_fetch_metadata(&self, enabled: bool) -> Result<(), CoreError> {
        let mut settings = self.settings()?;
        settings.auto_fetch_metadata = enabled;
        self.save_settings(&settings)
    }

    /// Set (or clear) the folder watched for new book files; imports what is already there.
    pub fn set_watch_folder(&self, folder: Option<String>) -> Result<Vec<Book>, CoreError> {
        let mut settings = self.settings()?;
        if let Some(folder) = &folder {
            let root = PathBuf::from(folder);
            if !root.is_dir() {
                return Err(CoreError::not_found(&root));
            }
            let canonical = root.canonicalize().unwrap_or(root);
            if let Some(lib_path) = self.settings()?.library_path {
                if let Ok(lib_root) = PathBuf::from(&lib_path).canonicalize() {
                    if canonical.starts_with(&lib_root) {
                        return Err(CoreError::InvalidLibrary(
                            "the watch folder cannot be inside the library folder".into(),
                        ));
                    }
                }
            }
            settings.watch_folder = Some(canonical.to_string_lossy().into_owned());
        } else {
            settings.watch_folder = None;
        }
        self.save_settings(&settings)?;
        if let Ok(mut seen) = self.watch_seen.lock() {
            seen.clear();
        }
        if folder.is_some() {
            let _ = self.watch_poll()?;
        }
        let _ = self.save_watch_seen();
        self.list_books()
    }

    fn load_watch_seen(&self) -> bool {
        let Some(path) = &self.watch_seen_path else {
            return false;
        };
        let Ok(text) = std::fs::read_to_string(path) else {
            return false;
        };
        let Ok(rows) = serde_json::from_str::<Vec<(String, u64, u64)>>(&text) else {
            return false;
        };
        if let Ok(mut seen) = self.watch_seen.lock() {
            seen.clear();
            for (p, len, mtime) in rows {
                seen.insert(PathBuf::from(p), (len, mtime));
            }
            true
        } else {
            false
        }
    }

    fn save_watch_seen(&self) -> Result<(), CoreError> {
        let Some(path) = &self.watch_seen_path else {
            return Ok(());
        };
        let seen = self
            .watch_seen
            .lock()
            .map_err(|_| CoreError::InvalidLibrary("watch lock poisoned".into()))?;
        let rows: Vec<(String, u64, u64)> = seen
            .iter()
            .map(|(p, (len, mtime))| (p.to_string_lossy().into_owned(), *len, *mtime))
            .collect();
        let json =
            serde_json::to_string(&rows).map_err(|e| CoreError::InvalidLibrary(e.to_string()))?;
        std::fs::write(path, json)?;
        Ok(())
    }

    /// Poll the watched folder; imports new or changed files and returns the new list.
    pub fn watch_poll(&self) -> Result<Option<Vec<Book>>, CoreError> {
        let Some(folder) = self.settings()?.watch_folder else {
            return Ok(None);
        };
        let root = PathBuf::from(&folder);
        if !root.is_dir() {
            return Ok(None);
        }
        let mut files = Vec::new();
        collect_book_files(&root, &mut files, 8)?;
        files.sort();
        let mut pending: Vec<(PathBuf, (u64, u64))> = Vec::new();
        {
            let seen = self
                .watch_seen
                .lock()
                .map_err(|_| CoreError::InvalidLibrary("watch lock poisoned".into()))?;
            for path in files {
                let Some(key) = file_fingerprint(&path) else {
                    continue;
                };
                if seen.get(&path) != Some(&key) {
                    pending.push((path, key));
                }
            }
        }
        if pending.is_empty() {
            return Ok(None);
        }
        // Import one file at a time so a bad file cannot block the others; only
        // successfully imported files are marked seen, failures are retried next poll.
        let mut succeeded = false;
        let mut last_error: Option<CoreError> = None;
        let mut mark: Vec<(PathBuf, (u64, u64))> = Vec::new();
        for (path, key) in pending {
            match self.import_files(&[path.to_string_lossy().into_owned()]) {
                Ok(_) => {
                    succeeded = true;
                    mark.push((path, key));
                }
                Err(e) => last_error = Some(e),
            }
        }
        if !mark.is_empty() {
            if let Ok(mut seen) = self.watch_seen.lock() {
                for (path, key) in mark {
                    seen.insert(path, key);
                }
            }
            let _ = self.save_watch_seen();
        }
        if succeeded {
            Ok(Some(self.list_books()?))
        } else if let Some(e) = last_error {
            Err(e)
        } else {
            Ok(None)
        }
    }

    /// Duplicate groups in the open library.
    pub fn find_duplicates(&self) -> Result<Vec<DuplicateGroup>, CoreError> {
        self.with_library(|lib| lib.find_duplicates())
    }

    /// Merge books into `keep_id` (formats, cover, empty series/tag filled; merged go to trash).
    pub fn merge_books(&self, keep_id: &str, merge_ids: &[String]) -> Result<Book, CoreError> {
        self.with_library(|lib| lib.merge_books(keep_id, merge_ids))
    }

    /// Copy a book's format to a USB-connected Kindle's documents folder.
    pub fn send_to_kindle_usb(&self, id: &str, ext: &str) -> Result<String, CoreError> {
        let ext = ext.trim_start_matches('.').to_ascii_lowercase();
        usb::check_usb_format(&ext)?;
        let path = self.with_library(|lib| {
            let book = lib
                .get_book(id)?
                .ok_or_else(|| CoreError::InvalidLibrary(format!("no such book: {id}")))?;
            let format = book.formats.iter().find(|f| f.ext == ext).ok_or_else(|| {
                CoreError::UnsupportedFormat(format!(
                    "this book has no .{ext} file to copy (format not present)"
                ))
            })?;
            lib.checked_file_path(&book.id, &format.filename)
        })?;
        let devices = usb::find_kindle_volumes();
        let device = devices.first().ok_or_else(|| {
            CoreError::InvalidLibrary(
                "No Kindle found over USB — connect your Kindle with a cable and make sure it is mounted".into(),
            )
        })?;
        usb::send_file_to_kindle(device, &path, &ext)
    }

    /// Convert the book's EPUB to MOBI and attach it as a new format.
    pub fn convert_to_kindle(&self, id: &str) -> Result<Book, CoreError> {
        self.with_library(|lib| lib.convert_to_kindle(id))
    }

    /// Absolute path of the file to hand to the OS reader (EPUB preferred).
    pub fn open_book(&self, id: &str) -> Result<String, CoreError> {
        self.with_library(|lib| {
            let book = lib
                .get_book(id)?
                .ok_or_else(|| CoreError::InvalidLibrary(format!("no such book: {id}")))?;
            let order = ["epub", "pdf", "docx", "txt"];
            let format = order
                .iter()
                .find_map(|ext| book.formats.iter().find(|f| f.ext == *ext))
                .or_else(|| book.formats.first())
                .ok_or_else(|| CoreError::InvalidLibrary("book has no files".into()))?;
            let path = lib.checked_file_path(&book.id, &format.filename)?;
            Ok(path.to_string_lossy().into_owned())
        })
    }

    /// Remove books; their folders move into the library's hidden trash.
    pub fn delete_books(&self, ids: &[String]) -> Result<Vec<Book>, CoreError> {
        self.with_library(|lib| {
            for id in ids {
                if lib.get_book(id)?.is_none() {
                    return Err(CoreError::InvalidLibrary(format!("no such book: {id}")));
                }
            }
            for id in ids {
                lib.delete_book(id)?;
            }
            lib.list_books()
        })
    }

    /// Apply one metadata patch to many books and return the refreshed list.
    pub fn update_books(&self, ids: &[String], patch: MetaPatch) -> Result<Vec<Book>, CoreError> {
        self.with_library(|lib| {
            lib.update_many(ids, patch)?;
            lib.list_books()
        })
    }

    /// Apply a metadata edit.
    pub fn update_book(&self, id: &str, patch: MetaPatch) -> Result<Book, CoreError> {
        self.with_library(|lib| lib.update_meta(id, patch))
    }

    /// Query Open Library (with Google Books fallback) for metadata candidates.
    pub fn fetch_metadata(&self, id: &str) -> Result<Vec<Candidate>, CoreError> {
        let meta = self.with_library(|lib| {
            lib.get_book(id)?
                .map(|b| b.meta)
                .ok_or_else(|| CoreError::InvalidLibrary(format!("no such book: {id}")))
        })?;
        metadata_fetch::fetch_candidates(&meta, self.http.as_ref())
    }

    /// A `data:` URL for the book's cover, when one exists.
    pub fn cover_data_url(&self, id: &str) -> Result<Option<String>, CoreError> {
        self.with_library(|lib| {
            let Some(book) = lib.get_book(id)? else {
                return Ok(None);
            };
            let Some(cover) = book.meta.cover else {
                return Ok(None);
            };
            let path = match lib.checked_file_path(&book.id, &cover) {
                Ok(p) => p,
                Err(CoreError::NotFound(_)) | Err(CoreError::InvalidLibrary(_)) => return Ok(None),
                Err(e) => return Err(e),
            };
            let bytes = std::fs::read(&path)?;
            let mime = match path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str()
            {
                "png" => "image/png",
                "gif" => "image/gif",
                "webp" => "image/webp",
                _ => "image/jpeg",
            };
            Ok(Some(format!(
                "data:{mime};base64,{}",
                base64::engine::general_purpose::STANDARD.encode(bytes)
            )))
        })
    }

    /// Kindle settings plus whether an SMTP password is stored.
    pub fn get_kindle_settings(&self) -> Result<(KindleSettings, bool), CoreError> {
        let settings = self.settings()?;
        let has_password = self
            .secrets
            .get_password()
            .map(|p| p.is_some())
            .unwrap_or(false);
        Ok((settings.kindle, has_password))
    }

    /// Validate and store Kindle settings. The password is stored first, so a
    /// keychain failure never leaves settings saved without credentials.
    pub fn save_kindle_settings(
        &self,
        kindle: KindleSettings,
        password: Option<String>,
    ) -> Result<(), CoreError> {
        kindle::validate_settings(&kindle)?;
        if let Some(password) = password {
            if !password.is_empty() {
                self.secrets.set_password(&password)?;
            }
        }
        let mut settings = self.settings()?;
        settings.kindle = kindle;
        self.save_settings(&settings)
    }

    /// Check the SMTP connection with the stored settings and password.
    pub fn test_smtp(&self) -> Result<(), CoreError> {
        let settings = self.settings()?;
        self.test_smtp_with(settings.kindle, None)
    }

    /// Check the SMTP connection using draft settings and optional draft password.
    pub fn test_smtp_with(
        &self,
        kindle: KindleSettings,
        password: Option<String>,
    ) -> Result<(), CoreError> {
        kindle::validate_settings(&kindle)?;
        let password = match password {
            Some(p) if !p.is_empty() => p,
            _ => self.secrets.get_password()?.ok_or_else(|| {
                CoreError::InvalidSettings(
                    "no SMTP password saved yet; enter one and save the settings first".into(),
                )
            })?,
        };
        let mailer = self.mailers.make(kindle, password);
        mailer.test_connection()
    }

    /// Send one format of a book to the Kindle address.
    pub fn send_to_kindle(&self, book_id: &str, ext: &str) -> Result<(), CoreError> {
        kindle::check_format(ext)?;
        let file = self.with_library(|lib| {
            let book = lib
                .get_book(book_id)?
                .ok_or_else(|| CoreError::InvalidLibrary(format!("no such book: {book_id}")))?;
            let format = book.formats.iter().find(|f| f.ext == ext).ok_or_else(|| {
                CoreError::UnsupportedFormat(format!("this book has no .{ext} file"))
            })?;
            lib.checked_file_path(&book.id, &format.filename)
        })?;
        let settings = self.settings()?;
        kindle::validate_settings(&settings.kindle)?;
        let password = self.secrets.get_password()?.ok_or_else(|| {
            CoreError::InvalidSettings("no SMTP password saved yet; save the settings first".into())
        })?;
        let mailer = self.mailers.make(settings.kindle.clone(), password);
        kindle::send_to_kindle(
            mailer.as_ref(),
            &settings.kindle,
            &file,
            ext,
            settings.max_attachment_bytes,
        )
    }
}

/// Recursively collect book files under `dir`, bounded in depth.
fn collect_book_files(dir: &Path, out: &mut Vec<PathBuf>, depth: u8) -> Result<(), CoreError> {
    if depth == 0 {
        return Ok(());
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            // Skip the app's own metadata directory and hidden folders.
            let hidden = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with('.'));
            if !hidden {
                collect_book_files(&path, out, depth - 1)?;
            }
            continue;
        }
        if !path.is_file() {
            continue;
        }
        let hidden = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with('.'));
        if hidden {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if IMPORTABLE.contains(&ext.as_str()) {
            out.push(path);
        }
    }
    Ok(())
}

fn file_fingerprint(path: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Some((meta.len(), modified))
}
