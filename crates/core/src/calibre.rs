//! Import from an existing calibre library folder (`Author/Title (id)/metadata.opf`).

use crate::error::{CoreError, Result};
use crate::metadata;
use crate::types::{BookMeta, CoverImage};
use crate::util;
use quick_xml::events::Event;
use quick_xml::Reader;
use rusqlite::{Connection, OpenFlags};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Extensions treated as book files inside a calibre book folder.
const BOOK_EXTS: [&str; 11] = [
    "epub", "pdf", "docx", "txt", "mobi", "azw3", "azw", "kfx", "prc", "rtf", "lit",
];

/// One book found in a calibre library folder.
#[derive(Debug, Clone)]
pub struct CalibreEntry {
    pub meta: BookMeta,
    pub cover: Option<CoverImage>,
    pub files: Vec<PathBuf>,
}

/// Outcome of a calibre library import.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CalibreImportResult {
    pub imported: usize,
    pub skipped: usize,
}

/// Scan a calibre library folder and return one entry per book folder.
///
/// Author folders are walked up to three levels; a folder counts as a book when it
/// holds at least one book file. Hidden folders, hidden files, and `.calibre-lite`
/// are skipped. Loose book files at the library root are ignored so one stray
/// download cannot hide the rest of the library.
pub fn scan(root: &Path) -> Result<Vec<CalibreEntry>> {
    if !root.is_dir() {
        return Err(CoreError::not_found(root));
    }
    // When calibre's database is present it is the source of truth: it tells us
    // which books are active and carries the full metadata (all authors, tags,
    // series, identifiers, ...). Folders left behind by deleted records are skipped.
    let mut entries = if root.join("metadata.db").is_file() {
        match scan_db(root) {
            Ok(list) if !list.is_empty() => list,
            _ => scan_folders(root)?,
        }
    } else {
        scan_folders(root)?
    };
    entries.sort_by(|a, b| {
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
    Ok(entries)
}

fn scan_folders(root: &Path) -> Result<Vec<CalibreEntry>> {
    let mut entries = Vec::new();
    walk(root, 3, true, &mut entries)?;
    Ok(entries)
}

fn db_strings(conn: &Connection, sql: &str, id: i64) -> Vec<String> {
    let Ok(mut stmt) = conn.prepare(sql) else {
        return Vec::new();
    };
    let Ok(rows) = stmt.query_map([id], |r| r.get::<_, String>(0)) else {
        return Vec::new();
    };
    rows.filter_map(|r| r.ok()).collect()
}

/// Walk `metadata.db` (read-only) and build one entry per active book row, using
/// calibre's canonical metadata and the format files in the book's folder.
fn scan_db(root: &Path) -> Result<Vec<CalibreEntry>> {
    let db_path = root.join("metadata.db");
    let db_err = |e: rusqlite::Error| {
        CoreError::Metadata(format!("could not read calibre metadata.db: {e}"))
    };
    let conn =
        Connection::open_with_flags(&db_path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(db_err)?;
    let _ = conn.busy_timeout(Duration::from_secs(3));

    struct DbBookRow {
        id: i64,
        title: String,
        path: String,
        series_index: Option<f64>,
        pubdate: Option<String>,
    }
    let book_rows: Vec<DbBookRow> = {
        let mut stmt = conn
            .prepare("SELECT id, title, path, series_index, pubdate FROM books ORDER BY id")
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(DbBookRow {
                    id: r.get::<_, i64>(0)?,
                    title: r.get::<_, String>(1).unwrap_or_default(),
                    path: r.get::<_, String>(2).unwrap_or_default(),
                    series_index: r.get::<_, Option<f64>>(3).unwrap_or(None),
                    pubdate: r.get::<_, Option<String>>(4).unwrap_or(None),
                })
            })
            .map_err(db_err)?;
        rows.filter_map(|r| r.ok()).collect()
    };

    let mut entries = Vec::new();
    for book_row in book_rows {
        let id = book_row.id;
        let raw_title = book_row.title;
        let rel_path = book_row.path;
        let raw_series_index = book_row.series_index;
        let raw_pubdate = book_row.pubdate;
        let dir = root.join(&rel_path);
        if !dir.is_dir() {
            continue;
        }
        let book_files = book_files_in(&dir)?;
        if book_files.is_empty() {
            continue;
        }
        let authors: Vec<String> = db_strings(
            &conn,
            "SELECT a.name FROM authors a JOIN books_authors_link l ON l.author=a.id WHERE l.book=? ORDER BY l.id",
            id,
        )
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
        let mut title = raw_title.trim().to_string();
        if title.is_empty() {
            title = util::title_from_filename(&book_files[0]);
        }
        let author = if authors.is_empty() {
            "Unknown author".to_string()
        } else {
            authors.join(" & ")
        };
        title = strip_author_from_title(title, &authors);
        let mut meta = BookMeta::new(title, author);

        // Series + index.
        let series: Option<String> = db_strings(
            &conn,
            "SELECT s.name FROM series s JOIN books_series_link l ON l.series=s.id WHERE l.book=? LIMIT 1",
            id,
        )
        .into_iter()
        .find(|s| !s.trim().is_empty());
        if let Some(series) = series {
            meta.series = Some(series.trim().to_string());
            if let Some(idx) = raw_series_index {
                if idx.is_finite() && idx >= 0.0 {
                    meta.series_index = Some(idx as f32);
                }
            }
        }

        // Tags.
        let tags: Vec<String> = db_strings(
            &conn,
            "SELECT t.name FROM tags t JOIN books_tags_link l ON l.tag=t.id WHERE l.book=? ORDER BY l.id",
            id,
        );
        meta.tags = util::clean_tags(tags);

        // Publisher, language, rating.
        let publisher: Option<String> = db_strings(
            &conn,
            "SELECT p.name FROM publishers p JOIN books_publishers_link l ON l.publisher=p.id WHERE l.book=? LIMIT 1",
            id,
        )
        .into_iter()
        .find(|s| !s.trim().is_empty());
        meta.publisher = publisher.map(|p| p.trim().to_string());
        let language: Option<String> = db_strings(
            &conn,
            "SELECT lg.lang_code FROM languages lg JOIN books_languages_link x ON x.lang_code=lg.id WHERE x.book=? ORDER BY x.item_order LIMIT 1",
            id,
        )
        .into_iter()
        .find(|s| !s.trim().is_empty());
        meta.language = language.map(|l| l.trim().to_string());
        meta.rating = conn
            .query_row(
                "SELECT r.rating FROM ratings r JOIN books_ratings_link l ON l.rating=r.id WHERE l.book=? LIMIT 1",
                [id],
                |r| r.get::<_, i64>(0),
            )
            .ok()
            .filter(|v| *v > 0)
            .map(|v| ((v as f32) / 2.0).clamp(0.0, 5.0));

        // Dates.
        if let Some(raw) = raw_pubdate.as_deref() {
            meta.year = util::year_from_date(raw);
            meta.pubdate = util::date_string(raw);
        }

        // Comments (HTML stripped).
        let comment: Option<String> = conn
            .query_row(
                "SELECT text FROM comments WHERE book=? LIMIT 1",
                [id],
                |r| r.get::<_, String>(0),
            )
            .ok();
        meta.comments = comment
            .as_deref()
            .map(util::strip_html)
            .filter(|c| !c.is_empty());

        // Identifiers.
        let mut id_map: BTreeMap<String, String> = BTreeMap::new();
        if let Ok(mut stmt) = conn.prepare("SELECT type, val FROM identifiers WHERE book=?") {
            if let Ok(rows) = stmt.query_map([id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            }) {
                for (raw_type, raw_val) in rows.filter_map(|r| r.ok()) {
                    let typ = raw_type.trim().to_ascii_lowercase();
                    let val = raw_val.trim();
                    if val.is_empty() {
                        continue;
                    }
                    if typ == "isbn" {
                        if let Some(isbn) = util::clean_isbn(val) {
                            id_map.entry("isbn".to_string()).or_insert(isbn);
                        }
                        continue;
                    }
                    let key = match typ.as_str() {
                        "asin" => "amazon",
                        "olid" => "openlibrary",
                        "googlebooks" => "google",
                        other => other,
                    };
                    if !key.is_empty()
                        && key
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                    {
                        id_map
                            .entry(key.to_string())
                            .or_insert_with(|| val.to_string());
                    }
                }
            }
        }
        meta.isbn = id_map.get("isbn").cloned();
        meta.identifiers = id_map;

        let cover = find_cover(&dir);
        meta.cover = None;
        entries.push(CalibreEntry {
            meta,
            cover,
            files: book_files,
        });
    }
    Ok(entries)
}

fn book_files_in(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let hidden = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with('.'));
        if hidden || !path.is_file() {
            continue;
        }
        if BOOK_EXTS.contains(&util::ext_of(&path).as_str()) {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

/// Cheap check: does `root` hold at least one book folder? Reads no metadata or covers.
pub fn contains_books(root: &Path) -> Result<bool> {
    if !root.is_dir() {
        return Err(CoreError::not_found(root));
    }
    contains_in(root, 3, true)
}

fn contains_in(dir: &Path, depth: u8, is_root: bool) -> Result<bool> {
    if depth == 0 {
        return Ok(false);
    }
    let mut subdirs: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let hidden = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with('.'));
        if hidden {
            continue;
        }
        if path.is_dir() {
            subdirs.push(path);
        } else if path.is_file() && !is_root && BOOK_EXTS.contains(&util::ext_of(&path).as_str()) {
            return Ok(true);
        }
    }
    for sub in subdirs {
        if contains_in(&sub, depth - 1, false)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn walk(dir: &Path, depth: u8, is_root: bool, out: &mut Vec<CalibreEntry>) -> Result<()> {
    if depth == 0 {
        return Ok(());
    }
    let mut files: Vec<PathBuf> = Vec::new();
    let mut subdirs: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let hidden = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with('.'));
        if hidden {
            continue;
        }
        if path.is_dir() {
            subdirs.push(path);
        } else if path.is_file() {
            files.push(path);
        }
    }

    let book_files: Vec<PathBuf> = files
        .iter()
        .filter(|p| BOOK_EXTS.contains(&util::ext_of(p).as_str()))
        .cloned()
        .collect();

    if !is_root && !book_files.is_empty() {
        if let Ok(entry) = build_entry(dir, &book_files) {
            out.push(entry);
        }
        return Ok(()); // a book folder: do not descend into it
    }
    for sub in subdirs {
        walk(&sub, depth - 1, false, out)?;
    }
    Ok(())
}

fn build_entry(dir: &Path, book_files: &[PathBuf]) -> Result<CalibreEntry> {
    let opf_path = dir.join("metadata.opf");
    let mut meta = fs::read_to_string(&opf_path)
        .ok()
        .and_then(|xml| parse_calibre_opf(&xml));

    let first = &book_files[0];
    // Fall back to metadata embedded in the first book file, then to the file name.
    if meta.is_none() {
        let mut extracted =
            metadata::extract(first).unwrap_or_else(|_| metadata::from_filename(first));
        // Bare calibre files follow "Title - Author.ext"; recover the split when
        // embedded metadata did not supply an author instead of keeping both in the title.
        if extracted.meta.author.trim().is_empty() || extracted.meta.author == "Unknown author" {
            if let Some((title, author)) = split_title_author(first) {
                if extracted.meta.title.trim().is_empty()
                    || extracted.meta.title == util::title_from_filename(first)
                {
                    extracted.meta.title = title;
                }
                extracted.meta.author = author;
            }
        }
        meta = Some(extracted.meta);
    }
    let mut meta = meta.unwrap_or_else(|| metadata::from_filename(first).meta);
    if meta.title.trim().is_empty() {
        meta.title = util::title_from_filename(first);
    }
    if meta.author.trim().is_empty() || meta.author == "Unknown author" {
        if let Some((title, author)) = split_title_author(first) {
            if meta.title == util::title_from_filename(first) || meta.title.contains(" - ") {
                meta.title = title;
            }
            meta.author = author;
        } else if meta.author.trim().is_empty() {
            meta.author = "Unknown author".to_string();
        }
    }
    meta.cover = None;
    let cover = find_cover(dir);
    Ok(CalibreEntry {
        meta,
        cover,
        files: book_files.to_vec(),
    })
}

/// Recover `Title - Author` from a bare calibre book filename when no metadata
/// file/embedded author exists. Rejects subtitle-shaped right sides such as
/// "Updated and Expanded" by requiring name-like words.
fn split_title_author(path: &Path) -> Option<(String, String)> {
    let stem = path.file_stem()?.to_string_lossy();
    let (title, author) = stem.rsplit_once(" - ")?;
    let title = title.trim();
    let author = author.trim();
    if title.is_empty() || author.is_empty() || author.chars().count() > 80 {
        return None;
    }
    let words: Vec<&str> = author.split_whitespace().collect();
    if words.is_empty() || words.len() > 6 || author.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    const SUBTITLE_JOINERS: [&str; 10] = [
        "and", "or", "the", "of", "for", "with", "a", "an", "to", "in",
    ];
    if words
        .iter()
        .any(|w| SUBTITLE_JOINERS.contains(&w.to_lowercase().as_str()))
    {
        return None;
    }
    Some((title.to_string(), author.to_string()))
}

/// Locate calibre's cover image beside metadata.opf.
fn find_cover(dir: &Path) -> Option<CoverImage> {
    for name in [
        "cover.jpg",
        "cover.jpeg",
        "cover.png",
        "cover.gif",
        "cover.webp",
    ] {
        let p = dir.join(name);
        if p.is_file() {
            if let Ok(bytes) = fs::read(&p) {
                if !bytes.is_empty() && bytes.len() <= 20 * 1024 * 1024 {
                    if let Some(ext) = util::image_ext(&bytes) {
                        return Some(CoverImage {
                            ext: ext.to_string(),
                            data: bytes,
                        });
                    }
                }
            }
        }
    }
    None
}

/// Parse a calibre `metadata.opf`: title, author, series + index, all subjects as tags,
/// publisher, language, date year and identifiers (ISBN).
pub fn parse_calibre_opf(xml: &str) -> Option<BookMeta> {
    let mut reader = Reader::from_str(xml);
    let mut title: Option<String> = None;
    let mut authors: Vec<String> = Vec::new();
    let mut publisher: Option<String> = None;
    let mut language: Option<String> = None;
    let mut date: Option<String> = None;
    let mut subjects: Vec<String> = Vec::new();
    let mut identifiers: Vec<String> = Vec::new();
    let mut description: Option<String> = None;
    let mut rating: Option<f32> = None;
    let mut series: Option<String> = None;
    let mut series_index: Option<f32> = None;
    let mut current: Option<&'static str> = None;
    let mut text_buf = String::new();
    let mut current_scheme: Option<String> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match local_name(e.name().as_ref()) {
                "title" => {
                    current = Some("title");
                    text_buf.clear();
                }
                "creator" => {
                    current = Some("creator");
                    text_buf.clear();
                }
                "publisher" => {
                    current = Some("publisher");
                    text_buf.clear();
                }
                "language" => {
                    current = Some("language");
                    text_buf.clear();
                }
                "date" => {
                    current = Some("date");
                    text_buf.clear();
                }
                "subject" => {
                    current = Some("subject");
                    text_buf.clear();
                }
                "identifier" => {
                    current = Some("identifier");
                    text_buf.clear();
                    current_scheme = e.attributes().flatten().find_map(|attr| {
                        let key = attr.key.as_ref().to_ascii_lowercase();
                        if key.ends_with("scheme") {
                            attr.normalized_value(quick_xml::XmlVersion::Explicit1_0)
                                .ok()
                                .map(|v| v.trim().to_ascii_lowercase())
                        } else {
                            None
                        }
                    });
                }
                "description" => {
                    current = Some("description");
                    text_buf.clear();
                }
                "meta" => read_meta_attrs(&e, &mut series, &mut series_index, &mut rating),
                _ => {}
            },
            Ok(Event::Empty(e)) => {
                if local_name(e.name().as_ref()) == "meta" {
                    read_meta_attrs(&e, &mut series, &mut series_index, &mut rating);
                }
            }
            Ok(Event::Text(t)) => {
                if current.is_some() {
                    text_buf.push_str(&t.xml10_content());
                }
            }
            Ok(Event::GeneralRef(e)) => {
                if current.is_some() {
                    match e.resolve_char_ref() {
                        Ok(Some(ch)) => text_buf.push(ch),
                        _ => text_buf.push_str(&util::xml_entity(&e)),
                    }
                }
            }
            Ok(Event::End(e)) => {
                let qname = e.name().as_ref().to_string();
                let local = local_name(&qname);
                if current.is_some()
                    && matches!(
                        local,
                        "title"
                            | "creator"
                            | "publisher"
                            | "language"
                            | "date"
                            | "subject"
                            | "identifier"
                            | "description"
                    )
                {
                    let which = current.take();
                    let trimmed = text_buf.trim().to_string();
                    if !trimmed.is_empty() {
                        match which {
                            Some("title") if title.is_none() => title = Some(trimmed),
                            Some("creator") => {
                                if !authors.iter().any(|a| a == &trimmed) {
                                    authors.push(trimmed);
                                }
                            }
                            Some("publisher") if publisher.is_none() => publisher = Some(trimmed),
                            Some("language") if language.is_none() => language = Some(trimmed),
                            Some("date") if date.is_none() => date = Some(trimmed),
                            Some("subject") => subjects.push(trimmed),
                            Some("identifier") => {
                                let value = match current_scheme.take() {
                                    Some(scheme) if !trimmed.contains(':') => {
                                        format!("{scheme}:{trimmed}")
                                    }
                                    _ => trimmed,
                                };
                                identifiers.push(value);
                            }
                            Some("description") if description.is_none() => {
                                description = Some(trimmed)
                            }
                            _ => {}
                        }
                    }
                    text_buf.clear();
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }

    let title = strip_author_from_title(title?, &authors);
    let id_map = util::collect_identifiers(&identifiers);
    let isbn = id_map
        .get("isbn")
        .cloned()
        .or_else(|| identifiers.iter().find_map(|i| util::clean_isbn(i)));
    Some(BookMeta {
        title,
        author: if authors.is_empty() {
            "Unknown author".to_string()
        } else {
            authors.join(" & ")
        },
        series,
        series_index,
        tags: util::clean_tags(subjects),
        year: date.as_deref().and_then(util::year_from_date),
        publisher,
        language,
        isbn,
        rating,
        pubdate: date.as_deref().and_then(util::date_string),
        comments: description
            .as_deref()
            .map(util::strip_html)
            .filter(|c| !c.is_empty()),
        identifiers: id_map,
        legacy_tag: None,
        cover: None,
    })
}

fn read_meta_attrs(
    e: &quick_xml::events::BytesStart,
    series: &mut Option<String>,
    series_index: &mut Option<f32>,
    rating: &mut Option<f32>,
) {
    let mut name: Option<String> = None;
    let mut content: Option<String> = None;
    for attr in e.attributes().flatten() {
        let value = attr
            .normalized_value(quick_xml::XmlVersion::Explicit1_0)
            .ok()
            .map(|v| v.into_owned());
        match local_name(attr.key.as_ref()) {
            "name" => name = value,
            "content" => content = value,
            _ => {}
        }
    }
    match name.as_deref() {
        Some("calibre:series") if series.is_none() => {
            if let Some(c) = content {
                let trimmed = c.trim().to_string();
                if !trimmed.is_empty() {
                    *series = Some(trimmed);
                }
            }
        }
        Some("calibre:series_index") if series_index.is_none() => {
            if let Some(c) = content {
                if let Ok(v) = c.trim().parse::<f32>() {
                    if v.is_finite() && v >= 0.0 {
                        *series_index = Some(v);
                    }
                }
            }
        }
        Some("calibre:rating") if rating.is_none() => {
            if let Some(c) = content {
                if let Ok(v) = c.trim().parse::<f32>() {
                    *rating = Some((v / 2.0).clamp(0.0, 5.0));
                }
            }
        }
        _ => {}
    }
}

/// Some calibre records were imported with "Title - Author" saved as the title.
/// Strip a trailing " - Author" only when it matches one of the book's authors.
fn strip_author_from_title(title: String, authors: &[String]) -> String {
    for author in authors {
        if let Some(prefix) = title.strip_suffix(&format!(" - {author}")) {
            let trimmed = prefix.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    title
}

fn local_name(qname: &str) -> &str {
    match qname.rsplit_once(':') {
        Some((_, local)) => local,
        None => qname,
    }
}
