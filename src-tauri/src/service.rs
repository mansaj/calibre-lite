//! Headless application service backing the Tauri commands.
//!
//! Every method takes `&self` and is testable without a Tauri runtime.

use base64::Engine;
use calibre_lite_core::kindle::{self, Mailer, SmtpMailer};
use calibre_lite_core::metadata_fetch::{self, HttpClient, UreqClient};
use calibre_lite_core::settings::{KeyringSecrets, SecretStore, SettingsStore};
use calibre_lite_core::{
    AppSettings, Book, Candidate, CoreError, KindleSettings, Library, MetaPatch,
};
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
        let service = Self::with_parts(
            settings_store,
            Box::new(KeyringSecrets),
            Box::new(UreqClient),
            Box::new(SmtpMailerFactory),
            library,
        );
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

    /// Copy files into the library and return the refreshed book list.
    pub fn import_files(&self, paths: &[String]) -> Result<Vec<Book>, CoreError> {
        let paths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
        self.with_library(|lib| {
            lib.import_files(&paths)?;
            lib.list_books()
        })
    }

    /// Import every book file under a folder (recursively) and return the refreshed book list.
    pub fn import_folder(&self, folder: &str) -> Result<Vec<Book>, CoreError> {
        let root = PathBuf::from(folder);
        if !root.is_dir() {
            return Err(CoreError::not_found(&root));
        }
        let mut paths = Vec::new();
        collect_book_files(&root, &mut paths, 8)?;
        paths.sort();
        self.with_library(|lib| {
            let mut first_error: Option<CoreError> = None;
            for path in &paths {
                if let Err(e) = lib.import_files(std::slice::from_ref(path)) {
                    if first_error.is_none() {
                        first_error = Some(e);
                    }
                }
            }
            match first_error {
                Some(e) => Err(e),
                None => lib.list_books(),
            }
        })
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
