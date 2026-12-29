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
        let service = Self::with_parts(
            settings_store,
            Box::new(KeyringSecrets),
            Box::new(UreqClient),
            Box::new(SmtpMailerFactory),
            None,
        );
        // Re-open the remembered library, if it still exists as a directory.
        if let Some(path) = service.settings()?.library_path {
            if Path::new(&path).is_dir() {
                if let Ok(library) = Library::open(&path) {
                    *service
                        .library
                        .lock()
                        .map_err(|_| CoreError::InvalidLibrary("library lock poisoned".into()))? =
                        Some(library);
                }
            }
        }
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

    /// The remembered library folder, if any.
    pub fn library_path(&self) -> Result<Option<String>, CoreError> {
        Ok(self.settings()?.library_path)
    }

    /// Open (or create) a library at `path`, remember it, and return its books.
    pub fn set_library(&self, path: &str) -> Result<Vec<Book>, CoreError> {
        let library = Library::open(path)?;
        let books = library.list_books()?;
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
            let path = lib.book_dir(&book.id).join(&format.filename);
            if !path.is_file() {
                return Err(CoreError::not_found(&path));
            }
            Ok(path.to_string_lossy().into_owned())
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
            let path = lib.book_dir(&book.id).join(&cover);
            if !path.is_file() {
                return Ok(None);
            }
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
        let has_password = self.secrets.get_password()?.is_some();
        Ok((settings.kindle, has_password))
    }

    /// Validate and store Kindle settings; an empty password keeps the stored one.
    pub fn save_kindle_settings(
        &self,
        kindle: KindleSettings,
        password: Option<String>,
    ) -> Result<(), CoreError> {
        kindle::validate_settings(&kindle)?;
        let mut settings = self.settings()?;
        settings.kindle = kindle;
        self.save_settings(&settings)?;
        if let Some(password) = password {
            if !password.is_empty() {
                self.secrets.set_password(&password)?;
            }
        }
        Ok(())
    }

    /// Check the SMTP connection with the stored settings and password.
    pub fn test_smtp(&self) -> Result<(), CoreError> {
        let settings = self.settings()?;
        kindle::validate_settings(&settings.kindle)?;
        let password = self.secrets.get_password()?.ok_or_else(|| {
            CoreError::InvalidSettings("no SMTP password saved yet; save the settings first".into())
        })?;
        let mailer = self.mailers.make(settings.kindle.clone(), password);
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
            Ok(lib.book_dir(&book.id).join(&format.filename))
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
            kindle::DEFAULT_MAX_BYTES,
        )
    }
}
