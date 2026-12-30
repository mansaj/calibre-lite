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

/// Loose author match for merging duplicate calibre records: tolerates extra
/// initials/honorifics ("Deepak Chopra" vs "Deepak Chopra M. D.") and reordered
/// co-authors, but rejects different people who merely share a surname.
pub fn authors_similar(a: &str, b: &str) -> bool {
    if normalize_key(a) == normalize_key(b) {
        return true;
    }
    fn tokens(s: &str) -> std::collections::BTreeSet<String> {
        s.split(|c: char| !c.is_alphanumeric())
            .map(|t| t.to_lowercase())
            .filter(|t| t.chars().count() >= 2)
            .collect()
    }
    let ta = tokens(a);
    let tb = tokens(b);
    if ta.is_empty() || tb.is_empty() {
        return false;
    }
    if ta.is_subset(&tb) || tb.is_subset(&ta) {
        return true;
    }
    let inter = ta.intersection(&tb).count();
    let union = ta.union(&tb).count();
    inter > 0 && inter * 10 >= union * 6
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

/// First plausible 4-digit year in a date/identifier string (ignores digit runs longer than 4).
pub fn year_from_date(input: &str) -> Option<i32> {
    let bytes = input.as_bytes();
    let mut i = 0;
    while i + 4 <= bytes.len() {
        if bytes[i..i + 4].iter().all(|b| b.is_ascii_digit()) {
            let start_ok = i == 0 || !bytes[i - 1].is_ascii_digit();
            let end_ok = i + 4 == bytes.len() || !bytes[i + 4].is_ascii_digit();
            if start_ok && end_ok {
                if let Ok(text) = std::str::from_utf8(&bytes[i..i + 4]) {
                    if let Ok(year) = text.parse::<i32>() {
                        if (1000..=2100).contains(&year) {
                            return Some(year);
                        }
                    }
                }
            }
            i += 4;
        } else {
            i += 1;
        }
    }
    None
}

/// Extract an ISBN-13 (preferred) or ISBN-10 from an identifier string such as `urn:isbn:978...`.
pub fn clean_isbn(input: &str) -> Option<String> {
    let mut runs: Vec<String> = Vec::new();
    let mut cur = String::new();
    for c in input.chars() {
        if c.is_ascii_digit() || c == 'X' || c == 'x' {
            cur.push(c.to_ascii_uppercase());
        } else if !cur.is_empty() {
            runs.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        runs.push(cur);
    }
    if let Some(isbn13) = runs
        .iter()
        .find(|r| r.len() == 13 && r.chars().all(|c| c.is_ascii_digit()))
    {
        return Some(isbn13.clone());
    }
    runs.into_iter().find(|r| r.len() == 10)
}

/// ISBN-10 (with optional X) or ISBN-13 length check on an already-cleaned string.
pub fn valid_isbn(value: &str) -> bool {
    (value.len() == 13 && value.chars().all(|c| c.is_ascii_digit()))
        || (value.len() == 10
            && value[..9].chars().all(|c| c.is_ascii_digit())
            && value
                .chars()
                .last()
                .map(|c| c.is_ascii_digit() || c == 'X' || c == 'x')
                .unwrap_or(false))
}

/// Trim tags, drop empties and case-insensitive duplicates while keeping order.
pub fn clean_tags<I: IntoIterator<Item = String>>(items: I) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in items {
        let tag = raw.trim().to_string();
        if tag.is_empty() {
            continue;
        }
        if !out.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
            out.push(tag);
        }
    }
    out
}

/// Split a keywords/subjects string on commas and semicolons into clean tags.
pub fn split_tags(text: &str) -> Vec<String> {
    clean_tags(text.split([',', ';']).map(|s| s.to_string()))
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

/// Turn library subject headings (Open Library/IA) into clean tag chips:
/// keep the trailing BISAC segment, drop long headings, dedupe case-insensitively.
pub fn clean_subjects(items: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for raw in items {
        let segment = raw.rsplit_once(" / ").map(|(_, tail)| tail).unwrap_or(raw);
        for part in segment.split([';', ',']) {
            let cleaned: String = part.split_whitespace().collect::<Vec<_>>().join(" ");
            let cleaned = cleaned.trim_matches(|c| c == '/' || c == ',' || c == ';' || c == ' ');
            if cleaned.is_empty() || cleaned.chars().count() > 40 {
                continue;
            }
            let key = cleaned.to_lowercase();
            if seen.insert(key) {
                out.push(cleaned.to_string());
            }
            if out.len() >= 15 {
                return out;
            }
        }
    }
    out
}

/// Strip HTML tags and decode the common entities descriptions come wrapped in.
pub fn strip_html(input: &str) -> String {
    let decoded = input
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&#8217;", "’")
        .replace("&#8216;", "‘")
        .replace("&#8220;", "“")
        .replace("&#8221;", "”")
        .replace("&amp;", "&");
    let mut out = String::with_capacity(decoded.len());
    let mut in_tag = false;
    for ch in decoded.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    let mut cleaned = String::with_capacity(out.len());
    let mut last_space = false;
    for ch in out.chars() {
        if ch.is_whitespace() {
            if !last_space {
                cleaned.push(' ');
            }
            last_space = true;
        } else {
            cleaned.push(ch);
            last_space = false;
        }
    }
    cleaned.trim().to_string()
}

/// Extract a normalised YYYY, YYYY-MM or YYYY-MM-DD date from free-form text.
pub fn date_string(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut i = 0;
    while i + 4 <= bytes.len() {
        if bytes[i..i + 4].iter().all(|b| b.is_ascii_digit())
            && (i == 0 || !bytes[i - 1].is_ascii_digit())
            && (i + 4 == bytes.len() || !bytes[i + 4].is_ascii_digit())
        {
            let text = String::from_utf8_lossy(&bytes[i..]);
            let mut take = String::new();
            for (idx, ch) in text.chars().enumerate() {
                if idx >= 10 {
                    break;
                }
                if ch.is_ascii_digit() || (ch == '-' || ch == '/' || ch == '.') {
                    take.push(if ch == '-' || ch == '/' || ch == '.' {
                        '-'
                    } else {
                        ch
                    });
                } else {
                    break;
                }
            }
            let trimmed = take.trim_end_matches('-');
            let normalized = match trimmed.len() {
                4 | 7 | 10 => Some(trimmed.to_string()),
                _ if trimmed.len() > 4 => Some(trimmed[..4].to_string()),
                _ => None,
            };
            if let Some(value) = normalized {
                if valid_pubdate(&value) {
                    return Some(value);
                }
            }
            i += 4;
        } else {
            i += 1;
        }
    }
    None
}

/// True when the string is a plausible YYYY, YYYY-MM or YYYY-MM-DD date.
pub fn valid_pubdate(value: &str) -> bool {
    let parts: Vec<&str> = value.split('-').collect();
    let digits =
        |part: &str, len: usize| part.len() == len && part.chars().all(|c| c.is_ascii_digit());
    if parts.is_empty()
        || !digits(parts[0], 4)
        || !(1000..=2100).contains(&parts[0].parse::<i32>().unwrap_or(0))
    {
        return false;
    }
    match parts.len() {
        1 => true,
        2 => digits(parts[1], 2) && (1..=12).contains(&parts[1].parse::<u32>().unwrap_or(0)),
        3 => {
            digits(parts[1], 2)
                && (1..=12).contains(&parts[1].parse::<u32>().unwrap_or(0))
                && digits(parts[2], 2)
                && (1..=31).contains(&parts[2].parse::<u32>().unwrap_or(0))
        }
        _ => false,
    }
}

/// Year of a normalised pubdate (`YYYY...`).
pub fn year_from_pubdate(value: &str) -> Option<i32> {
    year_from_date(value)
}

/// Collect identifier strings (`urn:isbn:...`, `google:...`, `asin:...`) into a map.
pub fn collect_identifiers(items: &[String]) -> std::collections::BTreeMap<String, String> {
    let mut map = std::collections::BTreeMap::new();
    for raw in items {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(isbn) = clean_isbn(trimmed) {
            map.entry("isbn".to_string()).or_insert(isbn);
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        let cleaned = lower
            .strip_prefix("urn:")
            .or_else(|| lower.strip_prefix("info:"))
            .unwrap_or(&lower);
        if let Some((key, value)) = cleaned.split_once(':') {
            let key = match key.trim() {
                "asin" => "amazon",
                "olid" => "openlibrary",
                "googlebooks" => "google",
                other => other,
            };
            let value = value.trim();
            if !value.is_empty()
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                map.entry(key.to_string()).or_insert(value.to_string());
            }
        }
    }
    map
}

/// Resolve a predefined XML entity name (or keep an unknown one literal).
pub fn xml_entity(name: &str) -> String {
    match name {
        "lt" => "<".to_string(),
        "gt" => ">".to_string(),
        "amp" => "&".to_string(),
        "quot" => "\"".to_string(),
        "apos" => "'".to_string(),
        other => format!("&{other};"),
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
