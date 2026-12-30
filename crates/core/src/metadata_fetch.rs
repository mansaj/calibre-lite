//! Calibre-style metadata download: Google Books + Open Library search, with
//! calibre token queries, result validation/ranking, cross-source merging,
//! cover candidate previews and per-source error reporting.

use crate::error::{CoreError, Result};
use crate::types::{
    BookMeta, Candidate, CoverOption, FetchOutcome, MetadataSources, SourceFailure,
};
use crate::util;
use base64::Engine;
use md5::{Digest, Md5};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Small HTTP abstraction so tests inject recorded responses.
pub trait HttpClient: Sync {
    fn get(&self, url: &str) -> std::result::Result<String, String>;
    fn get_bytes(&self, url: &str) -> std::result::Result<Vec<u8>, String>;
}

/// Cover downloads are capped at the same 20 MB limit `apply_cover` enforces.
const MAX_COVER_BYTES: u64 = 20 * 1024 * 1024;

/// Per-request timeout so a stalled bibliographic server cannot hang the UI.
const FETCH_TIMEOUT: Duration = Duration::from_secs(10);

/// Google Books sometimes serves placeholder images with these MD5 hashes.
const GOOGLE_DUMMY_MD5: [&str; 2] = [
    "0de4383ebad0adad5eeb8975cd796657",
    "a64fa89d7ebc97075c1d363fc5fea71f",
];

/// Real HTTP client backed by `ureq`.
pub struct UreqClient;

impl HttpClient for UreqClient {
    fn get(&self, url: &str) -> std::result::Result<String, String> {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(FETCH_TIMEOUT))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let mut response = agent
            .get(url)
            .header("User-Agent", "calibre-lite/0.7")
            .call()
            .map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        if status == 429 || status == 503 {
            let retry_after = response
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
                .unwrap_or_default();
            return Err(format!("RATE_LIMITED:{status}:{retry_after}"));
        }
        if status >= 400 {
            return Err(format!("HTTP {status}"));
        }
        response
            .body_mut()
            .read_to_string()
            .map_err(|e| e.to_string())
    }

    fn get_bytes(&self, url: &str) -> std::result::Result<Vec<u8>, String> {
        let cover_agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(6)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let mut response = cover_agent
            .get(url)
            .header("User-Agent", "calibre-lite/0.7")
            .call()
            .map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take(MAX_COVER_BYTES + 1)
            .read_to_end(&mut buf)
            .map_err(|e| e.to_string())?;
        if buf.len() as u64 > MAX_COVER_BYTES {
            return Err("cover image is larger than 20 MB".to_string());
        }
        Ok(buf)
    }
}

/// Pacing and retry rules for bibliographic lookups.
#[derive(Debug, Clone, Copy)]
pub struct FetchPolicy {
    pub min_interval: Duration,
    pub max_retries: u32,
    pub base_backoff: Duration,
    pub max_backoff: Duration,
}

impl FetchPolicy {
    pub fn instant() -> Self {
        Self {
            min_interval: Duration::ZERO,
            max_retries: 0,
            base_backoff: Duration::ZERO,
            max_backoff: Duration::ZERO,
        }
    }

    pub fn real() -> Self {
        Self {
            min_interval: Duration::from_millis(1100),
            max_retries: 3,
            base_backoff: Duration::from_millis(1000),
            max_backoff: Duration::from_secs(30),
        }
    }
}

fn source_name(host: &str) -> String {
    if host.contains("googleapis.com") {
        "Google Books".to_string()
    } else if host.contains("openlibrary.org") {
        "Open Library".to_string()
    } else if host.contains("archive.org") {
        "Internet Archive".to_string()
    } else {
        host.to_string()
    }
}

/// Translate transport-level failures into short, readable source messages.
fn friendly_source_error(host: &str, error: &str) -> String {
    let lower = error.to_ascii_lowercase();
    let name = source_name(host);
    if lower.contains("timed out") || lower.contains("timeout") || lower.contains("time out") {
        format!("{name} timed out; try again")
    } else if lower.contains("dns") || lower.contains("resolve") || lower.contains("connection") {
        format!("{name} could not be reached; check your connection and try again")
    } else {
        error.to_string()
    }
}

fn friendly_rate_error(host: &str) -> String {
    if host.contains("googleapis.com") {
        "Google Books quota/rate limit reached — add a Google Books API key in Settings or try again later".to_string()
    } else if host.contains("openlibrary.org") || host.ends_with("openlibrary.org") {
        "Open Library is rate limiting requests; try again in a moment".to_string()
    } else if host.contains("archive.org") {
        "Internet Archive is rate limiting requests; try again in a moment".to_string()
    } else {
        format!("{host} is rate limiting requests; try again in a moment")
    }
}

fn host_of(url: &str) -> String {
    url.split("://")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .unwrap_or("")
        .to_string()
}

fn wait_turn(throttle: &Mutex<HashMap<String, Instant>>, host: &str, policy: &FetchPolicy) {
    if policy.min_interval.is_zero() {
        return;
    }
    let wait_for = {
        let guard = throttle.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .get(host)
            .map(|last| (*last + policy.min_interval).saturating_duration_since(Instant::now()))
            .unwrap_or(Duration::ZERO)
    };
    if !wait_for.is_zero() {
        std::thread::sleep(wait_for);
    }
    let mut guard = throttle.lock().unwrap_or_else(|e| e.into_inner());
    guard.insert(host.to_string(), Instant::now());
}

fn is_rate_limited(error: &str) -> bool {
    error.starts_with("RATE_LIMITED")
        || error.contains("429")
        || error.to_lowercase().contains("too many requests")
        || error.contains("503")
}

fn retry_delay(error: &str, policy: &FetchPolicy, attempt: u32) -> Duration {
    let retry_after = error
        .strip_prefix("RATE_LIMITED:")
        .and_then(|rest| rest.split(':').nth(1))
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(Duration::from_secs);
    let backoff = policy
        .base_backoff
        .saturating_mul(1u32.checked_shl(attempt).unwrap_or(u32::MAX))
        .min(policy.max_backoff);
    retry_after
        .map(|r| r.min(policy.max_backoff))
        .map(|r| r.max(backoff))
        .unwrap_or(backoff)
}

fn get_with_retry(
    client: &dyn HttpClient,
    url: &str,
    policy: &FetchPolicy,
    throttle: &Mutex<HashMap<String, Instant>>,
) -> std::result::Result<String, String> {
    let host = host_of(url);
    let mut attempt = 0u32;
    loop {
        wait_turn(throttle, &host, policy);
        match client.get(url) {
            Ok(body) => return Ok(body),
            Err(error) => {
                // Google's anonymous daily quota does not recover in seconds: fail fast.
                if is_rate_limited(&error)
                    && host.contains("googleapis.com")
                    && error.starts_with("RATE_LIMITED:429")
                {
                    return Err(friendly_rate_error(&host));
                }
                if !is_rate_limited(&error) || attempt >= policy.max_retries {
                    if is_rate_limited(&error) {
                        return Err(friendly_rate_error(&host));
                    }
                    return Err(friendly_source_error(&host, &error));
                }
                let delay = retry_delay(&error, policy, attempt);
                if !delay.is_zero() {
                    std::thread::sleep(delay);
                }
                attempt += 1;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Calibre-style token helpers and query builders
// ---------------------------------------------------------------------------

const JOINERS: [&str; 4] = ["a", "and", "the", "&"];
const BRACKET_JUNK: [&str; 10] = [
    "omnibus",
    "anthology",
    "hardcover",
    "audiobook",
    "paperback",
    "turtleback",
    "edition",
    "ed.",
    "mass market",
    "textbook",
];

fn strip_edition_brackets(title: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = title.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '(' || ch == '[' || ch == '{' {
            let close = match ch {
                '(' => ')',
                '[' => ']',
                _ => '}',
            };
            if let Some(rel) = chars[i + 1..].iter().position(|c| *c == close) {
                let inner: String = chars[i + 1..i + 1 + rel].iter().collect();
                let lower = inner.to_lowercase();
                let has_year = lower.split(|c: char| !c.is_ascii_digit()).any(|part| {
                    part.len() == 4 && (1000..=2100).contains(&part.parse::<i32>().unwrap_or(0))
                });
                let has_junk = BRACKET_JUNK.iter().any(|j| lower.contains(j));
                if has_year || has_junk {
                    i = i + rel + 2;
                    continue;
                }
                out.push(ch);
                out.extend(chars[i + 1..i + 1 + rel].iter());
                out.push(close);
                i = i + rel + 2;
                continue;
            }
        }
        out.push(ch);
        i += 1;
    }
    out
}

/// Calibre-style title tokens for AND search queries and match checking.
pub fn title_tokens(title: &str) -> Vec<String> {
    let stripped = strip_edition_brackets(title);
    let mut cleaned = String::with_capacity(stripped.len());
    for ch in stripped.chars() {
        if ",:;!@$%^&*(){}.`~\"[]/《》「」“”".contains(ch) {
            cleaned.push(' ');
        } else if ch == '-' {
            // Keep hyphens inside words; a leading whitespace-hyphen is punctuation.
            cleaned.push(' ');
        } else {
            cleaned.push(ch);
        }
    }
    cleaned
        .split_whitespace()
        .map(|tok| tok.trim_matches(|c| c == '"' || c == '\'').to_string())
        .filter(|tok| !tok.is_empty() && !JOINERS.contains(&tok.to_lowercase().as_str()))
        .collect()
}

/// Calibre-style first-author query tokens.
pub fn author_tokens(author: &str) -> Vec<String> {
    let first = author.split('&').next().unwrap_or(author).trim();
    if first.is_empty() {
        return Vec::new();
    }
    let reordered = match first.split_once(',') {
        Some((last, rest)) => format!("{} {}", rest.trim(), last.trim()),
        None => first.to_string(),
    };
    let mut cleaned = String::with_capacity(reordered.len());
    for ch in reordered.chars() {
        if "!@#$%^&*()（）「」{}`~\"\\[]/-+.:;,".contains(ch) {
            cleaned.push(' ');
        } else {
            cleaned.push(ch);
        }
    }
    cleaned
        .split_whitespace()
        .filter(|tok| {
            tok.len() > 2 && !matches!(tok.to_lowercase().as_str(), "von" | "van" | "unknown")
        })
        .map(str::to_string)
        .collect()
}

/// Normalise a title for exact-match ranking (drop article, trailing parens, punctuation).
pub fn cleanup_title(title: &str) -> String {
    let mut text = title.trim().to_lowercase();
    if let Some(idx) = text.rfind('(') {
        if text.ends_with(')') {
            text.truncate(idx);
        }
    }
    for article in ["the ", "a ", "an ", "of ", "and "] {
        if let Some(rest) = text.strip_prefix(article) {
            text = rest.to_string();
            break;
        }
    }
    let mut cleaned = String::new();
    let mut last_space = false;
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            cleaned.push(ch);
            last_space = false;
        } else if !last_space {
            cleaned.push(' ');
            last_space = true;
        }
    }
    cleaned.trim().to_string()
}

fn pick_language(values: Vec<String>) -> Option<String> {
    let langs: Vec<String> = values.iter().filter_map(|l| canonical_lang(l)).collect();
    langs
        .iter()
        .find(|l| l.as_str() == "en")
        .cloned()
        .or_else(|| langs.into_iter().next())
}

fn display_author(raw: &str) -> String {
    let name = raw.trim();
    if name.matches(',').count() == 1 && !name.contains('&') && !name.contains(';') {
        if let Some((last, first)) = name.split_once(',') {
            let last = last.trim();
            let first = first.trim();
            if !last.is_empty() && !first.is_empty() && !first.contains(',') {
                return format!("{first} {last}");
            }
        }
    }
    name.to_string()
}

/// Map 3-letter/library language codes to simple ISO codes.
pub fn canonical_lang(raw: &str) -> Option<String> {
    let code = raw.trim().to_ascii_lowercase();
    if code.is_empty() {
        return None;
    }
    let base = code.split(['-', '_']).next().unwrap_or(&code);
    let mapped = match base {
        "eng" | "en" | "english" => "en",
        "fre" | "fra" | "fr" | "french" => "fr",
        "ger" | "deu" | "de" | "german" => "de",
        "spa" | "es" | "spanish" => "es",
        "ita" | "it" | "italian" => "it",
        "por" | "pt" | "portuguese" => "pt",
        "rus" | "ru" | "russian" => "ru",
        "jpn" | "ja" | "japanese" => "ja",
        "chi" | "zho" | "zh" | "chinese" => "zh",
        "dut" | "nld" | "nl" | "dutch" => "nl",
        "swe" | "sv" | "swedish" => "sv",
        "pol" | "pl" | "polish" => "pl",
        "lat" | "la" | "latin" => "la",
        "und" => return None,
        other => return Some(other.to_string()),
    };
    Some(mapped.to_string())
}

fn query_isbn(meta: &BookMeta) -> Option<String> {
    let clean = |raw: &str| {
        let compact: String = raw.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        util::clean_isbn(&compact)
    };
    meta.isbn
        .as_deref()
        .and_then(clean)
        .or_else(|| meta.identifiers.get("isbn").and_then(|value| clean(value)))
}

/// Query string sent to Google Books.
pub fn google_query(meta: &BookMeta) -> String {
    if let Some(isbn) = query_isbn(meta) {
        return format!("isbn:{isbn}");
    }
    let mut parts: Vec<String> = Vec::new();
    for token in title_tokens(&meta.title) {
        parts.push(format!("intitle:{token}"));
    }
    for token in author_tokens(&meta.author) {
        parts.push(format!("inauthor:{token}"));
    }
    parts.join(" ")
}

/// Full Google Books API URL for a book, optionally with an API key.
pub fn google_books_url(meta: &BookMeta, api_key: Option<&str>) -> String {
    let mut url = format!(
        "https://www.googleapis.com/books/v1/volumes?q={}&maxResults=20&printType=books",
        util::percent_encode(&google_query(meta))
    );
    if let Some(key) = api_key.map(str::trim).filter(|k| !k.is_empty()) {
        url.push_str("&key=");
        url.push_str(&util::percent_encode(key));
    }
    url
}

/// Internet Archive advanced search query (lucene).
pub fn internet_archive_query(meta: &BookMeta) -> String {
    if let Some(isbn) = query_isbn(meta) {
        return format!("isbn:({isbn})");
    }
    let tokens = title_tokens(&meta.title);
    let authors = author_tokens(&meta.author);
    let mut parts: Vec<String> = Vec::new();
    if !tokens.is_empty() {
        parts.push(format!("title:({})", tokens.join(" AND ")));
    }
    if !authors.is_empty() {
        parts.push(format!("creator:({})", authors.join(" AND ")));
    }
    parts.join(" AND ")
}

/// Full Internet Archive advanced search URL.
pub fn internet_archive_url(meta: &BookMeta) -> String {
    format!(
        "https://archive.org/advancedsearch.php?q={}&fl[]=identifier&fl[]=title&fl[]=creator&fl[]=publisher&fl[]=date&fl[]=language&fl[]=subject&fl[]=isbn&fl[]=description&rows=20&page=1&output=json",
        util::percent_encode(&internet_archive_query(meta))
    )
}

/// Query string sent to Open Library search (lucene syntax).
pub fn open_library_query(meta: &BookMeta) -> String {
    if let Some(isbn) = query_isbn(meta) {
        return format!("isbn:{isbn}");
    }
    let tokens = title_tokens(&meta.title);
    let authors = author_tokens(&meta.author);
    let mut parts: Vec<String> = Vec::new();
    if !tokens.is_empty() {
        parts.push(format!("title:\"{}\"", tokens.join(" ")));
    }
    if !authors.is_empty() {
        parts.push(format!("author:\"{}\"", authors.join(" ")));
    }
    parts.join(" AND ")
}

/// Full Open Library search URL for a book.
pub fn open_library_url(meta: &BookMeta) -> String {
    format!(
        "https://openlibrary.org/search.json?q={}&limit=20&fields=key,title,subtitle,author_name,publisher,publish_date,first_publish_year,language,subject,isbn,cover_i,cover_edition_key,ratings_average,ratings_count",
        util::percent_encode(&open_library_query(meta))
    )
}

fn check_tokens(tokens: &[String]) -> HashSet<String> {
    tokens
        .iter()
        .filter_map(|tok| {
            let lower = tok.to_lowercase();
            if lower.len() < 3 || matches!(lower.as_str(), "and" | "not" | "the") {
                return None;
            }
            let cleaned: String = lower.chars().filter(|c| c.is_alphanumeric()).collect();
            if cleaned.is_empty() {
                None
            } else {
                Some(cleaned)
            }
        })
        .collect()
}

fn result_check_tokens(result: &SourceResult) -> HashSet<String> {
    let mut tokens = title_tokens(&result.title);
    tokens.extend(author_tokens(&result.author));
    check_tokens(&tokens)
}

// ---------------------------------------------------------------------------
// Source results and parsers
// ---------------------------------------------------------------------------

/// One result as returned by a single source before ranking/merging.
#[derive(Debug, Clone)]
pub struct SourceResult {
    pub source: &'static str,
    pub source_label: &'static str,
    pub title: String,
    pub author: String,
    pub series: Option<String>,
    pub series_index: Option<f32>,
    pub tags: Vec<String>,
    pub rating: Option<f32>,
    pub publisher: Option<String>,
    pub pubdate: Option<String>,
    pub year: Option<i32>,
    pub language: Option<String>,
    pub isbn: Option<String>,
    pub all_isbns: Vec<String>,
    pub identifiers: BTreeMap<String, String>,
    pub comments: Option<String>,
    pub cover_url: Option<String>,
    /// (url, label) cover candidates for this result.
    pub cover_candidates: Vec<(String, String)>,
    pub source_rank: usize,
    pub has_cover: bool,
    pub has_summary: bool,
}

impl SourceResult {
    fn cover_for(&self, url: String, label: &str) -> (String, String) {
        (url, label.to_string())
    }
    #[allow(dead_code)]
    fn touch(&self) -> (String, String) {
        self.cover_for(String::new(), "")
    }
}

fn https_ify(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("http://") {
        format!("https://{rest}")
    } else if let Some(rest) = url.strip_prefix("//") {
        format!("https://{rest}")
    } else {
        url.to_string()
    }
}

fn google_zoom0(url: &str) -> String {
    if url.contains("zoom=1") {
        url.replace("zoom=1", "zoom=0")
    } else if url.contains("zoom=0") {
        url.to_string()
    } else if url.contains('?') {
        format!("{url}&zoom=0")
    } else {
        format!("{url}?zoom=0")
    }
}

fn string_field(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Parse a Google Books API v1 response into raw source results.
pub fn parse_google_books(body: &str) -> Vec<SourceResult> {
    let Ok(json) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let items = json
        .get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();
    for (rank, item) in items.iter().enumerate() {
        let Some(info) = item.get("volumeInfo") else {
            continue;
        };
        let title = string_field(info, "title").unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let title = match string_field(info, "subtitle") {
            Some(sub) => format!("{title}: {sub}"),
            None => title,
        };
        let authors: Vec<String> = info
            .get("authors")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let author = if authors.is_empty() {
            "Unknown author".to_string()
        } else {
            authors.join(" & ")
        };
        let raw_date = string_field(info, "publishedDate");
        let pubdate = raw_date.as_deref().and_then(util::date_string);
        let year = pubdate
            .as_deref()
            .and_then(util::year_from_pubdate)
            .or_else(|| raw_date.as_deref().and_then(util::year_from_date));
        let language = string_field(info, "language").and_then(|l| canonical_lang(&l));
        let description = string_field(info, "description").map(|d| util::strip_html(&d));
        let comments = description.filter(|c| !c.is_empty());
        let mut tag_raw: Vec<String> = Vec::new();
        if let Some(categories) = info.get("categories").and_then(Value::as_array) {
            for category in categories.iter().filter_map(Value::as_str) {
                for part in category.split('/') {
                    tag_raw.push(part.to_string());
                }
            }
        }
        let tags = util::clean_tags(tag_raw).into_iter().take(20).collect();
        let rating = info
            .get("averageRating")
            .and_then(Value::as_f64)
            .filter(|r| *r > 0.0 && *r <= 5.0)
            .map(|r| r as f32);
        let mut identifiers = BTreeMap::new();
        if let Some(id) = string_field(item, "id") {
            identifiers.insert("google".to_string(), id);
        }
        let mut all_isbns: Vec<String> = Vec::new();
        let mut isbn13: Option<String> = None;
        let mut isbn10: Option<String> = None;
        if let Some(list) = info.get("industryIdentifiers").and_then(Value::as_array) {
            for entry in list {
                let kind = string_field(entry, "type").unwrap_or_default();
                if let Some(value) = string_field(entry, "identifier") {
                    if let Some(clean) = util::clean_isbn(&value) {
                        if !all_isbns.contains(&clean) {
                            all_isbns.push(clean.clone());
                        }
                        if kind == "ISBN_13" && clean.len() == 13 {
                            isbn13 = Some(clean);
                        } else if kind == "ISBN_10" && clean.len() == 10 && isbn10.is_none() {
                            isbn10 = Some(clean);
                        }
                    }
                }
            }
        }
        let isbn = isbn13.or(isbn10).or_else(|| all_isbns.first().cloned());
        if let Some(value) = &isbn {
            identifiers.insert("isbn".to_string(), value.clone());
        }
        let mut cover_candidates: Vec<(String, String)> = Vec::new();
        let mut cover_url: Option<String> = None;
        if let Some(links) = info.get("imageLinks") {
            let best = ["large", "medium", "thumbnail", "smallThumbnail"]
                .iter()
                .find_map(|key| string_field(links, key));
            if let Some(url) = best {
                let url = https_ify(&url);
                let zoom0 = google_zoom0(&url);
                cover_url = Some(zoom0.clone());
                for candidate in [zoom0, url] {
                    if !cover_candidates.iter().any(|(u, _)| *u == candidate) {
                        cover_candidates.push((candidate, "Google Books".to_string()));
                    }
                }
            }
        }
        let has_cover = cover_url.is_some();
        let has_summary = comments.is_some();
        out.push(SourceResult {
            source: "googlebooks",
            source_label: "Google Books",
            title,
            author,
            series: None,
            series_index: None,
            tags,
            rating,
            publisher: string_field(info, "publisher"),
            pubdate,
            year,
            language,
            isbn,
            all_isbns,
            identifiers,
            comments,
            cover_url,
            cover_candidates,
            source_rank: rank,
            has_cover,
            has_summary,
        });
    }
    out
}

fn first_string(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(|v| {
            v.as_str().map(str::to_string).or_else(|| {
                v.as_array()
                    .and_then(|a| a.iter().find_map(Value::as_str))
                    .map(str::to_string)
            })
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn string_list(value: &Value, key: &str) -> Vec<String> {
    match value.get(key) {
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() {
                Vec::new()
            } else {
                vec![t.to_string()]
            }
        }
        Some(Value::Array(list)) => list
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

/// Parse an Open Library `/search.json` response into raw source results.
pub fn parse_open_library(body: &str) -> Vec<SourceResult> {
    let Ok(json) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let docs = json
        .get("docs")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();
    for (rank, doc) in docs.iter().enumerate() {
        let title = string_field(doc, "title").unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let title = match string_field(doc, "subtitle") {
            Some(sub) => format!("{title}: {sub}"),
            None => title,
        };
        let authors = string_list(doc, "author_name");
        let author = if authors.is_empty() {
            "Unknown author".to_string()
        } else {
            authors.join(" & ")
        };
        let publisher = first_string(doc, "publisher");
        let dates: Vec<String> = string_list(doc, "publish_date")
            .iter()
            .filter_map(|d| util::date_string(d))
            .collect();
        let earliest = dates.into_iter().min();
        let first_year = doc
            .get("first_publish_year")
            .and_then(Value::as_i64)
            .map(|y| y as i32);
        let pubdate = earliest.or_else(|| first_year.map(|y| y.to_string()));
        let year = first_year.or_else(|| pubdate.as_deref().and_then(util::year_from_pubdate));
        let language = pick_language(string_list(doc, "language"));
        let tags: Vec<String> = util::clean_subjects(&string_list(doc, "subject"));
        let mut all_isbns: Vec<String> = Vec::new();
        for raw in string_list(doc, "isbn") {
            if let Some(clean) = util::clean_isbn(&raw) {
                if !all_isbns.contains(&clean) {
                    all_isbns.push(clean);
                }
            }
        }
        let isbn = all_isbns
            .iter()
            .find(|i| i.len() == 13)
            .or_else(|| all_isbns.first())
            .cloned();
        let mut identifiers = BTreeMap::new();
        if let Some(key) = string_field(doc, "key") {
            if let Some(id) = key.strip_prefix("/works/") {
                identifiers.insert("openlibrary".to_string(), id.to_string());
            }
        }
        let edition_key = string_field(doc, "cover_edition_key");
        if let Some(key) = &edition_key {
            identifiers.insert("openlibrary_edition".to_string(), key.clone());
        }
        if let Some(value) = &isbn {
            identifiers.insert("isbn".to_string(), value.clone());
        }
        let rating = doc
            .get("ratings_average")
            .and_then(Value::as_f64)
            .filter(|r| *r > 0.0 && *r <= 5.0)
            .map(|r| r as f32);
        let mut cover_candidates: Vec<(String, String)> = Vec::new();
        if let Some(cover_id) = doc.get("cover_i").and_then(Value::as_i64) {
            cover_candidates.push((
                format!("https://covers.openlibrary.org/b/id/{cover_id}-L.jpg"),
                "Open Library".to_string(),
            ));
        }
        if let Some(key) = &edition_key {
            cover_candidates.push((
                format!("https://covers.openlibrary.org/b/olid/{key}-L.jpg?default=false"),
                "Open Library (Edition)".to_string(),
            ));
        }
        if let Some(value) = &isbn {
            cover_candidates.push((
                format!("https://covers.openlibrary.org/b/isbn/{value}-L.jpg?default=false"),
                "Open Library (ISBN)".to_string(),
            ));
        }
        let cover_url = cover_candidates.first().map(|(url, _)| url.clone());
        let has_cover = cover_url.is_some();
        out.push(SourceResult {
            source: "openlibrary",
            source_label: "Open Library",
            title,
            author,
            series: None,
            series_index: None,
            tags,
            rating,
            publisher,
            pubdate,
            year,
            language,
            isbn,
            all_isbns,
            identifiers,
            comments: None,
            cover_url,
            cover_candidates,
            source_rank: rank,
            has_cover,
            has_summary: false,
        });
    }
    out
}

/// Parse an Internet Archive advancedsearch JSON response into raw source results.
pub fn parse_internet_archive(body: &str) -> Vec<SourceResult> {
    let Ok(json) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let docs = json
        .get("response")
        .and_then(|r| r.get("docs"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();
    for (rank, doc) in docs.iter().enumerate() {
        let identifier = string_field(doc, "identifier").unwrap_or_default();
        if identifier.is_empty() {
            continue;
        }
        let title = string_field(doc, "title").unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let authors = string_list(doc, "creator");
        let author = if authors.is_empty() {
            "Unknown author".to_string()
        } else {
            authors
                .iter()
                .map(|a| display_author(a))
                .collect::<Vec<_>>()
                .join(" & ")
        };
        let publisher = first_string(doc, "publisher");
        let raw_date = first_string(doc, "date");
        let pubdate = raw_date.as_deref().and_then(util::date_string);
        let year = pubdate
            .as_deref()
            .and_then(util::year_from_pubdate)
            .or_else(|| raw_date.as_deref().and_then(util::year_from_date));
        let language = pick_language(string_list(doc, "language"));
        let tags = util::clean_subjects(&string_list(doc, "subject"));
        let description = first_string(doc, "description").map(|d| util::strip_html(&d));
        let comments = description.filter(|c| !c.is_empty());
        let mut all_isbns: Vec<String> = Vec::new();
        for raw in string_list(doc, "isbn") {
            if let Some(clean) = util::clean_isbn(&raw) {
                if !all_isbns.contains(&clean) {
                    all_isbns.push(clean);
                }
            }
        }
        let isbn = all_isbns
            .iter()
            .find(|i| i.len() == 13)
            .or_else(|| all_isbns.first())
            .cloned();
        let mut identifiers = BTreeMap::new();
        identifiers.insert("internetarchive".to_string(), identifier.clone());
        if let Some(value) = &isbn {
            identifiers.insert("isbn".to_string(), value.clone());
        }
        let cover_url = format!("https://archive.org/services/img/{identifier}");
        let has_summary = comments.is_some();
        out.push(SourceResult {
            source: "internetarchive",
            source_label: "Internet Archive",
            title,
            author,
            series: None,
            series_index: None,
            tags,
            rating: None,
            publisher,
            pubdate,
            year,
            language,
            isbn,
            all_isbns,
            identifiers,
            comments,
            cover_url: Some(cover_url.clone()),
            cover_candidates: vec![(cover_url, "Internet Archive".to_string())],
            source_rank: rank,
            has_cover: true,
            has_summary,
        });
    }
    out
}

// ---------------------------------------------------------------------------
// Validation, ranking and merging
// ---------------------------------------------------------------------------

pub struct QueryCtx {
    isbn: Option<String>,
    title: String,
    tokens: HashSet<String>,
}

impl QueryCtx {
    fn from_meta(meta: &BookMeta) -> Self {
        let mut tokens = check_tokens(&title_tokens(&meta.title));
        tokens.extend(check_tokens(&author_tokens(&meta.author)));
        Self {
            isbn: query_isbn(meta),
            title: meta.title.clone(),
            tokens,
        }
    }
}

fn validate_results(results: Vec<SourceResult>, query: &QueryCtx) -> Vec<SourceResult> {
    results
        .into_iter()
        .filter(|result| {
            if let Some(isbn) = query.isbn.as_deref() {
                result.all_isbns.iter().any(|i| i == isbn)
                    || result.isbn.as_deref() == Some(isbn)
                    || result.identifiers.get("isbn").map(String::as_str) == Some(isbn)
            } else if !query.tokens.is_empty() {
                let candidate = result_check_tokens(result);
                query.tokens.iter().all(|tok| candidate.contains(tok))
            } else {
                true
            }
        })
        .collect()
}

fn all_fields_filled(result: &SourceResult) -> bool {
    let base = !result.title.trim().is_empty()
        && !result.author.trim().is_empty()
        && result.publisher.is_some()
        && result.pubdate.is_some()
        && result.language.is_some()
        && result.isbn.is_some()
        && !result.tags.is_empty();
    if result.source == "googlebooks" {
        base && result.comments.is_some()
    } else {
        base
    }
}

fn comments_band(comments: &Option<String>) -> i32 {
    let len = comments.as_deref().unwrap_or("").trim().chars().count();
    if len == 0 {
        -1
    } else {
        (len as f32).log(1.1).floor() as i32
    }
}

fn rank_score(result: &SourceResult, query: &QueryCtx) -> (u8, u8, u8, u8, u8, i32, u8, usize) {
    let same_identifier = if let Some(isbn) = query.isbn.as_deref() {
        if result.all_isbns.iter().any(|i| i == isbn) || result.isbn.as_deref() == Some(isbn) {
            1
        } else {
            2
        }
    } else {
        2
    };
    // Google's cached cover URL is unreliable in calibre's ranking (neutral).
    let cover_score = if result.source == "openlibrary" || result.source == "internetarchive" {
        if result.has_cover {
            1
        } else {
            2
        }
    } else {
        2
    };
    let all_fields = if all_fields_filled(result) { 1 } else { 2 };
    let language_mismatch = match result.language.as_deref() {
        Some(lang) if lang != "en" => 2,
        _ => 1,
    };
    let title_mismatch = if cleanup_title(&query.title) == cleanup_title(&result.title) {
        1
    } else {
        2
    };
    let comments_score = -comments_band(&result.comments);
    (
        same_identifier,
        title_mismatch,
        language_mismatch,
        cover_score,
        all_fields,
        comments_score,
        source_priority(result.source),
        result.source_rank,
    )
}

fn source_priority(source: &str) -> u8 {
    match source {
        "googlebooks" => 1,
        "openlibrary" => 2,
        _ => 3,
    }
}

/// Lower is better. Title and language fit dominate; fields and source order
/// only break ties between otherwise comparable records.
fn candidate_relevance(result: &SourceResult, query: &QueryCtx) -> u32 {
    let (
        same_identifier,
        title_mismatch,
        language_mismatch,
        cover_score,
        all_fields,
        comments_score,
        source_prio,
        source_rank,
    ) = rank_score(result, query);
    let mut score: u32 = 0;
    if query.isbn.is_some() && same_identifier != 1 {
        score += 200_000;
    }
    if title_mismatch != 1 {
        score += 100_000;
    }
    if language_mismatch != 1 {
        score += 50_000;
    }
    if cover_score != 1 {
        score += 10_000;
    }
    if all_fields != 1 {
        score += 5_000;
    }
    score += match comments_score {
        0 => 0,
        -1 => 500,
        -2 => 1_000,
        _ => 2_000,
    };
    score += (source_prio as u32) * 1_000;
    score += (source_rank.min(100) as u32) * 5;
    score
}

fn rank_results(results: Vec<SourceResult>, query: &QueryCtx) -> Vec<SourceResult> {
    let mut results = results;
    results.sort_by_key(|result| rank_score(result, query));
    results
}

fn group_key(result: &SourceResult) -> String {
    if let Some(isbn) = result
        .isbn
        .as_deref()
        .or_else(|| result.identifiers.get("isbn").map(String::as_str))
    {
        return format!("isbn:{isbn}");
    }
    let first_author = author_tokens(&result.author)
        .into_iter()
        .next()
        .unwrap_or_default()
        .to_lowercase();
    format!("ta:{}|{}", cleanup_title(&result.title), first_author)
}

fn pick_shortest<F>(
    group: &[SourceResult],
    getter: F,
    field: &str,
    field_sources: &mut BTreeMap<String, String>,
) -> Option<String>
where
    F: Fn(&SourceResult) -> Option<String>,
{
    let mut best: Option<(usize, usize, String)> = None;
    for (index, result) in group.iter().enumerate() {
        let Some(value) = getter(result) else {
            continue;
        };
        let value = value.trim().to_string();
        if value.is_empty() {
            continue;
        }
        let len = value.chars().count();
        if best
            .as_ref()
            .map(|(best_len, _, _)| len < *best_len)
            .unwrap_or(true)
        {
            best = Some((len, index, value));
        }
    }
    best.map(|(_, index, value)| {
        field_sources.insert(field.to_string(), group[index].source_label.to_string());
        value
    })
}

fn pick_longest<F>(
    group: &[SourceResult],
    getter: F,
    field: &str,
    field_sources: &mut BTreeMap<String, String>,
) -> Option<String>
where
    F: Fn(&SourceResult) -> Option<String>,
{
    let mut best: Option<(usize, usize, String)> = None;
    for (index, result) in group.iter().enumerate() {
        let Some(value) = getter(result) else {
            continue;
        };
        let value = value.trim().to_string();
        if value.is_empty() {
            continue;
        }
        let len = value.chars().count();
        if best
            .as_ref()
            .map(|(best_len, _, _)| len > *best_len)
            .unwrap_or(true)
        {
            best = Some((len, index, value));
        }
    }
    best.map(|(_, index, value)| {
        field_sources.insert(field.to_string(), group[index].source_label.to_string());
        value
    })
}

fn merge_group(group: &[SourceResult], query: &QueryCtx) -> Candidate {
    let mut field_sources: BTreeMap<String, String> = BTreeMap::new();
    let title = pick_shortest(
        group,
        |r| Some(r.title.clone()),
        "title",
        &mut field_sources,
    )
    .unwrap_or_else(|| "Unknown".to_string());
    let author = pick_longest(
        group,
        |r| Some(r.author.clone()),
        "author",
        &mut field_sources,
    )
    .unwrap_or_else(|| "Unknown author".to_string());
    let publisher = pick_shortest(
        group,
        |r| r.publisher.clone(),
        "publisher",
        &mut field_sources,
    );
    let language = pick_shortest(
        group,
        |r| r.language.clone(),
        "language",
        &mut field_sources,
    );
    let series = pick_longest(group, |r| r.series.clone(), "series", &mut field_sources);
    let series_index = series.as_ref().and_then(|name| {
        group
            .iter()
            .find(|r| r.series.as_deref() == Some(name.as_str()) && r.series_index.is_some())
            .and_then(|r| r.series_index)
    });
    // Fewest tags (calibre `fewer_tags=True`), tie-break by first result.
    let mut chosen_tags: Vec<String> = Vec::new();
    let mut tags_source: Option<&str> = None;
    for result in group {
        if result.tags.is_empty() {
            continue;
        }
        if chosen_tags.is_empty() || result.tags.len() < chosen_tags.len() {
            chosen_tags = result.tags.clone();
            tags_source = Some(result.source_label);
        }
    }
    if let Some(label) = tags_source {
        field_sources.insert("tags".to_string(), label.to_string());
    }
    let chosen_tags: Vec<String> = chosen_tags.into_iter().take(20).collect();

    let mut ratings: Vec<f32> = group
        .iter()
        .filter_map(|r| r.rating)
        .filter(|r| *r > 0.0 && *r <= 5.0)
        .collect();
    let rating = if ratings.is_empty() {
        None
    } else {
        let avg: f32 = ratings.iter().sum::<f32>() / ratings.len() as f32;
        let rounded = (avg * 2.0).round() / 2.0;
        let contributors: Vec<&str> = group
            .iter()
            .filter(|r| r.rating.is_some())
            .map(|r| r.source_label)
            .collect();
        let label = if contributors.len() > 1 {
            "Average".to_string()
        } else {
            contributors.first().copied().unwrap_or("").to_string()
        };
        field_sources.insert("rating".to_string(), label);
        ratings.clear();
        Some(rounded)
    };

    let pubdate = group
        .iter()
        .filter_map(|r| r.pubdate.as_deref())
        .filter(|d| util::valid_pubdate(d))
        .min()
        .map(|d| {
            let label = group
                .iter()
                .find(|r| r.pubdate.as_deref() == Some(d))
                .map(|r| r.source_label)
                .unwrap_or("");
            field_sources.insert("pubdate".to_string(), label.to_string());
            d.to_string()
        });
    let year = pubdate
        .as_deref()
        .and_then(util::year_from_pubdate)
        .or_else(|| group.iter().filter_map(|r| r.year).min());

    let mut identifiers: BTreeMap<String, String> = BTreeMap::new();
    let mut identifiers_source: Option<&str> = None;
    for result in group {
        for (key, value) in &result.identifiers {
            if !identifiers.contains_key(key) {
                identifiers.insert(key.clone(), value.clone());
                if identifiers_source.is_none() {
                    identifiers_source = Some(result.source_label);
                }
            }
        }
    }
    let isbn = identifiers
        .get("isbn")
        .cloned()
        .or_else(|| group.iter().find_map(|r| r.isbn.clone()));
    if let Some(value) = &isbn {
        identifiers
            .entry("isbn".to_string())
            .or_insert_with(|| value.clone());
    }
    if let Some(label) = identifiers_source {
        field_sources.insert("identifiers".to_string(), label.to_string());
    }

    let comments = pick_longest(
        group,
        |r| r.comments.clone(),
        "comments",
        &mut field_sources,
    );
    let mut sources: Vec<String> = Vec::new();
    for result in group {
        let label = result.source_label.to_string();
        if !sources.contains(&label) {
            sources.push(label);
        }
    }
    let cover_url = group.iter().find_map(|r| {
        r.cover_url
            .clone()
            .or_else(|| r.cover_candidates.first().map(|(u, _)| u.clone()))
    });
    let has_cover = group.iter().any(|r| r.has_cover) || cover_url.is_some();
    let has_summary = comments.is_some() || group.iter().any(|r| r.has_summary);
    let relevance = group
        .iter()
        .map(|r| candidate_relevance(r, query))
        .min()
        .unwrap_or(u32::MAX);
    let _ = query;
    Candidate {
        title,
        author,
        year,
        source: group
            .first()
            .map(|r| r.source.to_string())
            .unwrap_or_else(|| "merged".to_string()),
        tags: chosen_tags,
        publisher,
        language,
        isbn,
        series,
        series_index,
        rating,
        pubdate,
        comments,
        identifiers,
        cover_url,
        cover_preview: None,
        sources,
        field_sources,
        has_cover,
        has_summary,
        relevance,
    }
}

/// Group results by ISBN (or title+first author) and merge each group like calibre.
pub fn merge_results(results: &[SourceResult], query: &QueryCtx) -> Vec<Candidate> {
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Vec<SourceResult>> = HashMap::new();
    for result in results {
        let key = group_key(result);
        if !groups.contains_key(&key) {
            order.push(key.clone());
        }
        groups.entry(key).or_default().push(result.clone());
    }
    let mut candidates: Vec<Candidate> = order
        .into_iter()
        .filter_map(|key| groups.remove(&key))
        .map(|group| merge_group(&group, query))
        .collect();
    candidates.sort_by(|a, b| {
        (a.relevance, source_rank_of(a))
            .cmp(&(b.relevance, source_rank_of(b)))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    candidates.truncate(5);
    candidates
}

fn source_rank_of(candidate: &Candidate) -> u32 {
    candidate.relevance
}

// ---------------------------------------------------------------------------
// Cover candidates
// ---------------------------------------------------------------------------

fn md5_hex(bytes: &[u8]) -> String {
    let mut hasher = Md5::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Download every cover candidate URL, validate it, build previews and rank by area.
pub fn collect_cover_options(
    results: &[SourceResult],
    client: &dyn HttpClient,
) -> Vec<CoverOption> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut urls: Vec<(String, String, &'static str)> = Vec::new();
    for result in results {
        for (url, label) in &result.cover_candidates {
            if seen.insert(url.clone()) {
                urls.push((url.clone(), label.clone(), result.source));
            }
        }
    }
    // Download candidate covers in parallel so a slow provider cannot stall the dialog.
    let attempts: Vec<(String, String, &'static str)> = urls.into_iter().take(8).collect();
    let collected: Vec<(CoverOption, String)> = std::thread::scope(|scope| {
        let handles: Vec<_> = attempts
            .into_iter()
            .map(|(url, label, source)| {
                scope.spawn(move || -> Option<(CoverOption, String)> {
                    let bytes = client.get_bytes(&url).ok()?;
                    if source == "googlebooks"
                        && GOOGLE_DUMMY_MD5.contains(&md5_hex(&bytes).as_str())
                    {
                        return None;
                    }
                    let (_preview, width, height) = crate::covers::image_data_url(&bytes, 240)?;
                    if width < 50 || height < 50 {
                        return None;
                    }
                    let hash = md5_hex(&bytes);
                    // Keep the IPC payload small: the webview loads the cover from
                    // its remote URL instead of receiving a base64 preview.
                    let preview = url.clone();
                    Some((
                        CoverOption {
                            source: source.to_string(),
                            label,
                            url,
                            width,
                            height,
                            preview,
                        },
                        hash,
                    ))
                })
            })
            .collect();
        handles
            .into_iter()
            .filter_map(|handle| handle.join().ok().flatten())
            .collect()
    });
    let mut seen: HashSet<String> = HashSet::new();
    let mut options: Vec<CoverOption> = Vec::new();
    for (option, hash) in collected {
        if seen.insert(hash) {
            options.push(option);
        }
    }
    options.sort_by(|a, b| {
        (b.width as u64 * b.height as u64)
            .cmp(&(a.width as u64 * a.height as u64))
            .then_with(|| a.url.cmp(&b.url))
    });
    options.truncate(5);
    options
}

// ---------------------------------------------------------------------------
// Fetch orchestration
// ---------------------------------------------------------------------------

fn fetch_source(query: &QueryCtx, make_url: fn(&BookMeta) -> String, meta: &BookMeta) -> String {
    let _ = query;
    make_url(meta)
}

/// Run every enabled source, validate, rank, merge, and build cover candidates.
pub fn fetch_outcome(
    meta: &BookMeta,
    client: &dyn HttpClient,
    policy: &FetchPolicy,
    throttle: &Mutex<HashMap<String, Instant>>,
    sources: &MetadataSources,
) -> Result<FetchOutcome> {
    fetch_outcome_with_key(meta, client, policy, throttle, sources, None)
}

/// Same as `fetch_outcome` with an optional Google Books API key.
pub fn fetch_outcome_with_key(
    meta: &BookMeta,
    client: &dyn HttpClient,
    policy: &FetchPolicy,
    throttle: &Mutex<HashMap<String, Instant>>,
    sources: &MetadataSources,
    google_api_key: Option<&str>,
) -> Result<FetchOutcome> {
    if !sources.google_books && !sources.open_library && !sources.internet_archive {
        return Err(CoreError::Metadata(
            "enable a metadata source in Settings".to_string(),
        ));
    }
    let query = QueryCtx::from_meta(meta);
    let has_query = query.isbn.is_some()
        || !title_tokens(&meta.title).is_empty()
        || !author_tokens(&meta.author).is_empty();
    if !has_query {
        return Err(CoreError::Metadata(
            "not enough metadata to search: add a title, author or ISBN".to_string(),
        ));
    }
    let mut errors: Vec<SourceFailure> = Vec::new();
    let mut all: Vec<SourceResult> = Vec::new();

    if sources.google_books {
        let url = google_books_url(meta, google_api_key);
        match get_with_retry(client, &url, policy, throttle) {
            Ok(body) => {
                let parsed = parse_google_books(&body);
                let validated = validate_results(parsed, &query);
                let ranked = rank_results(validated, &query);
                all.extend(ranked);
            }
            Err(error) => errors.push(SourceFailure {
                source: "Google Books".to_string(),
                message: error,
            }),
        }
    }
    if sources.open_library {
        let url = fetch_source(&query, open_library_url, meta);
        match get_with_retry(client, &url, policy, throttle) {
            Ok(body) => {
                let parsed = parse_open_library(&body);
                let validated = validate_results(parsed, &query);
                let ranked = rank_results(validated, &query);
                all.extend(ranked);
            }
            Err(error) => errors.push(SourceFailure {
                source: "Open Library".to_string(),
                message: error,
            }),
        }
    }

    if sources.internet_archive {
        let url = internet_archive_url(meta);
        match get_with_retry(client, &url, policy, throttle) {
            Ok(body) => {
                let parsed = parse_internet_archive(&body);
                let validated = validate_results(parsed, &query);
                let ranked = rank_results(validated, &query);
                all.extend(ranked);
            }
            Err(error) => errors.push(SourceFailure {
                source: "Internet Archive".to_string(),
                message: error,
            }),
        }
    }

    let covers = if all.is_empty() {
        Vec::new()
    } else {
        // Covers must describe this book, not sequels or other titles that share a
        // token with the query (e.g. "Dune Messiah" when fetching "Dune").
        let wanted = cleanup_title(&meta.title);
        let exact: Vec<SourceResult> = all
            .iter()
            .filter(|r| cleanup_title(&r.title) == wanted)
            .cloned()
            .collect();
        if exact.is_empty() {
            collect_cover_options(&all, client)
        } else {
            collect_cover_options(&exact, client)
        }
    };
    let candidates = merge_results(&all, &query);
    Ok(FetchOutcome {
        candidates,
        covers,
        errors,
    })
}

/// Wrapper that returns merged candidates with the default (both-sources) configuration.
pub fn fetch_candidates_with_policy(
    meta: &BookMeta,
    client: &dyn HttpClient,
    policy: &FetchPolicy,
    throttle: &Mutex<HashMap<String, Instant>>,
) -> Result<Vec<Candidate>> {
    let outcome = fetch_outcome(meta, client, policy, throttle, &MetadataSources::default())?;
    if !outcome.candidates.is_empty() {
        return Ok(outcome.candidates);
    }
    if !outcome.errors.is_empty() {
        let detail = outcome
            .errors
            .iter()
            .map(|e| format!("{}: {}", e.source, e.message))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(CoreError::Metadata(format!(
            "metadata fetch failed: {detail}"
        )));
    }
    Err(CoreError::Metadata(
        "no metadata candidates found".to_string(),
    ))
}

/// Convenience wrapper used by tests and single-shot callers.
pub fn fetch_candidates(meta: &BookMeta, client: &dyn HttpClient) -> Result<Vec<Candidate>> {
    let throttle = Mutex::new(HashMap::new());
    fetch_candidates_with_policy(meta, client, &FetchPolicy::instant(), &throttle)
}

/// Attach a small `data:` preview to candidates (legacy helper kept for tests).
pub fn preview_data_url(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() || bytes.len() > 200 * 1024 {
        return None;
    }
    let mime = if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else {
        return None;
    };
    Some(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}
