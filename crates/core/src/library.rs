//! The library folder: imports, metadata edits, index rebuilds.

use crate::calibre::{self, CalibreEntry, CalibreImportResult};
use crate::duplicates::{hash_file, DuplicateGroup};
use crate::error::{CoreError, Result};
use crate::index::Index;
use crate::metadata;
use crate::time::{format_unix_secs, now_rfc3339};
use crate::types::{
    Book, BookMeta, CoverImage, FormatFile, MetaPatch, Sidecar, TrashEntry, TrashManifest,
};
use crate::util;
use std::collections::{BTreeMap, HashMap};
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
        let mut library = Self { root, index };
        // A fresh/rebuilt index over an existing folder of books must be repopulated
        // from the sidecars, otherwise an upgrade or schema change shows an empty library.
        if library.index.list_books()?.is_empty() && library.has_book_dirs() {
            library.rebuild_index()?;
        }
        Ok(library)
    }

    fn has_book_dirs(&self) -> bool {
        let Ok(entries) = fs::read_dir(&self.root) else {
            return false;
        };
        entries.flatten().any(|entry| {
            let path = entry.path();
            path.is_dir()
                && !entry.file_name().to_string_lossy().starts_with('.')
                && path.join(SIDECAR_FILE).is_file()
        })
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
        let mut by_key = self.books_by_key()?;
        let mut out = Vec::new();
        for path in paths {
            out.push(self.import_one(path, &mut by_key)?);
        }
        Ok(out)
    }

    fn books_by_key(&self) -> Result<HashMap<String, Book>> {
        Ok(self
            .list_books()?
            .into_iter()
            .map(|b| (util::book_key(&b.meta), b))
            .collect())
    }

    fn import_one(&mut self, path: &Path, by_key: &mut HashMap<String, Book>) -> Result<Book> {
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
        let existing = by_key.get(&key).cloned();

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
            Ok(book) => {
                by_key.insert(util::book_key(&book.meta), book.clone());
                Ok(book)
            }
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
        if let Some(series_index) = patch.series_index {
            match series_index {
                Some(v) if !v.is_finite() || v < 0.0 => {
                    return Err(CoreError::InvalidLibrary(
                        "series index must be a non-negative number".into(),
                    ));
                }
                Some(v) => book.meta.series_index = Some(v),
                None => book.meta.series_index = None,
            }
        }
        if let Some(tags) = patch.tags {
            let mut cleaned: Vec<String> = Vec::new();
            for raw in tags {
                let t = raw.trim().to_string();
                if !t.is_empty() && !cleaned.iter().any(|x| x == &t) {
                    cleaned.push(t);
                }
            }
            book.meta.tags = cleaned;
        }
        if let Some(year) = patch.year {
            match year {
                Some(y) if !(1000..=2100).contains(&y) => {
                    return Err(CoreError::InvalidLibrary(
                        "year must be between 1000 and 2100".into(),
                    ));
                }
                Some(y) => book.meta.year = Some(y),
                None => book.meta.year = None,
            }
        }
        if let Some(publisher) = patch.publisher {
            book.meta.publisher = publisher.and_then(non_empty);
        }
        if let Some(language) = patch.language {
            book.meta.language = language.and_then(non_empty);
        }
        if let Some(isbn) = patch.isbn {
            let cleaned = isbn.and_then(non_empty).map(|s| s.replace(['-', ' '], ""));
            match &cleaned {
                Some(value) => {
                    book.meta
                        .identifiers
                        .insert("isbn".to_string(), value.clone());
                }
                None => {
                    book.meta.identifiers.remove("isbn");
                }
            }
            book.meta.isbn = cleaned;
        }
        if let Some(identifiers) = patch.identifiers {
            let mut cleaned: BTreeMap<String, String> = BTreeMap::new();
            for (key, value) in identifiers {
                let key = key.trim().to_ascii_lowercase();
                let raw = value.trim();
                if key.is_empty() || raw.is_empty() {
                    continue;
                }
                if !key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                {
                    return Err(CoreError::InvalidLibrary(
                        "identifier keys may only contain letters, digits, _ or -".into(),
                    ));
                }
                let val = if key == "isbn" {
                    raw.replace(['-', ' '], "")
                } else {
                    raw.to_string()
                };
                if key == "isbn" && !util::valid_isbn(&val) {
                    return Err(CoreError::InvalidLibrary(
                        "ISBN must have 10 or 13 characters".into(),
                    ));
                }
                cleaned.insert(key, val);
            }
            book.meta.isbn = cleaned.get("isbn").cloned();
            book.meta.identifiers = cleaned;
        }
        if let Some(rating) = patch.rating {
            match rating {
                Some(value) if !value.is_finite() || !(0.0..=5.0).contains(&value) => {
                    return Err(CoreError::InvalidLibrary(
                        "rating must be between 0 and 5".into(),
                    ));
                }
                Some(value) => book.meta.rating = Some((value * 2.0).round() / 2.0),
                None => book.meta.rating = None,
            }
        }
        if let Some(pubdate) = patch.pubdate {
            match pubdate {
                Some(value) => {
                    let value = value.trim().to_string();
                    if !util::valid_pubdate(&value) {
                        return Err(CoreError::InvalidLibrary(
                            "published date must be YYYY, YYYY-MM or YYYY-MM-DD".into(),
                        ));
                    }
                    if let Some(year) = util::year_from_pubdate(&value) {
                        book.meta.year = Some(year);
                    }
                    book.meta.pubdate = Some(value);
                }
                None => book.meta.pubdate = None,
            }
        }
        if let Some(comments) = patch.comments {
            book.meta.comments = comments.and_then(non_empty);
        }
        // Deprecated single-tag patch maps onto the tag list.
        if let Some(tag) = patch.tag {
            match tag.and_then(non_empty) {
                Some(t) => book.meta.tags = vec![t],
                None => book.meta.tags.clear(),
            }
        }
        book.meta.legacy_tag = None;
        let dir = self.root.join(id);
        write_sidecar(&dir, &book.meta, &book.added_at)?;
        self.index.upsert_book(&book)?;
        Ok(book)
    }

    /// Import every book found in a calibre library folder.
    ///
    /// Metadata comes from each book's `metadata.opf` (title, author, series, first
    /// subject as tag) with the `cover.*` image when present; format files are copied
    /// into this library, merging into an existing entry with the same title and author.
    pub fn import_calibre(&mut self, folder: &Path) -> Result<CalibreImportResult> {
        let entries = calibre::scan(folder)?;
        let total = entries.len();
        let mut imported = 0usize;
        let mut by_key = self.books_by_key()?;
        for entry in entries {
            if self.import_calibre_entry(entry, &mut by_key).is_ok() {
                imported += 1;
            }
        }
        Ok(CalibreImportResult {
            imported,
            skipped: total - imported,
        })
    }

    fn import_calibre_entry(
        &mut self,
        entry: CalibreEntry,
        by_key: &mut HashMap<String, Book>,
    ) -> Result<Book> {
        let key = util::book_key(&entry.meta);
        let existing = by_key.get(&key).cloned().or_else(|| {
            let title = util::normalize_key(&entry.meta.title);
            by_key
                .values()
                .find(|b| {
                    util::normalize_key(&b.meta.title) == title
                        && util::authors_similar(&b.meta.author, &entry.meta.author)
                })
                .cloned()
        });

        let (id, mut meta, added_at, mut formats, newly_created) = match existing {
            Some(book) => (book.id, book.meta, book.added_at, book.formats, false),
            None => {
                let id = self.allocate_id(&entry.meta);
                (id, entry.meta.clone(), now_rfc3339(), Vec::new(), true)
            }
        };
        let dir = self.root.join(&id);
        let result = (|| -> Result<Book> {
            fs::create_dir_all(&dir)?;
            for src in &entry.files {
                let ext = util::ext_of(src);
                if ext.is_empty() {
                    continue;
                }
                let filename = util::sanitize_filename(&util::file_name_of(src));
                let dest = dir.join(&filename);
                if src != &dest {
                    fs::copy(src, &dest)?;
                }
                if let Some(old) = formats.iter().find(|f| f.ext == ext) {
                    if old.filename != filename {
                        let _ = fs::remove_file(dir.join(&old.filename));
                    }
                }
                let bytes = fs::metadata(&dest)?.len();
                formats.retain(|f| f.ext != ext);
                formats.push(FormatFile {
                    ext,
                    filename,
                    bytes,
                });
            }
            formats.sort_by(|a, b| a.ext.cmp(&b.ext));
            if formats.is_empty() {
                return Err(CoreError::Metadata(
                    "no book files in calibre folder".to_string(),
                ));
            }
            if meta.series.is_none() {
                meta.series = entry.meta.series.clone();
            }
            if meta.series_index.is_none() {
                meta.series_index = entry.meta.series_index;
            }
            if meta.year.is_none() {
                meta.year = entry.meta.year;
            }
            if meta.publisher.is_none() {
                meta.publisher = entry.meta.publisher.clone();
            }
            if meta.language.is_none() {
                meta.language = entry.meta.language.clone();
            }
            if meta.isbn.is_none() {
                meta.isbn = entry.meta.isbn.clone();
            }
            if meta.rating.is_none() {
                meta.rating = entry.meta.rating;
            }
            if meta.pubdate.is_none() {
                meta.pubdate = entry.meta.pubdate.clone();
            }
            if meta.comments.is_none() {
                meta.comments = entry.meta.comments.clone();
            }
            for (key, value) in &entry.meta.identifiers {
                meta.identifiers
                    .entry(key.clone())
                    .or_insert_with(|| value.clone());
            }
            for tag in &entry.meta.tags {
                if !meta.tags.iter().any(|t| t == tag) {
                    meta.tags.push(tag.clone());
                }
            }
            if let Some(CoverImage { ext, data }) = entry.cover {
                if meta.cover.is_none() {
                    let name = format!("cover.{}", util::sanitize_filename(&ext));
                    fs::write(dir.join(&name), &data)?;
                    meta.cover = Some(name);
                }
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
        if result.is_err() && newly_created {
            let _ = fs::remove_dir_all(&dir);
        }
        if let Ok(book) = &result {
            by_key.insert(util::book_key(&book.meta), book.clone());
        }
        result
    }

    /// Convert the book's EPUB into a MOBI file stored beside it as a new format.
    pub fn convert_to_kindle(&mut self, id: &str) -> Result<Book> {
        if !util::is_safe_component(id) {
            return Err(CoreError::InvalidLibrary("unsafe book id".to_string()));
        }
        let mut book = self
            .index
            .get_book(id)?
            .ok_or_else(|| CoreError::InvalidLibrary(format!("no such book: {id}")))?;
        let epub = book
            .formats
            .iter()
            .find(|f| f.ext == "epub")
            .cloned()
            .ok_or_else(|| {
                CoreError::UnsupportedFormat(
                    "conversion needs an EPUB format on this book".to_string(),
                )
            })?;
        if !util::is_safe_component(&epub.filename) {
            return Err(CoreError::InvalidLibrary(
                "unsafe format filename".to_string(),
            ));
        }
        let dir = self.root.join(&book.id);
        let src = dir.join(&epub.filename);
        if !src.is_file() {
            return Err(CoreError::not_found(&src));
        }
        let stem = util::file_stem(&epub.filename);
        let filename = format!("{stem}.mobi");
        let dest = dir.join(&filename);
        crate::convert::convert_epub_to_mobi(&src, &dest)?;
        let bytes = fs::metadata(&dest)?.len();
        if let Some(old) = book.formats.iter().find(|f| f.ext == "mobi") {
            if old.filename != filename && util::is_safe_component(&old.filename) {
                let _ = fs::remove_file(dir.join(&old.filename));
            }
        }
        book.formats.retain(|f| f.ext != "mobi");
        book.formats.push(FormatFile {
            ext: "mobi".to_string(),
            filename,
            bytes,
        });
        book.formats.sort_by(|a, b| a.ext.cmp(&b.ext));
        write_sidecar(&dir, &book.meta, &book.added_at)?;
        self.index.upsert_book(&book)?;
        Ok(book)
    }

    /// Store cover bytes as the book's cover, replacing any existing one.
    ///
    /// The image type is detected from the bytes; an old cover file of another type is
    /// removed. Bad input leaves the existing cover untouched.
    pub fn apply_cover(&mut self, id: &str, bytes: &[u8]) -> Result<Book> {
        if !util::is_safe_component(id) {
            return Err(CoreError::InvalidLibrary("unsafe book id".to_string()));
        }
        let mut book = self
            .index
            .get_book(id)?
            .ok_or_else(|| CoreError::InvalidLibrary(format!("no such book: {id}")))?;
        if bytes.is_empty() {
            return Err(CoreError::Metadata("cover image is empty".to_string()));
        }
        if bytes.len() as u64 > 20 * 1024 * 1024 {
            return Err(CoreError::Metadata(
                "cover image is larger than 20 MB".to_string(),
            ));
        }
        let ext = util::image_ext(bytes).ok_or_else(|| {
            CoreError::Metadata("cover data is not a JPEG, PNG, GIF or WebP image".to_string())
        })?;
        let dir = self.root.join(&book.id);
        if !dir.is_dir() {
            return Err(CoreError::not_found(&dir));
        }
        let new_name = format!("cover.{ext}");
        fs::write(dir.join(&new_name), bytes)?;
        if let Some(old) = book.meta.cover.clone() {
            if old != new_name && util::is_safe_component(&old) {
                let _ = fs::remove_file(dir.join(&old));
            }
        }
        book.meta.cover = Some(new_name);
        write_sidecar(&dir, &book.meta, &book.added_at)?;
        self.index.upsert_book(&book)?;
        Ok(book)
    }

    /// Remove the book's cover image, clearing `meta.cover` and persisting.
    pub fn remove_cover(&mut self, id: &str) -> Result<Book> {
        if !util::is_safe_component(id) {
            return Err(CoreError::InvalidLibrary("unsafe book id".to_string()));
        }
        let mut book = self
            .index
            .get_book(id)?
            .ok_or_else(|| CoreError::InvalidLibrary(format!("no such book: {id}")))?;
        let dir = self.root.join(&book.id);
        if let Some(cover) = book.meta.cover.take() {
            if util::is_safe_component(&cover) {
                let path = dir.join(&cover);
                if path.is_file() {
                    fs::remove_file(path)?;
                }
            }
        }
        write_sidecar(&dir, &book.meta, &book.added_at)?;
        self.index.upsert_book(&book)?;
        Ok(book)
    }

    /// Group entries that are very likely the same book: identical file bytes, or the
    /// same normalized title with equal or unknown authors.
    pub fn find_duplicates(&self) -> Result<Vec<DuplicateGroup>> {
        let books = self.index.list_books()?;
        let n = books.len();
        if n < 2 {
            return Ok(Vec::new());
        }
        let mut parent: Vec<usize> = (0..n).collect();
        fn find(parent: &mut [usize], mut x: usize) -> usize {
            while parent[x] != x {
                parent[x] = parent[parent[x]];
                x = parent[x];
            }
            x
        }
        fn union(
            parent: &mut [usize],
            reasons: &mut [&'static str],
            x: usize,
            y: usize,
            label: &'static str,
        ) {
            let (a, b) = (find(parent, x), find(parent, y));
            if a == b {
                return;
            }
            parent[a] = b;
            let merged = if reasons[a] == "same file" || reasons[b] == "same file" {
                "same file"
            } else if !reasons[b].is_empty() {
                reasons[b]
            } else if !reasons[a].is_empty() {
                reasons[a]
            } else {
                label
            };
            reasons[b] = merged;
        }
        let mut reasons: Vec<&'static str> = vec![""; n];

        let mut hashes: HashMap<String, usize> = HashMap::new();
        let mut titles: HashMap<String, Vec<usize>> = HashMap::new();
        let mut by_size: HashMap<u64, Vec<(usize, PathBuf)>> = HashMap::new();

        for (i, book) in books.iter().enumerate() {
            titles
                .entry(util::normalize_key(&book.meta.title))
                .or_default()
                .push(i);
            for format in &book.formats {
                if let Ok(path) = self.checked_file_path(&book.id, &format.filename) {
                    by_size.entry(format.bytes).or_default().push((i, path));
                }
            }
        }
        for files in by_size.into_values() {
            if files.len() < 2 {
                continue;
            }
            for (i, path) in files {
                if let Ok(hash) = hash_file(&path) {
                    if let Some(&j) = hashes.get(&hash) {
                        union(&mut parent, &mut reasons, i, j, "same file");
                    } else {
                        hashes.insert(hash, i);
                    }
                }
            }
        }

        let compatible = |a: &Book, b: &Book| {
            let na = util::normalize_key(&a.meta.author);
            let nb = util::normalize_key(&b.meta.author);
            let unknown = |s: &str| s.is_empty() || s == "unknownauthor";
            na == nb || unknown(&na) || unknown(&nb)
        };
        for indices in titles.values() {
            for a in 0..indices.len() {
                for b in (a + 1)..indices.len() {
                    let (i, j) = (indices[a], indices[b]);
                    if compatible(&books[i], &books[j]) {
                        union(&mut parent, &mut reasons, i, j, "same title");
                    }
                }
            }
        }

        let mut groups: std::collections::BTreeMap<usize, Vec<usize>> =
            std::collections::BTreeMap::new();
        for i in 0..n {
            let root = find(&mut parent, i);
            groups.entry(root).or_default().push(i);
        }
        let mut out = Vec::new();
        for (root, members) in groups {
            if members.len() < 2 {
                continue;
            }
            let final_root = find(&mut parent, root);
            let reason = if reasons[final_root].is_empty() {
                "same title".to_string()
            } else {
                reasons[final_root].to_string()
            };
            out.push(DuplicateGroup {
                reason,
                books: members.into_iter().map(|i| books[i].clone()).collect(),
            });
        }
        out.sort_by(|a, b| a.books[0].meta.title.cmp(&b.books[0].meta.title));
        Ok(out)
    }

    /// Merge other entries into `keep_id`: missing formats and cover move to the kept
    /// book, series/tag fill empty fields, and the merged entries go to the library trash.
    pub fn merge_books(&mut self, keep_id: &str, merge_ids: &[String]) -> Result<Book> {
        if !util::is_safe_component(keep_id) {
            return Err(CoreError::InvalidLibrary("unsafe book id".to_string()));
        }
        let mut keep = self
            .index
            .get_book(keep_id)?
            .ok_or_else(|| CoreError::InvalidLibrary(format!("no such book: {keep_id}")))?;
        if merge_ids.is_empty() {
            return Err(CoreError::InvalidLibrary("no books to merge".to_string()));
        }
        for id in merge_ids {
            if id == keep_id {
                return Err(CoreError::InvalidLibrary(
                    "cannot merge a book into itself".to_string(),
                ));
            }
            if !util::is_safe_component(id) {
                return Err(CoreError::InvalidLibrary("unsafe book id".to_string()));
            }
            if self.index.get_book(id)?.is_none() {
                return Err(CoreError::InvalidLibrary(format!("no such book: {id}")));
            }
        }

        let keep_dir = self.root.join(keep_id);
        let mut remaining: Vec<String> = Vec::new();
        for id in merge_ids {
            if remaining.contains(id) {
                continue;
            }
            remaining.push(id.clone());
            let other = match self.index.get_book(id)? {
                Some(b) => b,
                None => continue,
            };
            let other_dir = self.root.join(id);

            for format in &other.formats {
                if keep.formats.iter().any(|f| f.ext == format.ext) {
                    continue;
                }
                if !util::is_safe_component(&format.filename) {
                    continue;
                }
                let src = other_dir.join(&format.filename);
                if !src.is_file() {
                    continue;
                }
                let filename = if keep_dir.join(&format.filename).exists() {
                    format!("{}-{}", id, format.filename)
                } else {
                    format.filename.clone()
                };
                fs::copy(&src, keep_dir.join(&filename))?;
                let bytes = fs::metadata(keep_dir.join(&filename))?.len();
                keep.formats.push(FormatFile {
                    ext: format.ext.clone(),
                    filename,
                    bytes,
                });
            }
            if keep.meta.cover.is_none() {
                if let Some(cover) = other.meta.cover.clone() {
                    if util::is_safe_component(&cover) && other_dir.join(&cover).is_file() {
                        let target = if keep_dir.join(&cover).exists() {
                            format!("merged-{}", cover)
                        } else {
                            cover.clone()
                        };
                        fs::copy(other_dir.join(&cover), keep_dir.join(&target))?;
                        keep.meta.cover = Some(target);
                    }
                }
            }
            if keep.meta.series.is_none() {
                keep.meta.series = other.meta.series.clone();
            }
            if keep.meta.series_index.is_none() {
                keep.meta.series_index = other.meta.series_index;
            }
            if keep.meta.year.is_none() {
                keep.meta.year = other.meta.year;
            }
            if keep.meta.publisher.is_none() {
                keep.meta.publisher = other.meta.publisher.clone();
            }
            if keep.meta.language.is_none() {
                keep.meta.language = other.meta.language.clone();
            }
            if keep.meta.isbn.is_none() {
                keep.meta.isbn = other.meta.isbn.clone();
            }
            if keep.meta.rating.is_none() {
                keep.meta.rating = other.meta.rating;
            }
            if keep.meta.pubdate.is_none() {
                keep.meta.pubdate = other.meta.pubdate.clone();
            }
            if keep.meta.comments.is_none() {
                keep.meta.comments = other.meta.comments.clone();
            }
            for (key, value) in &other.meta.identifiers {
                keep.meta
                    .identifiers
                    .entry(key.clone())
                    .or_insert_with(|| value.clone());
            }
            for tag in &other.meta.tags {
                if !keep.meta.tags.iter().any(|t| t == tag) {
                    keep.meta.tags.push(tag.clone());
                }
            }

            if other_dir.is_dir() {
                self.move_to_trash(&other_dir, id, "merged")?;
            }
            self.index.delete_book(id)?;
        }
        keep.formats.sort_by(|a, b| a.ext.cmp(&b.ext));

        write_sidecar(&keep_dir, &keep.meta, &keep.added_at)?;
        self.index.upsert_book(&keep)?;
        Ok(keep)
    }

    /// Move a directory into the hidden library trash and write `<entry>.json`.
    fn move_to_trash(&self, dir: &Path, id: &str, reason: &str) -> Result<String> {
        let trash = self.root.join(META_DIR).join("trash");
        fs::create_dir_all(&trash)?;
        let stamp = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let mut name = format!("{id}-{stamp}");
        let mut n = 2;
        while trash.join(&name).exists() {
            name = format!("{id}-{stamp}-{n}");
            n += 1;
        }
        fs::rename(dir, trash.join(&name))?;
        let manifest = TrashManifest {
            book_id: id.to_string(),
            trashed_at: stamp as i64,
            reason: reason.to_string(),
        };
        if let Ok(json) = serde_json::to_string(&manifest) {
            let _ = fs::write(trash.join(format!("{name}.json")), json);
        }
        Ok(name)
    }

    /// Move a book's folder into the hidden library trash and drop its index row.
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
            self.move_to_trash(&dir, &book.id, "removed")?;
        }
        self.index.delete_book(id)?;
        Ok(())
    }

    /// Folders currently in the library trash, newest first.
    pub fn list_trash(&self) -> Result<Vec<TrashEntry>> {
        let trash = self.root.join(META_DIR).join("trash");
        let Ok(entries) = fs::read_dir(&trash) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name.ends_with(".json") || !util::is_safe_component(&name) {
                continue;
            }
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if !file_type.is_dir() {
                continue;
            }
            let dir = entry.path();
            let manifest: Option<TrashManifest> =
                fs::read_to_string(trash.join(format!("{name}.json")))
                    .ok()
                    .and_then(|t| serde_json::from_str(&t).ok());
            let (parsed_id, parsed_stamp) = parse_trash_entry(&name);
            let book_id = manifest
                .as_ref()
                .map(|m| m.book_id.clone())
                .unwrap_or(parsed_id);
            let sidecar: Option<Sidecar> = fs::read_to_string(dir.join(SIDECAR_FILE))
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok());
            let title = sidecar
                .as_ref()
                .map(|s| s.meta.title.clone())
                .filter(|t| !t.trim().is_empty())
                .unwrap_or_else(|| book_id.clone());
            let author = sidecar
                .as_ref()
                .map(|s| s.meta.author.clone())
                .unwrap_or_else(|| "Unknown author".to_string());
            let mut formats: Vec<String> = Vec::new();
            let mut bytes = 0u64;
            if let Ok(files) = fs::read_dir(&dir) {
                for file in files.flatten() {
                    if let Ok(meta) = file.metadata() {
                        if meta.is_file() {
                            bytes += meta.len();
                        }
                    }
                    let fname = file.file_name().to_string_lossy().to_lowercase();
                    if fname == SIDECAR_FILE || util::is_cover_filename(&fname) {
                        continue;
                    }
                    if let Some((_, ext)) = fname.rsplit_once('.') {
                        if is_book_format(ext) && !formats.iter().any(|e| e == ext) {
                            formats.push(ext.to_string());
                        }
                    }
                }
            }
            formats.sort();
            let folder_stamp = fs::metadata(&dir)
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64);
            let trashed_at = manifest
                .as_ref()
                .map(|m| m.trashed_at)
                .or(parsed_stamp)
                .or(folder_stamp)
                .unwrap_or(0);
            out.push(TrashEntry {
                entry: name,
                book_id,
                title,
                author,
                formats,
                bytes,
                trashed_at,
                reason: manifest
                    .as_ref()
                    .map(|m| m.reason.clone())
                    .unwrap_or_else(|| "removed".to_string()),
            });
        }
        out.sort_by(|a, b| {
            b.trashed_at
                .cmp(&a.trashed_at)
                .then_with(|| a.entry.cmp(&b.entry))
        });
        Ok(out)
    }

    /// Move one trashed folder back into the library and re-index it.
    pub fn restore_trash(&mut self, entry: &str) -> Result<Book> {
        if !util::is_safe_component(entry) {
            return Err(CoreError::InvalidLibrary("unsafe trash entry".to_string()));
        }
        let trash = self.root.join(META_DIR).join("trash");
        let src = trash.join(entry);
        let meta = fs::symlink_metadata(&src)
            .map_err(|_| CoreError::NotFound(src.to_string_lossy().into_owned()))?;
        if !meta.is_dir() {
            return Err(CoreError::InvalidLibrary(
                "trash entry is not a folder".to_string(),
            ));
        }
        let manifest: Option<TrashManifest> =
            fs::read_to_string(trash.join(format!("{entry}.json")))
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok());
        let (parsed_id, _) = parse_trash_entry(entry);
        let base_id = manifest
            .map(|m| m.book_id)
            .filter(|id| util::is_safe_component(id) && !id.is_empty())
            .unwrap_or(parsed_id);
        let mut dest_id = base_id.clone();
        let mut n = 2;
        while self.root.join(&dest_id).exists() {
            dest_id = format!("{base_id}-r{n}");
            n += 1;
        }
        let dest = self.root.join(&dest_id);
        fs::rename(&src, &dest)?;
        let Some(book) = self.load_book_dir(&dest, &dest_id)? else {
            let _ = fs::rename(&dest, &src);
            return Err(CoreError::InvalidLibrary(
                "trashed folder has no book files".to_string(),
            ));
        };
        self.index.upsert_book(&book)?;
        let _ = fs::remove_file(trash.join(format!("{entry}.json")));
        Ok(book)
    }

    /// Permanently delete the contents of the trash; returns how many folders went.
    pub fn empty_trash(&self) -> Result<usize> {
        let trash = self.root.join(META_DIR).join("trash");
        let Ok(entries) = fs::read_dir(&trash) else {
            return Ok(0);
        };
        let mut removed = 0usize;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || !util::is_safe_component(&name) {
                continue;
            }
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_dir() {
                if fs::remove_dir_all(entry.path()).is_ok() {
                    removed += 1;
                }
            } else if file_type.is_file() && name.ends_with(".json") {
                let _ = fs::remove_file(entry.path());
            }
        }
        Ok(removed)
    }

    /// A cached small JPEG thumbnail of the book's cover as a `data:` URL.
    pub fn cover_thumb_url(&self, id: &str) -> Result<Option<String>> {
        let Some(book) = self.index.get_book(id)? else {
            return Ok(None);
        };
        let Some(cover) = book.meta.cover.clone() else {
            return Ok(None);
        };
        let path = match self.checked_file_path(&book.id, &cover) {
            Ok(path) => path,
            Err(CoreError::NotFound(_)) | Err(CoreError::InvalidLibrary(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        let thumbs = self.root.join(META_DIR).join("thumbs");
        Ok(crate::covers::thumb_data_url(
            &thumbs,
            &book.id,
            &path,
            crate::covers::THUMB_MAX_EDGE,
        ))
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
        if !self.root.is_dir() {
            self.index.replace_all(&[])?;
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
                books.push(book);
            }
        }
        self.index.replace_all(&books)?;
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
                Ok(mut sc) => {
                    sc.meta.fold_legacy_tag();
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
            if fname == SIDECAR_FILE || fname.starts_with('.') || !util::is_safe_component(&fname) {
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
    let mut clean_meta = meta.clone();
    clean_meta.legacy_tag = None;
    let sidecar = Sidecar {
        meta: clean_meta,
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

fn is_book_format(ext: &str) -> bool {
    matches!(ext, "epub" | "pdf" | "docx" | "txt" | "mobi" | "azw3")
}

/// Recover the original book id (and timestamp when present) from a trash folder name
/// shaped `<id>-<stamp>` or `<id>-<stamp>-<n>`.
fn parse_trash_entry(name: &str) -> (String, Option<i64>) {
    let mut base = name;
    let mut stamp: Option<i64> = None;
    if let Some((left, right)) = base.rsplit_once('-') {
        let digits = !right.is_empty() && right.chars().all(|c| c.is_ascii_digit());
        if digits && right.len() <= 2 {
            if let Some((left2, right2)) = left.rsplit_once('-') {
                let stamp_digits = right2.len() >= 9 && right2.chars().all(|c| c.is_ascii_digit());
                if stamp_digits {
                    stamp = right2.parse::<u64>().ok().map(|v| v as i64);
                    base = left2;
                }
            }
        } else if digits && right.len() >= 9 {
            stamp = right.parse::<u64>().ok().map(|v| v as i64);
            base = left;
        }
    }
    let id = if base.is_empty() {
        name.to_string()
    } else {
        base.to_string()
    };
    (id, stamp)
}
