//! Import from an existing calibre library folder (`Author/Title (id)/metadata.opf`).

use crate::error::{CoreError, Result};
use crate::metadata;
use crate::types::{BookMeta, CoverImage};
use crate::util;
use quick_xml::events::Event;
use quick_xml::Reader;
use std::fs;
use std::path::{Path, PathBuf};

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
    let mut entries = Vec::new();
    walk(root, 3, true, &mut entries)?;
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

    // Fall back to metadata embedded in the first book file, then to the file name.
    let first = &book_files[0];
    if meta.is_none() {
        let extracted = metadata::extract(first).unwrap_or_else(|_| metadata::from_filename(first));
        meta = Some(extracted.meta);
    }
    let mut meta = meta.unwrap_or_else(|| metadata::from_filename(first).meta);
    if meta.title.trim().is_empty() {
        meta.title = util::title_from_filename(first);
    }
    if meta.author.trim().is_empty() {
        meta.author = "Unknown author".to_string();
    }
    meta.cover = None;

    // calibre stores covers as cover.jpg (sometimes cover.png) beside metadata.opf.
    let mut cover = None;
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
                        cover = Some(CoverImage {
                            ext: ext.to_string(),
                            data: bytes,
                        });
                        break;
                    }
                }
            }
        }
    }
    Ok(CalibreEntry {
        meta,
        cover,
        files: book_files.to_vec(),
    })
}

/// Parse a calibre `metadata.opf`: title, author, series + index, all subjects as tags,
/// publisher, language, date year and identifiers (ISBN).
pub fn parse_calibre_opf(xml: &str) -> Option<BookMeta> {
    let mut reader = Reader::from_str(xml);
    let mut title: Option<String> = None;
    let mut author: Option<String> = None;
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
                            Some("creator") if author.is_none() => author = Some(trimmed),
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

    let title = title?;
    let id_map = util::collect_identifiers(&identifiers);
    let isbn = id_map
        .get("isbn")
        .cloned()
        .or_else(|| identifiers.iter().find_map(|i| util::clean_isbn(i)));
    Some(BookMeta {
        title,
        author: author.unwrap_or_else(|| "Unknown author".to_string()),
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

fn local_name(qname: &str) -> &str {
    match qname.rsplit_once(':') {
        Some((_, local)) => local,
        None => qname,
    }
}
