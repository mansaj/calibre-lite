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

    /// All books, ordered by title then author.
    pub fn list_books(&self) -> Result<Vec<Book>> {
        self.index.list_books()
    }

    /// One book by id from the index.
    pub fn get_book(&self, id: &str) -> Result<Option<Book>> {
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
        let ext = util::ext_of(path);
        let extracted = metadata::extract(path)?;

        // Existing book with the same normalized title+author?
        let key = util::book_key(&extracted.meta);
        let existing = self
            .index
            .list_books()?
            .into_iter()
            .find(|b| util::book_key(&b.meta) == key);

        let (id, mut meta, added_at, mut formats) = match existing {
            Some(book) => (book.id, book.meta, book.added_at, book.formats),
            None => {
                let id = self.allocate_id(&extracted.meta);
                (id, extracted.meta.clone(), now_rfc3339(), Vec::new())
            }
        };

        let dir = self.root.join(&id);
        fs::create_dir_all(&dir)?;

        let filename = util::sanitize_filename(&util::file_name_of(path));
        let dest = dir.join(&filename);
        let same_path = match (fs::canonicalize(path), fs::canonicalize(&dest)) {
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
            if !path.is_dir() || name == META_DIR || name.starts_with('.') {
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
        let sidecar: Option<Sidecar> = match fs::read_to_string(&sidecar_path) {
            Ok(text) => serde_json::from_str(&text).ok(),
            Err(_) => None,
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
            if fname == SIDECAR_FILE {
                continue;
            }
            let ext = util::ext_of(&p);
            if ext.is_empty() {
                continue;
            }
            if sidecar
                .as_ref()
                .and_then(|s| s.meta.cover.as_deref())
                .is_some_and(|c| c == fname)
            {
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

        // Drop a cover reference whose file no longer exists; adopt an unreferenced cover file.
        if let Some(c) = meta.cover.clone() {
            if !dir.join(&c).is_file() {
                meta.cover = None;
            }
        }
        if meta.cover.is_none() {
            for ext in ["jpg", "png", "gif", "webp"] {
                let name = format!("cover.{ext}");
                if dir.join(&name).is_file() {
                    meta.cover = Some(name);
                    break;
                }
            }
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
