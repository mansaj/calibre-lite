//! Minimal EPUB -> MOBI6 conversion (text + images; no CSS, no navigation TOC).
//!
//! The writer produces a standard PalmDB/MOBI container that Kindles and other MOBI
//! readers can open. Chapters are flattened from the EPUB spine into one HTML stream,
//! `<img>` references are rewritten to `recindex` image records, and the book title,
//! author and cover (when present) travel in EXTH records.

use crate::error::{CoreError, Result};
use crate::metadata;
use crate::util;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;
use zip::ZipArchive;

const RECORD_SIZE: usize = 4096;
const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MAX_XML_BYTES: u64 = 4 * 1024 * 1024;

const ALLOWED: [&str; 26] = [
    "p",
    "br",
    "div",
    "span",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "b",
    "i",
    "em",
    "strong",
    "u",
    "ul",
    "ol",
    "li",
    "blockquote",
    "pre",
    "hr",
    "table",
    "tr",
    "td",
    "th",
    "sup",
];

/// Convert an EPUB file into a MOBI6 file at `out_path`.
pub fn convert_epub_to_mobi(epub_path: &Path, out_path: &Path) -> Result<()> {
    let bytes = build_mobi_bytes(epub_path)?;
    std::fs::write(out_path, bytes)?;
    Ok(())
}

/// Build the MOBI bytes for an EPUB without touching the filesystem.
pub fn build_mobi_bytes(epub_path: &Path) -> Result<Vec<u8>> {
    let extracted = metadata::extract(epub_path)?;
    let title = if extracted.meta.title.trim().is_empty() {
        "Untitled".to_string()
    } else {
        extracted.meta.title.trim().to_string()
    };
    let author = extracted.meta.author.trim().to_string();

    let file = File::open(epub_path)?;
    let mut zip = ZipArchive::new(file)
        .map_err(|e| CoreError::Metadata(format!("not a readable EPUB archive: {e}")))?;

    let opf_path = find_opf_path(&mut zip)?;
    let opf_dir = dirname(&opf_path);
    let opf_xml = read_zip_text(&mut zip, &opf_path)?;
    let (spine, manifest) = parse_opf(&opf_xml);
    if spine.is_empty() {
        return Err(CoreError::Metadata("EPUB spine is empty".to_string()));
    }

    // Images: the cover (if any) becomes image record 0 so EXTH can point at it.
    let mut images: Vec<Vec<u8>> = Vec::new();
    let mut image_map: HashMap<String, usize> = HashMap::new();
    let mut cover_index: Option<u32> = None;
    if let Some(cover) = extracted.cover {
        if !cover.data.is_empty() && cover.data.len() <= MAX_IMAGE_BYTES {
            image_map.insert("__cover__".to_string(), 0);
            images.push(cover.data);
            cover_index = Some(0);
        }
    }

    let mut html = String::new();
    html.push_str(&format!(
        "<h1>{}</h1><p>{}</p><mbp:pagebreak/>",
        escape_html(&title),
        escape_html(&author)
    ));

    for idref in &spine {
        let Some(item) = manifest.get(idref) else {
            continue;
        };
        if item.media_type.contains("image") {
            continue;
        }
        let chapter_path = resolve_path(opf_dir, &item.href);
        let Ok(source) = read_zip_text(&mut zip, &chapter_path) else {
            continue;
        };
        let chapter_dir = dirname(&chapter_path);
        let fragment = sanitize_xhtml(&source, chapter_dir, &mut zip, &mut images, &mut image_map);
        if !fragment.trim().is_empty() {
            html.push_str(&fragment);
            html.push_str("<mbp:pagebreak/>");
        }
    }

    let text = html.into_bytes();
    let text_len = text.len() as u32;
    let text_records: Vec<Vec<u8>> = if text.is_empty() {
        vec![Vec::new()]
    } else {
        text.chunks(RECORD_SIZE).map(|c| c.to_vec()).collect()
    };
    let n_text = text_records.len();
    let first_image_index = (1 + n_text) as u32;

    let record0 = build_record0(
        &title,
        &author,
        text_len,
        n_text as u16,
        first_image_index,
        cover_index,
    );

    let mut records: Vec<Vec<u8>> = Vec::with_capacity(1 + n_text + images.len());
    records.push(record0);
    records.extend(text_records);
    records.extend(images);
    Ok(assemble_pdb(&title, &records))
}

/// Read container.xml to find the OPF package document path.
fn find_opf_path<R: Read + Seek>(zip: &mut ZipArchive<R>) -> Result<String> {
    let xml = read_zip_text(zip, "META-INF/container.xml")
        .map_err(|_| CoreError::Metadata("EPUB is missing META-INF/container.xml".to_string()))?;
    let mut reader = quick_xml::Reader::from_str(&xml);
    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Start(e)) | Ok(quick_xml::events::Event::Empty(e)) => {
                if local_name(e.name().as_ref()) == "rootfile" {
                    for attr in e.attributes().flatten() {
                        if local_name(attr.key.as_ref()) == "full-path" {
                            let value = attr
                                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                .ok()
                                .map(|v| v.into_owned());
                            if let Some(path) = value {
                                return Ok(path);
                            }
                        }
                    }
                }
            }
            Ok(quick_xml::events::Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    Err(CoreError::Metadata(
        "EPUB container.xml lists no rootfile".to_string(),
    ))
}

#[derive(Debug, Clone)]
struct ManifestItem {
    href: String,
    media_type: String,
}

/// Parse the OPF: spine order plus manifest map (id -> href, media type).
fn parse_opf(xml: &str) -> (Vec<String>, HashMap<String, ManifestItem>) {
    let mut spine = Vec::new();
    let mut manifest = HashMap::new();
    let mut reader = quick_xml::Reader::from_str(xml);
    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Start(e)) | Ok(quick_xml::events::Event::Empty(e)) => {
                match local_name(e.name().as_ref()) {
                    "item" => {
                        let mut id = None;
                        let mut href = None;
                        let mut media_type = String::new();
                        for attr in e.attributes().flatten() {
                            let value = attr
                                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                .ok()
                                .map(|v| v.into_owned())
                                .unwrap_or_default();
                            match local_name(attr.key.as_ref()) {
                                "id" => id = Some(value),
                                "href" => href = Some(value),
                                "media-type" => media_type = value,
                                _ => {}
                            }
                        }
                        if let (Some(id), Some(href)) = (id, href) {
                            manifest.insert(id, ManifestItem { href, media_type });
                        }
                    }
                    "itemref" => {
                        for attr in e.attributes().flatten() {
                            if local_name(attr.key.as_ref()) == "idref" {
                                if let Ok(value) =
                                    attr.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                {
                                    spine.push(value.into_owned());
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(quick_xml::events::Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    (spine, manifest)
}

fn read_zip_text<R: Read + Seek>(zip: &mut ZipArchive<R>, path: &str) -> Result<String> {
    let file = zip
        .by_name(path)
        .map_err(|_| CoreError::Metadata(format!("EPUB entry not found: {path}")))?;
    let mut buf = Vec::new();
    file.take(MAX_XML_BYTES + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > MAX_XML_BYTES {
        return Err(CoreError::Metadata(format!(
            "EPUB entry is too large: {path}"
        )));
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn read_zip_bytes<R: Read + Seek>(zip: &mut ZipArchive<R>, path: &str) -> Option<Vec<u8>> {
    let file = zip.by_name(path).ok()?;
    let mut buf = Vec::new();
    file.take(MAX_IMAGE_BYTES as u64 + 1)
        .read_to_end(&mut buf)
        .ok()?;
    if buf.is_empty() || buf.len() > MAX_IMAGE_BYTES {
        return None;
    }
    Some(buf)
}

fn dirname(path: &str) -> &str {
    match path.rsplit_once('/') {
        Some((dir, _)) => dir,
        None => "",
    }
}

fn resolve_path(base_dir: &str, href: &str) -> String {
    let href = href.split(['#', '?']).next().unwrap_or("");
    // OPF hrefs are URI-encoded; zip entries are not.
    let href = util::percent_decode(href);
    let href = href.as_str();
    let joined = if href.starts_with('/') || base_dir.is_empty() {
        href.trim_start_matches('/').to_string()
    } else {
        format!("{base_dir}/{href}")
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Flatten an XHTML chapter into MOBI-friendly HTML, rewriting images to recindex.
fn sanitize_xhtml<R: Read + Seek>(
    source: &str,
    chapter_dir: &str,
    zip: &mut ZipArchive<R>,
    images: &mut Vec<Vec<u8>>,
    image_map: &mut HashMap<String, usize>,
) -> String {
    let scrubbed = scrub_entities(source);
    let source = scrubbed.as_str();
    let has_body = source.to_ascii_lowercase().contains("<body");
    let mut in_body = !has_body;
    let mut skip_depth = 0usize;
    let mut out = String::new();
    let mut reader = quick_xml::Reader::from_str(source);
    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Start(e)) => {
                let name = local_name(e.name().as_ref()).to_ascii_lowercase();
                if !in_body {
                    if name == "body" {
                        in_body = true;
                    }
                    continue;
                }
                if skip_depth > 0 {
                    if matches!(name.as_str(), "script" | "style") {
                        skip_depth += 1;
                    }
                    continue;
                }
                if matches!(name.as_str(), "script" | "style" | "head" | "title") {
                    skip_depth += 1;
                    continue;
                }
                if name == "img" {
                    if let Some(tag) = img_tag(&e, chapter_dir, zip, images, image_map) {
                        out.push_str(&tag);
                    }
                } else if name == "a" {
                    out.push_str("<a>");
                } else if ALLOWED.contains(&name.as_str()) {
                    out.push_str(&format!("<{name}>"));
                }
            }
            Ok(quick_xml::events::Event::Empty(e)) => {
                if !in_body || skip_depth > 0 {
                    continue;
                }
                let name = local_name(e.name().as_ref()).to_ascii_lowercase();
                if name == "img" {
                    if let Some(tag) = img_tag(&e, chapter_dir, zip, images, image_map) {
                        out.push_str(&tag);
                    }
                } else if name == "br" {
                    out.push_str("<br/>");
                } else if name == "hr" {
                    out.push_str("<hr/>");
                }
            }
            Ok(quick_xml::events::Event::End(e)) => {
                let name = local_name(e.name().as_ref()).to_ascii_lowercase();
                if !in_body {
                    continue;
                }
                if skip_depth > 0 {
                    if matches!(name.as_str(), "script" | "style" | "head" | "title") {
                        skip_depth -= 1;
                    }
                    continue;
                }
                if name == "body" {
                    in_body = false;
                } else if name == "img" {
                    // void element, ignore
                } else if name == "a" {
                    out.push_str("</a>");
                } else if ALLOWED.contains(&name.as_str()) {
                    out.push_str(&format!("</{name}>"));
                }
            }
            Ok(quick_xml::events::Event::Text(t)) => {
                if in_body && skip_depth == 0 {
                    out.push_str(&escape_html(&t.xml10_content()));
                }
            }
            Ok(quick_xml::events::Event::CData(t)) => {
                if in_body && skip_depth == 0 {
                    out.push_str(&escape_html(t.as_ref()));
                }
            }
            Ok(quick_xml::events::Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

fn img_tag<R: Read + Seek>(
    e: &quick_xml::events::BytesStart,
    chapter_dir: &str,
    zip: &mut ZipArchive<R>,
    images: &mut Vec<Vec<u8>>,
    image_map: &mut HashMap<String, usize>,
) -> Option<String> {
    let mut src = None;
    for attr in e.attributes().flatten() {
        if local_name(attr.key.as_ref()) == "src" {
            src = attr
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .ok()
                .map(|v| v.into_owned());
        }
    }
    let src = src?;
    let path = resolve_path(chapter_dir, &src);
    let index = if let Some(&idx) = image_map.get(&path) {
        idx
    } else {
        let bytes = read_zip_bytes(zip, &path)?;
        if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
            return None;
        }
        let idx = images.len();
        images.push(bytes);
        image_map.insert(path, idx);
        idx
    };
    Some(format!("<img recindex=\"{:05}\"/>", index + 1))
}

/// Rewrite named HTML entities quick-xml does not know (`&nbsp;` etc.) into numeric form
/// (or drop unknown ones) so a single entity cannot abort chapter parsing.
fn scrub_entities(source: &str) -> String {
    const MAP: &[(&str, &str)] = &[
        ("nbsp", "&#160;"),
        ("mdash", "&#8212;"),
        ("ndash", "&#8211;"),
        ("hellip", "&#8230;"),
        ("lsquo", "&#8216;"),
        ("rsquo", "&#8217;"),
        ("ldquo", "&#8220;"),
        ("rdquo", "&#8221;"),
        ("bull", "&#8226;"),
        ("middot", "&#183;"),
        ("copy", "&#169;"),
        ("reg", "&#174;"),
        ("trade", "&#8482;"),
        ("shy", "&#173;"),
        ("laquo", "&#171;"),
        ("raquo", "&#187;"),
        ("deg", "&#176;"),
        ("times", "&#215;"),
        ("divide", "&#247;"),
        ("eacute", "&#233;"),
        ("egrave", "&#232;"),
        ("aacute", "&#225;"),
        ("agrave", "&#224;"),
        ("ouml", "&#246;"),
        ("uuml", "&#252;"),
        ("auml", "&#228;"),
        ("ntilde", "&#241;"),
        ("ccedil", "&#231;"),
        ("szlig", "&#223;"),
        ("euro", "&#8364;"),
        ("pound", "&#163;"),
        ("cent", "&#162;"),
        ("frac12", "&#189;"),
        ("frac14", "&#188;"),
        ("sup2", "&#178;"),
        ("ensp", "&#8194;"),
        ("emsp", "&#8195;"),
        ("thinsp", "&#8201;"),
        ("zwj", ""),
        ("zwnj", ""),
    ];
    if !source.contains('&') {
        return source.to_string();
    }
    let mut out = String::with_capacity(source.len());
    let mut i = 0;
    let bytes = source.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(offset) = source[i + 1..].find(';') {
                let semi = i + 1 + offset;
                if semi - i <= 12 {
                    let name = &source[i + 1..semi];
                    let valid = (!name.is_empty()
                        && name.bytes().all(|b| b.is_ascii_alphanumeric()))
                        || (name.starts_with('#')
                            && name.len() > 1
                            && name[1..].bytes().all(|b| b.is_ascii_alphanumeric()));
                    if valid {
                        if name.starts_with('#')
                            || matches!(name, "amp" | "lt" | "gt" | "quot" | "apos")
                        {
                            out.push_str(&source[i..=semi]);
                        } else {
                            let lower = name.to_ascii_lowercase();
                            if let Some((_, repl)) = MAP.iter().find(|(n, _)| *n == lower) {
                                out.push_str(repl);
                            }
                        }
                        i = semi + 1;
                        continue;
                    }
                }
            }
        }
        let ch_len = source[i..]
            .chars()
            .next()
            .map(|c| c.len_utf8())
            .unwrap_or(1);
        out.push_str(&source[i..i + ch_len]);
        i += ch_len;
    }
    out
}

fn local_name(qname: &str) -> &str {
    match qname.rsplit_once(':') {
        Some((_, local)) => local,
        None => qname,
    }
}

fn push_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_be_bytes());
}

fn push_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_be_bytes());
}

/// PalmDOC header + 232-byte MOBI header + EXTH + full name, padded to 4 bytes.
fn build_record0(
    title: &str,
    author: &str,
    text_len: u32,
    text_records: u16,
    first_image_index: u32,
    cover_index: Option<u32>,
) -> Vec<u8> {
    let name = title.as_bytes();

    // EXTH records: 100 author, 503 updated title, 201/202 cover & thumb offset.
    let mut exth_records: Vec<(u32, Vec<u8>)> = Vec::new();
    if !author.is_empty() {
        exth_records.push((100, author.as_bytes().to_vec()));
    }
    exth_records.push((503, name.to_vec()));
    if let Some(ci) = cover_index {
        exth_records.push((201, ci.to_be_bytes().to_vec()));
        exth_records.push((202, ci.to_be_bytes().to_vec()));
    }
    let mut exth = Vec::new();
    exth.extend_from_slice(b"EXTH");
    let exth_len = 12 + exth_records.iter().map(|(_, d)| 8 + d.len()).sum::<usize>();
    push_u32(&mut exth, exth_len as u32);
    push_u32(&mut exth, exth_records.len() as u32);
    for (id, data) in &exth_records {
        push_u32(&mut exth, *id);
        push_u32(&mut exth, (8 + data.len()) as u32);
        exth.extend_from_slice(data);
    }
    while exth.len() % 4 != 0 {
        exth.push(0);
    }

    // MOBI header body (232 bytes minus the 4-byte identifier we prepend).
    let mut mo = Vec::with_capacity(232);
    mo.extend_from_slice(b"MOBI");
    push_u32(&mut mo, 232); // header length
    push_u32(&mut mo, 2); // mobi type: book
    push_u32(&mut mo, 65001); // UTF-8
    push_u32(&mut mo, 4242); // unique id
    push_u32(&mut mo, 0); // generator version
    push_u32(&mut mo, 0xFFFF_FFFF);
    push_u32(&mut mo, 0xFFFF_FFFF);
    push_u32(&mut mo, 0xFFFF_FFFF);
    push_u32(&mut mo, 0xFFFF_FFFF);
    for _ in 0..6 {
        push_u32(&mut mo, 0xFFFF_FFFF);
    }
    push_u32(&mut mo, first_image_index); // first non-book index
    push_u32(&mut mo, 0); // name offset (patched below)
    push_u32(&mut mo, name.len() as u32);
    push_u16(&mut mo, 0); // unused
    mo.push(0); // locale
    mo.push(0); // language code (neutral)
    push_u32(&mut mo, 0); // input language
    push_u32(&mut mo, 0); // output language
    push_u32(&mut mo, 0); // format version
    push_u32(&mut mo, first_image_index); // first image index
    push_u32(&mut mo, 0); // first huff record
    push_u32(&mut mo, 0); // huff record count
    push_u32(&mut mo, 0); // huff table offset
    push_u32(&mut mo, 0); // huff table length
    push_u32(&mut mo, 0x40); // EXTH flags: EXTH header present
    mo.extend_from_slice(&[0u8; 32]); // unused_0
    push_u32(&mut mo, 0xFFFF_FFFF); // unused_1
    push_u32(&mut mo, 0xFFFF_FFFF); // drm offset
    push_u32(&mut mo, 0); // drm count
    push_u32(&mut mo, 0); // drm size
    push_u32(&mut mo, 0); // drm flags
    mo.extend_from_slice(&[0u8; 8]); // unused_2
    push_u16(&mut mo, 1); // first content record
    push_u16(&mut mo, text_records); // last content record
    push_u32(&mut mo, 1); // unused_3
    push_u32(&mut mo, 0); // fcis record
    push_u32(&mut mo, 1); // unused_4
    push_u32(&mut mo, 0); // flis record
    push_u32(&mut mo, 1); // unused_5
    mo.extend_from_slice(&[0u8; 8]); // unused_6
    push_u32(&mut mo, 0xFFFF_FFFF); // unused_7
    push_u32(&mut mo, 0); // first compilation data section count
    push_u32(&mut mo, 0xFFFF_FFFF); // data section count
    push_u32(&mut mo, 0xFFFF_FFFF); // unused_8
    push_u32(&mut mo, 0); // extra record data flags
    push_u32(&mut mo, 0xFFFF_FFFF); // first index record
    debug_assert_eq!(mo.len(), 232);

    // Absolute offset of the full name from the start of record 0.
    let name_offset = 16 + mo.len() + exth.len();
    let patched = (name_offset as u32).to_be_bytes();
    mo[68..72].copy_from_slice(&patched);

    let mut rec = Vec::new();
    // PalmDOC header (16 bytes), no compression.
    push_u16(&mut rec, 1); // compression: none
    push_u16(&mut rec, 0); // unused
    push_u32(&mut rec, text_len);
    push_u16(&mut rec, text_records);
    push_u16(&mut rec, RECORD_SIZE as u16);
    push_u16(&mut rec, 0); // encryption: none
    push_u16(&mut rec, 0); // unused
    rec.extend_from_slice(&mo);
    rec.extend_from_slice(&exth);
    while rec.len() < name_offset {
        rec.push(0);
    }
    rec.extend_from_slice(name);
    while rec.len() % 4 != 0 {
        rec.push(0);
    }
    rec
}

fn assemble_pdb(name: &str, records: &[Vec<u8>]) -> Vec<u8> {
    let n = records.len();
    let first_record_offset = 78 + n * 8 + 2;
    let mut offsets = Vec::with_capacity(n);
    let mut cursor = first_record_offset;
    for rec in records {
        offsets.push(cursor as u32);
        cursor += rec.len();
    }

    let mut out = Vec::with_capacity(cursor);
    // PalmDB header (78 bytes).
    let mut slug: Vec<u8> = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(31)
        .collect::<String>()
        .into_bytes();
    if slug.is_empty() {
        slug.extend_from_slice(b"CalibreLite");
    }
    slug.resize(32, 0);
    out.extend_from_slice(&slug);
    push_u16(&mut out, 0); // attributes
    push_u16(&mut out, 0); // version
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(0)
        .wrapping_add(2_082_844_800);
    push_u32(&mut out, now); // created
    push_u32(&mut out, now); // modified
    push_u32(&mut out, 0); // backup
    push_u32(&mut out, 0); // modification number
    push_u32(&mut out, 0); // app info id
    push_u32(&mut out, 0); // sort info id
    out.extend_from_slice(b"BOOK");
    out.extend_from_slice(b"MOBI");
    push_u32(&mut out, 0); // unique id seed
    push_u32(&mut out, 0); // next record list id
    push_u16(&mut out, n as u16);

    for (i, offset) in offsets.iter().enumerate() {
        push_u32(&mut out, *offset);
        push_u32(&mut out, i as u32); // attributes 0 + 24-bit record id
    }
    push_u16(&mut out, 0); // gap / extra bytes
    debug_assert_eq!(out.len(), first_record_offset);
    for rec in records {
        out.extend_from_slice(rec);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_percent_encoded_hrefs() {
        assert_eq!(
            resolve_path("OEBPS", "chapter%201.xhtml"),
            "OEBPS/chapter 1.xhtml"
        );
        assert_eq!(
            resolve_path("OEBPS/text", "../images/caf%C3%A9.png"),
            "OEBPS/images/café.png"
        );
    }

    #[test]
    fn scrubs_named_entities_but_keeps_xml_ones() {
        let out = scrub_entities("<p>a&nbsp;b &amp; &#160; &bogus; c</p>");
        assert_eq!(out, "<p>a&#160;b &amp; &#160;  c</p>");
    }
}
