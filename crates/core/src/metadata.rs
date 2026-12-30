//! Metadata and cover extraction for EPUB, PDF, DOCX and TXT files.

use crate::error::{CoreError, Result};
use crate::types::{BookMeta, CoverImage, Extracted};
use crate::util;
use quick_xml::events::Event;
use quick_xml::Reader;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;
use zip::ZipArchive;

/// Refuse books larger than this (protects against pathological inputs).
const MAX_INPUT_BYTES: u64 = 512 * 1024 * 1024;
/// Cap for XML entries read out of a zip (container, OPF, DOCX properties).
const MAX_XML_BYTES: u64 = 4 * 1024 * 1024;
/// Cap for a cover image read out of an EPUB.
const MAX_COVER_BYTES: u64 = 20 * 1024 * 1024;

/// Extract metadata from a book file. Unknown extensions fall back to the file name.
pub fn extract(path: &Path) -> Result<Extracted> {
    if !path.is_file() {
        return Err(CoreError::not_found(path));
    }
    let size = std::fs::metadata(path)?.len();
    if size > MAX_INPUT_BYTES {
        return Err(CoreError::metadata_at(path, "file is too large to inspect"));
    }
    let ext = util::ext_of(path);
    match ext.as_str() {
        "epub" => extract_epub(path),
        "pdf" => extract_pdf(path),
        "docx" => extract_docx(path),
        "txt" => Ok(from_filename(path)),
        _ => Ok(from_filename(path)),
    }
}

/// Metadata derived only from the file name.
pub fn from_filename(path: &Path) -> Extracted {
    Extracted {
        meta: BookMeta::new(util::title_from_filename(path), "Unknown author"),
        cover: None,
    }
}

fn open_zip(path: &Path) -> Result<ZipArchive<File>> {
    let file = File::open(path).map_err(|e| CoreError::metadata_at(path, e))?;
    ZipArchive::new(file)
        .map_err(|e| CoreError::metadata_at(path, format!("not a valid archive: {e}")))
}

fn read_zip_entry<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
    path: &Path,
) -> Result<Option<String>> {
    match archive.by_name(name) {
        Ok(entry) => {
            let mut raw = Vec::new();
            entry
                .take(MAX_XML_BYTES + 1)
                .read_to_end(&mut raw)
                .map_err(|e| CoreError::metadata_at(path, e))?;
            if raw.len() as u64 > MAX_XML_BYTES {
                return Err(CoreError::metadata_at(path, "archive entry is too large"));
            }
            let text = String::from_utf8_lossy(&raw).into_owned();
            Ok(Some(text))
        }
        Err(zip::result::ZipError::FileNotFound) => Ok(None),
        Err(e) => Err(CoreError::metadata_at(path, e)),
    }
}

fn apply_parsed_meta(meta: &mut BookMeta, parsed: &OpfInfo, include_keywords: bool) {
    meta.publisher = parsed.publisher.clone();
    meta.language = parsed.language.clone();
    meta.year = parsed.date.as_deref().and_then(util::year_from_date);
    if let Some(date) = parsed.date.as_deref().and_then(util::date_string) {
        meta.pubdate = Some(date);
    }
    let mut tags = parsed.subjects.clone();
    if include_keywords {
        tags.extend(parsed.keywords.iter().flat_map(|k| util::split_tags(k)));
    } else {
        tags.extend(parsed.keywords.clone());
    }
    meta.tags = util::clean_tags(tags);
    meta.rating = parsed.rating;
    meta.comments = parsed
        .description
        .as_deref()
        .map(util::strip_html)
        .filter(|c| !c.is_empty());
    let identifiers = util::collect_identifiers(&parsed.identifiers);
    if let Some(isbn) = identifiers.get("isbn") {
        meta.isbn = Some(isbn.clone());
    } else {
        meta.isbn = parsed.identifiers.iter().find_map(|i| util::clean_isbn(i));
    }
    meta.identifiers = identifiers;
    if let Some(isbn) = &meta.isbn {
        meta.identifiers
            .entry("isbn".to_string())
            .or_insert_with(|| isbn.clone());
    }
}

fn extract_epub(path: &Path) -> Result<Extracted> {
    let mut archive = open_zip(path)?;
    // A zip without a readable package document (for example a DRM-stripped file)
    // still imports with file-name metadata rather than failing the import.
    let Some(container) = read_zip_entry(&mut archive, "META-INF/container.xml", path)? else {
        return Ok(from_filename(path));
    };
    let Some(opf_path) = container_xml_opf_path(&container) else {
        return Ok(from_filename(path));
    };
    let Some(opf) = read_zip_entry(&mut archive, &opf_path, path)? else {
        return Ok(from_filename(path));
    };
    let parsed = parse_opf(&opf);
    let title = parsed
        .title
        .clone()
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| util::title_from_filename(path));
    let author = parsed
        .creator
        .clone()
        .filter(|a| !a.trim().is_empty())
        .unwrap_or_else(|| "Unknown author".to_string());

    // Resolve and read the cover image, when one is declared.
    let mut cover = None;
    if let Some(href) = parsed.cover_href.clone() {
        let cover_path = util::resolve_zip_href(&opf_path, &href);
        if let Ok(entry) = archive.by_name(&cover_path) {
            let mut data = Vec::new();
            let read = entry.take(MAX_COVER_BYTES + 1).read_to_end(&mut data);
            if read.is_ok() && data.len() as u64 <= MAX_COVER_BYTES && !data.is_empty() {
                let ext = cover_ext(&cover_path, &data);
                cover = Some(CoverImage { ext, data });
            }
        }
    }

    let mut meta = BookMeta::new(title, author);
    apply_parsed_meta(&mut meta, &parsed, false);
    Ok(Extracted { meta, cover })
}

fn cover_ext(path: &str, data: &[u8]) -> String {
    let by_ext = util::ext_of(Path::new(path));
    if matches!(by_ext.as_str(), "jpg" | "jpeg" | "png" | "gif" | "webp") {
        return if by_ext == "jpeg" {
            "jpg".to_string()
        } else {
            by_ext
        };
    }
    if data.starts_with(&[0xFF, 0xD8]) {
        "jpg".to_string()
    } else if data.starts_with(&[0x89, b'P', b'N', b'G']) {
        "png".to_string()
    } else {
        "img".to_string()
    }
}

/// Pull the first `full-path` attribute value out of container.xml.
fn container_xml_opf_path(xml: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml);
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                if local_name(e.name().as_ref()) == "rootfile" {
                    for attr in e.attributes().flatten() {
                        if local_name(attr.key.as_ref()) == "full-path" {
                            return attr_value(&attr);
                        }
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => return None,
            _ => {}
        }
    }
}

/// Unescape an attribute value to an owned string.
fn attr_value(attr: &quick_xml::events::attributes::Attribute) -> Option<String> {
    attr.normalized_value(quick_xml::XmlVersion::Explicit1_0)
        .ok()
        .map(|v| v.into_owned())
}

#[derive(Default, Debug, PartialEq)]
struct OpfInfo {
    title: Option<String>,
    creator: Option<String>,
    publisher: Option<String>,
    language: Option<String>,
    date: Option<String>,
    subjects: Vec<String>,
    keywords: Vec<String>,
    identifiers: Vec<String>,
    description: Option<String>,
    rating: Option<f32>,
    cover_href: Option<String>,
}

fn parse_opf(xml: &str) -> OpfInfo {
    let mut reader = Reader::from_str(xml);
    let mut info = OpfInfo::default();
    let mut cover_id: Option<String> = None;
    let mut rating: Option<f32> = None;
    let mut manifest: Vec<(String, String, String)> = Vec::new(); // (id, href, properties)
    let mut current: Option<&'static str> = None;
    let mut text_buf = String::new();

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
                "date" | "created" => {
                    current = Some("date");
                    text_buf.clear();
                }
                "subject" => {
                    current = Some("subject");
                    text_buf.clear();
                }
                "keywords" => {
                    current = Some("keywords");
                    text_buf.clear();
                }
                "identifier" => {
                    current = Some("identifier");
                    text_buf.clear();
                }
                "description" => {
                    current = Some("description");
                    text_buf.clear();
                }
                "meta" => handle_meta_attrs(&e, &mut cover_id, &mut rating),
                "item" => handle_item_attrs(&e, &mut manifest),
                _ => {}
            },
            Ok(Event::Empty(e)) => match local_name(e.name().as_ref()) {
                "meta" => handle_meta_attrs(&e, &mut cover_id, &mut rating),
                "item" => handle_item_attrs(&e, &mut manifest),
                _ => {}
            },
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
                            | "created"
                            | "subject"
                            | "keywords"
                            | "identifier"
                            | "description"
                    )
                {
                    let which = current.take();
                    let trimmed = text_buf.trim().to_string();
                    if !trimmed.is_empty() {
                        match which {
                            Some("title") if info.title.is_none() => info.title = Some(trimmed),
                            Some("creator") if info.creator.is_none() => {
                                info.creator = Some(trimmed)
                            }
                            Some("publisher") if info.publisher.is_none() => {
                                info.publisher = Some(trimmed)
                            }
                            Some("language") if info.language.is_none() => {
                                info.language = Some(trimmed)
                            }
                            Some("date") if info.date.is_none() => info.date = Some(trimmed),
                            Some("subject") => info.subjects.push(trimmed),
                            Some("keywords") => info.keywords.push(trimmed),
                            Some("identifier") => info.identifiers.push(trimmed),
                            Some("description") if info.description.is_none() => {
                                info.description = Some(trimmed)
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

    // Cover: explicit <meta name="cover" content="id">, else an item with properties="cover-image".
    if let Some(id) = cover_id {
        if let Some((_, href, _)) = manifest.iter().find(|(mid, _, _)| *mid == id) {
            info.cover_href = Some(href.clone());
        }
    }
    if info.cover_href.is_none() {
        if let Some((_, href, _)) = manifest
            .iter()
            .find(|(_, _, props)| props.split_whitespace().any(|p| p == "cover-image"))
        {
            info.cover_href = Some(href.clone());
        }
    }
    info.rating = rating;
    info
}

fn handle_meta_attrs(
    e: &quick_xml::events::BytesStart,
    cover_id: &mut Option<String>,
    rating: &mut Option<f32>,
) {
    let mut name_attr: Option<String> = None;
    let mut content_attr: Option<String> = None;
    for attr in e.attributes().flatten() {
        match local_name(attr.key.as_ref()) {
            "name" => name_attr = attr_value(&attr),
            "content" => content_attr = attr_value(&attr),
            _ => {}
        }
    }
    match name_attr.as_deref() {
        Some("cover") => *cover_id = content_attr,
        Some("calibre:rating") => {
            if let Some(value) = content_attr.and_then(|c| c.trim().parse::<f32>().ok()) {
                *rating = Some((value / 2.0).clamp(0.0, 5.0));
            }
        }
        _ => {}
    }
}

fn handle_item_attrs(
    e: &quick_xml::events::BytesStart,
    manifest: &mut Vec<(String, String, String)>,
) {
    let mut id = String::new();
    let mut href = String::new();
    let mut props = String::new();
    for attr in e.attributes().flatten() {
        let value = attr_value(&attr).unwrap_or_default();
        match local_name(attr.key.as_ref()) {
            "id" => id = value,
            "href" => href = value,
            "properties" => props = value,
            _ => {}
        }
    }
    manifest.push((id, href, props));
}

fn local_name(qname: &str) -> &str {
    match qname.rsplit_once(':') {
        Some((_, local)) => local,
        None => qname,
    }
}

fn extract_docx(path: &Path) -> Result<Extracted> {
    let mut archive = open_zip(path)?;
    let core = read_zip_entry(&mut archive, "docProps/core.xml", path)?;
    let Some(core) = core else {
        return Ok(from_filename(path));
    };
    let parsed = parse_opf(&core);
    let title = parsed
        .title
        .clone()
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| util::title_from_filename(path));
    let author = parsed
        .creator
        .clone()
        .filter(|a| !a.trim().is_empty())
        .unwrap_or_else(|| "Unknown author".to_string());
    let mut meta = BookMeta::new(title, author);
    apply_parsed_meta(&mut meta, &parsed, true);
    Ok(Extracted { meta, cover: None })
}

fn extract_pdf(path: &Path) -> Result<Extracted> {
    let doc = lopdf::Document::load(path).map_err(|e| CoreError::metadata_at(path, e))?;
    let mut title: Option<String> = None;
    let mut author: Option<String> = None;
    let mut subject: Option<String> = None;
    let mut keywords: Option<String> = None;
    let mut created: Option<String> = None;
    if let Ok(info_obj) = doc.trailer.get(b"Info") {
        let info_dict = match info_obj {
            lopdf::Object::Reference(id) => doc.get_object(*id).ok().and_then(|o| o.as_dict().ok()),
            other => other.as_dict().ok(),
        };
        if let Some(dict) = info_dict {
            if let Ok(t) = dict.get(b"Title") {
                title = pdf_text(t);
            }
            if let Ok(a) = dict.get(b"Author") {
                author = pdf_text(a);
            }
            if let Ok(s) = dict.get(b"Subject") {
                subject = pdf_text(s);
            }
            if let Ok(k) = dict.get(b"Keywords") {
                keywords = pdf_text(k);
            }
            if let Ok(c) = dict.get(b"CreationDate") {
                created = pdf_text(c);
            }
        }
    }
    let title = title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| util::title_from_filename(path));
    let author = author
        .filter(|a| !a.trim().is_empty())
        .unwrap_or_else(|| "Unknown author".to_string());
    let mut meta = BookMeta::new(title, author);
    let mut tags: Vec<String> = Vec::new();
    if let Some(s) = subject {
        tags.extend(util::split_tags(&s));
    }
    if let Some(k) = keywords {
        tags.extend(util::split_tags(&k));
    }
    meta.tags = util::clean_tags(tags);
    meta.year = created.as_deref().and_then(util::year_from_date);
    meta.pubdate = created.as_deref().and_then(util::date_string);
    Ok(Extracted { meta, cover: None })
}

fn pdf_text(obj: &lopdf::Object) -> Option<String> {
    let bytes = match obj {
        lopdf::Object::String(bytes, _) => bytes,
        _ => return None,
    };
    let text = if bytes.starts_with(&[0xFE, 0xFF]) {
        decode_utf16_be(&bytes[2..])
    } else if bytes.starts_with(&[0xFF, 0xFE]) {
        decode_utf16_le(&bytes[2..])
    } else {
        String::from_utf8_lossy(bytes)
            .trim_matches('\0')
            .to_string()
    };
    let trimmed = text.trim().trim_matches('\0').to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn decode_utf16_be(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_be_bytes(*c))
        .collect();
    String::from_utf16_lossy(&units)
}

fn decode_utf16_le(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    String::from_utf16_lossy(&units)
}
