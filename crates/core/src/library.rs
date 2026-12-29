//! The library folder: imports, metadata edits, index rebuilds.

use crate::error::{CoreError, Result};
use crate::index::Index;
use crate::metadata;
use crate::time::{format_unix_secs, now_rfc3339};
use crate::types::{Book, BookMeta, CoverImage, FormatFile, MetaPatch, Sidecar};
use crate::util;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const META_DIR: &str = ".calibre-lite";
const INDEX_FILE: &str = "index.sqlite";
const SIDECAR_FILE: &str = "metadata.json";

/// An opened library: a directory of book folders plus a cached index.
pub struct Library {
    root: PathBuf,
    index: Index,
}

impl Library {
    /// Open or create a library at `root`, creating its metadata directory and index.
    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root)?;
        let meta_dir = root.join(META_DIR);
        fs::create_dir_all(&meta_dir)?;
        let index = Index::open(&meta_dir.join(INDEX_FILE))?;
        Ok(Self { root, index })
    }

    /// The library folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The index handle, for read-only queries.
    pub fn index(&self) -> &Index {
        &self.index
    }

    /// The directory holding one book's files.
    pub fn book_dir(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }

    /// Path of one file inside a book directory, refusing unsafe names and escapes.
    pub fn checked_file_path(&self, id: &str, filename: &str) -> Result<PathBuf> {
        if !util::is_safe_component(id) || !util::is_safe_component(filename) {
            return Err(CoreError::InvalidLibrary("unsafe library path".to_string()));
        }
        let dir = self.root.join(id);
        if !dir.is_dir() {
            return Err(CoreError::not_found(&dir));
        }
        let canon_root = fs::canonicalize(&self.root)?;
        let canon_dir = fs::canonicalize(&dir)?;
        if !canon_dir.starts_with(&canon_root) {
            return Err(CoreError::InvalidLibrary("unsafe library path".to_string()));
        }
        let path = dir.join(filename);
        if !path.is_file() {
            return Err(CoreError::not_found(&path));
        }
        let canon_path = fs::canonicalize(&path)?;
        if !canon_path.starts_with(&canon_dir) {
            return Err(CoreError::InvalidLibrary("unsafe library path".to_string()));
        }
        Ok(canon_path)
    }

    /// All books, ordered by title then author.
    pub fn list_books(&self) -> Result<Vec<Book>> {
        self.index.list_books()
    }

    /// One book by id from the index.
    pub fn get_book(&self, id: &str) -> Result<Option<Book>> {
        if !util::is_safe_component(id) {
            return Ok(None);
        }
        self.index.get_book(id)
    }

    /// Import files into the library, grouping matching title+author under one entry.
    pub fn import_files(&mut self, paths: &[PathBuf]) -> Result<Vec<Book>> {
        let mut out = Vec::new();
        for path in paths {
            out.push(self.import_one(path)?);
        }
        Ok(out)
    }

    fn import_one(&mut self, path: &Path) -> Result<Book> {
        if !path.is_file() {
            return Err(CoreError::not_found(path));
        }
        if fs::metadata(path)?.len() == 0 {
            return Err(CoreError::metadata_at(path, "file is empty"));
        }
        let ext = util::ext_of(path);
        let extracted = metadata::extract(path)?;

        // Existing book with the same normalized title+author?
        let key = util::book_key(&extracted.meta);
        let existing = self
            .index
            .list_books()?
            .into_iter()
            .find(|b| util::book_key(&b.meta) == key);

        let (id, mut meta, added_at, mut formats, newly_created) = match existing {
            Some(book) => (book.id, book.meta, book.added_at, book.formats, false),
            None => {
                let id = self.allocate_id(&extracted.meta);
                (id, extracted.meta.clone(), now_rfc3339(), Vec::new(), true)
            }
        };

        let dir = self.root.join(&id);
        let result = (|| -> Result<Book> {
            fs::create_dir_all(&dir)?;

            let filename = util::sanitize_filename(&util::file_name_of(path));
            let dest = dir.join(&filename);
            let same_path = path == dest
                || match (fs::canonicalize(path), fs::canonicalize(&dest)) {
                    (Ok(a), Ok(b)) => a == b,
                    _ => false,
                };
            if !same_path {
                fs::copy(path, &dest)?;
            }

            // Replace any previous file of the same format.
            if let Some(old) = formats.iter().find(|f| f.ext == ext) {
                if old.filename != filename {
                    let _ = fs::remove_file(dir.join(&old.filename));
                }
            }
            let bytes = fs::metadata(&dest)?.len();
            formats.retain(|f| f.ext != ext);
            formats.push(FormatFile {
                ext: ext.clone(),
                filename,
                bytes,
            });
            formats.sort_by(|a, b| a.ext.cmp(&b.ext));

            // Store the cover image in the book directory.
            if let Some(CoverImage { ext: cext, data }) = extracted.cover {
                let cover_name = format!("cover.{}", util::sanitize_filename(&cext));
                fs::write(dir.join(&cover_name), &data)?;
                meta.cover = Some(cover_name);
            }

            write_sidecar(&dir, &meta, &added_at)?;
            let book = Book {
                id: id.clone(),
                meta,
                formats,
                added_at,
            };
            self.index.upsert_book(&book)?;
            Ok(book)
        })();

        match result {
            Ok(book) => Ok(book),
            Err(e) => {
                if newly_created {
                    let _ = fs::remove_dir_all(&dir);
                }
                Err(e)
            }
        }
    }

    fn allocate_id(&self, meta: &BookMeta) -> String {
        let base = util::slugify(&format!("{} {}", meta.title, meta.author));
        let base = if base == "book" {
            util::slugify(&meta.title)
        } else {
            base
        };
        let mut candidate = base.clone();
        let mut n = 2;
        while self.root.join(&candidate).exists() {
            candidate = format!("{base}-{n}");
            n += 1;
        }
        candidate
    }

    /// Apply a metadata edit to one book, updating its sidecar and index row.
    pub fn update_meta(&mut self, id: &str, patch: MetaPatch) -> Result<Book> {
        if !util::is_safe_component(id) {
            return Err(CoreError::InvalidLibrary("unsafe book id".to_string()));
        }
        let mut book = self
            .index
            .get_book(id)?
            .ok_or_else(|| CoreError::InvalidLibrary(format!("no such book: {id}")))?;
        if let Some(title) = patch.title {
            let t = title.trim().to_string();
            if t.is_empty() {
                return Err(CoreError::InvalidLibrary("title cannot be empty".into()));
            }
            book.meta.title = t;
        }
        if let Some(author) = patch.author {
            let a = author.trim().to_string();
            if a.is_empty() {
                return Err(CoreError::InvalidLibrary("author cannot be empty".into()));
            }
            book.meta.author = a;
        }
        if let Some(series) = patch.series {
            book.meta.series = series.and_then(non_empty);
        }
        if let Some(tag) = patch.tag {
            book.meta.tag = tag.and_then(non_empty);
        }
        let dir = self.root.join(id);
        write_sidecar(&dir, &book.meta, &book.added_at)?;
        self.index.upsert_book(&book)?;
        Ok(book)
    }

    /// Move a book's folder into the library's hidden trash and drop its index row.
    ///
    /// The files are recoverable by hand under `.calibre-lite/trash/`; the app never
    /// deletes a book permanently.
    pub fn delete_book(&mut self, id: &str) -> Result<()> {
        if !util::is_safe_component(id) {
            return Err(CoreError::InvalidLibrary("unsafe book id".to_string()));
        }
        let book = self
            .index
            .get_book(id)?
            .ok_or_else(|| CoreError::InvalidLibrary(format!("no such book: {id}")))?;
        let dir = self.root.join(&book.id);
        if dir.is_dir() {
            let trash = self.root.join(META_DIR).join("trash");
            fs::create_dir_all(&trash)?;
            let stamp = std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let mut target = trash.join(format!("{}-{stamp}", book.id));
            let mut n = 2;
            while target.exists() {
                target = trash.join(format!("{}-{stamp}-{n}", book.id));
                n += 1;
            }
            fs::rename(&dir, &target)?;
        }
        self.index.delete_book(id)?;
        Ok(())
    }

    /// Apply one metadata patch to many books, validating every id before changing any.
    pub fn update_many(&mut self, ids: &[String], patch: MetaPatch) -> Result<Vec<Book>> {
        if ids.is_empty() {
            return Err(CoreError::InvalidLibrary("no books selected".to_string()));
        }
        for id in ids {
            if !util::is_safe_component(id) {
                return Err(CoreError::InvalidLibrary("unsafe book id".to_string()));
            }
            if self.index.get_book(id)?.is_none() {
                return Err(CoreError::InvalidLibrary(format!("no such book: {id}")));
            }
        }
        let mut updated = Vec::new();
        for id in ids {
            updated.push(self.update_meta(id, patch.clone())?);
        }
        Ok(updated)
    }

    /// Rebuild the SQLite index from the library folders and sidecars.
    pub fn rebuild_index(&mut self) -> Result<Vec<Book>> {
        self.index.clear()?;
        if !self.root.is_dir() {
            return Ok(Vec::new());
        }
        let mut books = Vec::new();
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !path.is_dir()
                || name == META_DIR
                || name.starts_with('.')
                || !util::is_safe_component(name)
            {
                continue;
            }
            if let Ok(Some(book)) = self.load_book_dir(&path, name) {
                self.index.upsert_book(&book)?;
                books.push(book);
            }
        }
        books.sort_by(|a, b| {
            a.meta
                .title
                .to_lowercase()
                .cmp(&b.meta.title.to_lowercase())
                .then_with(|| {
                    a.meta
                        .author
                        .to_lowercase()
                        .cmp(&b.meta.author.to_lowercase())
                })
        });
        Ok(books)
    }

    fn load_book_dir(&self, dir: &Path, id: &str) -> Result<Option<Book>> {
        let sidecar_path = dir.join(SIDECAR_FILE);
        let sidecar_text = fs::read_to_string(&sidecar_path).ok();
        let mut had_sidecar = false;
        let sidecar: Option<Sidecar> = match sidecar_text.as_deref() {
            Some(text) => match serde_json::from_str::<Sidecar>(text) {
                Ok(sc) => {
                    had_sidecar = true;
                    Some(sc)
                }
                Err(_) => None,
            },
            None => None,
        };

        let mut formats = Vec::new();
        let mut first_file: Option<PathBuf> = None;
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(fname) = p.file_name().and_then(|n| n.to_str()).map(str::to_string) else {
                continue;
            };
            if fname == SIDECAR_FILE || !util::is_safe_component(&fname) {
                continue;
            }
            if util::is_cover_filename(&fname) {
                continue;
            }
            let ext = util::ext_of(&p);
            if ext.is_empty() {
                continue;
            }
            if first_file.is_none() {
                first_file = Some(p.clone());
            }
            formats.push(FormatFile {
                ext,
                filename: fname,
                bytes: fs::metadata(&p)?.len(),
            });
        }
        if formats.is_empty() {
            return Ok(None);
        }
        formats.sort_by(|a, b| a.ext.cmp(&b.ext));

        let (mut meta, added_at) = if let Some(sc) = sidecar {
            (sc.meta, sc.added_at)
        } else {
            let extracted = match first_file.as_deref() {
                Some(f) => metadata::extract(f).unwrap_or_else(|_| metadata::from_filename(f)),
                None => return Ok(None),
            };
            let added = fs::metadata(dir)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| format_unix_secs(d.as_secs()))
                .unwrap_or_else(|| "1970-01-01T00:00:00Z".to_string());
            (extracted.meta, added)
        };

        // A cover reference must be a plain file name in this directory.
        if let Some(c) = meta.cover.clone() {
            if !util::is_safe_component(&c) || !dir.join(&c).is_file() {
                meta.cover = None;
            }
        }
        if meta.cover.is_none() {
            for ext in ["jpg", "jpeg", "png", "gif", "webp"] {
                let name = format!("cover.{ext}");
                if dir.join(&name).is_file() {
                    meta.cover = Some(name);
                    break;
                }
            }
        }
        if !had_sidecar {
            write_sidecar(dir, &meta, &added_at)?;
        }

        Ok(Some(Book {
            id: id.to_string(),
            meta,
            formats,
            added_at,
        }))
    }
}

fn write_sidecar(dir: &Path, meta: &BookMeta, added_at: &str) -> Result<()> {
    let sidecar = Sidecar {
        meta: meta.clone(),
        added_at: added_at.to_string(),
    };
    let json = serde_json::to_string_pretty(&sidecar)
        .map_err(|e| CoreError::Metadata(format!("could not serialize metadata: {e}")))?;
    fs::write(dir.join(SIDECAR_FILE), json)?;
    Ok(())
}

fn non_empty(s: String) -> Option<String> {
    let t = s.trim().to_string();
    if t.is_empty() {
        None
    } else {
        Some(t)
    }
}
