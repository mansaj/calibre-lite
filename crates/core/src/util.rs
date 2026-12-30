//! Small pure helpers: matching keys, slugs, extensions, percent-encoding.

use crate::types::BookMeta;
use std::path::Path;

/// Case-folded alphanumeric-only form used to compare titles and authors.
pub fn normalize_key(input: &str) -> String {
    input
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Matching key for one book: normalized title and author.
pub fn book_key(meta: &BookMeta) -> String {
    format!(
        "{}|{}",
        normalize_key(&meta.title),
        normalize_key(&meta.author)
    )
}

/// Directory-safe slug derived from text; never empty.
pub fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut last_dash = true;
    for c in input.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
        if out.len() >= 48 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "book".to_string()
    } else {
        trimmed
    }
}

/// Lower-case extension without the dot; empty when there is none.
pub fn ext_of(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default()
}

/// File name as a `String` (lossy), falling back to `book`.
pub fn file_name_of(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(str::to_string)
        .unwrap_or_else(|| "book".to_string())
}

/// Strip path separators from a user-supplied file name.
pub fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c == '/' || c == '\\' || c == '\0' {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').to_string();
    if cleaned.is_empty() {
        "book".to_string()
    } else {
        cleaned
    }
}

/// Title derived from a file name when no embedded title exists.
pub fn title_from_filename(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Untitled")
        .trim();
    if stem.is_empty() {
        "Untitled".to_string()
    } else {
        stem.replace(['_', '-'], " ")
    }
}

/// Percent-encode a query-string component (RFC 3986 unreserved characters pass through).
pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.as_bytes() {
        let keep = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if keep {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// True when `name` is a single normal path component (no separators, no traversal, no drive prefix).
pub fn is_safe_component(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." {
        return false;
    }
    if name.contains('/') || name.contains('\\') || name.contains('\0') || name.contains(':') {
        return false;
    }
    // Windows strips trailing dots and spaces; reject names that would resolve differently.
    if name.ends_with('.') || name.ends_with(' ') {
        return false;
    }
    true
}

/// True for files this app writes as a cover inside a book directory (`cover.png` etc.).
pub fn is_cover_filename(name: &str) -> bool {
    match name.rsplit_once('.') {
        Some((stem, ext)) => {
            stem.eq_ignore_ascii_case("cover")
                && matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "jpg" | "jpeg" | "png" | "gif" | "webp" | "img"
                )
        }
        None => false,
    }
}

/// Decode `%XX` escapes in a ZIP-internal path.
pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(value) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(value);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Resolve an OPF-relative href against the directory of the OPF file.
pub fn resolve_zip_href(opf_path: &str, href: &str) -> String {
    let href = href.split(['#', '?']).next().unwrap_or(href);
    let decoded = percent_decode(href);
    let mut parts: Vec<&str> = Vec::new();
    if decoded.starts_with('/') {
        // Absolute zip paths ignore the base directory.
    } else if let Some((dir, _)) = opf_path.rsplit_once('/') {
        parts.extend(dir.split('/').filter(|p| !p.is_empty()));
    }
    for seg in decoded.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// Detect an image type from magic bytes and return its file extension.
pub fn image_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() < 12 {
        return None;
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("png")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else if bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

/// File name without its extension (the stem used to name derived files).
pub fn file_stem(filename: &str) -> String {
    match filename.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_string(),
        _ => filename.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_components_reject_traversal() {
        assert!(is_safe_component("cover.png"));
        assert!(is_safe_component("My Book.epub"));
        assert!(!is_safe_component("../secret"));
        assert!(!is_safe_component("a/b"));
        assert!(!is_safe_component("a\\b"));
        assert!(!is_safe_component(".."));
        assert!(!is_safe_component("C:evil"));
        assert!(!is_safe_component("name."));
    }

    #[test]
    fn resolves_opf_hrefs() {
        assert_eq!(
            resolve_zip_href("OEBPS/content.opf", "cover.jpg"),
            "OEBPS/cover.jpg"
        );
        assert_eq!(
            resolve_zip_href("OEBPS/content.opf", "images/cover.jpg"),
            "OEBPS/images/cover.jpg"
        );
        assert_eq!(
            resolve_zip_href("OEBPS/content.opf", "../cover.jpg"),
            "cover.jpg"
        );
        assert_eq!(
            resolve_zip_href("content.opf", "my%20cover.png"),
            "my cover.png"
        );
        assert_eq!(
            resolve_zip_href("OEBPS/content.opf", "cover.jpg#frag"),
            "OEBPS/cover.jpg"
        );
    }

    #[test]
    fn recognizes_cover_files() {
        assert!(is_cover_filename("cover.png"));
        assert!(is_cover_filename("Cover.JPG"));
        assert!(!is_cover_filename("cover.txt"));
        assert!(!is_cover_filename("discover.png"));
    }
}
