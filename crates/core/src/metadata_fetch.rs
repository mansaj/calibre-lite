//! Candidate metadata from Open Library with a Google Books fallback.

use crate::error::{CoreError, Result};
use crate::types::{BookMeta, Candidate};
use crate::util::{self, percent_encode};
use base64::Engine;
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Small preview images are capped at this size to keep the dialog light.
const MAX_PREVIEW_BYTES: usize = 200 * 1024;

/// Small HTTP abstraction so tests inject recorded responses.
pub trait HttpClient: Sync {
    fn get(&self, url: &str) -> std::result::Result<String, String>;
    fn get_bytes(&self, url: &str) -> std::result::Result<Vec<u8>, String>;
}

/// Cover downloads are capped at the same 20 MB limit `apply_cover` enforces.
const MAX_COVER_BYTES: u64 = 20 * 1024 * 1024;

/// Per-request timeout so a stalled bibliographic server cannot hang the UI.
const FETCH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Real HTTP client backed by `ureq`.
pub struct UreqClient;

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(FETCH_TIMEOUT))
        .build()
        .new_agent()
}

impl HttpClient for UreqClient {
    fn get(&self, url: &str) -> std::result::Result<String, String> {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(FETCH_TIMEOUT))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let mut response = agent
            .get(url)
            .header("User-Agent", "calibre-lite/0.5")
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
        let mut response = agent()
            .get(url)
            .header("User-Agent", "calibre-lite/0.1")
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

/// Build the Open Library search URL for a book.
pub fn open_library_url(meta: &BookMeta) -> String {
    let q = percent_encode(format!("{} {}", meta.title, meta.author).trim());
    format!("https://openlibrary.org/search.json?q={q}&limit=3")
}

/// Build the Google Books search URL for a book.
pub fn google_books_url(meta: &BookMeta) -> String {
    let q = percent_encode(format!("{} {}", meta.title, meta.author).trim());
    format!("https://www.googleapis.com/books/v1/volumes?q={q}&maxResults=3")
}

/// Pacing and retry rules for bibliographic lookups.
#[derive(Debug, Clone, Copy)]
pub struct FetchPolicy {
    /// Minimum gap between search requests to the same host.
    pub min_interval: Duration,
    /// Extra attempts after a rate-limit or transient failure.
    pub max_retries: u32,
    pub base_backoff: Duration,
    pub max_backoff: Duration,
}

impl FetchPolicy {
    /// No waits, no retries: keeps unit tests fast.
    pub fn instant() -> Self {
        Self {
            min_interval: Duration::ZERO,
            max_retries: 0,
            base_backoff: Duration::ZERO,
            max_backoff: Duration::ZERO,
        }
    }

    /// Real-world policy: about one search per second per host, retry 429/503
    /// with exponential backoff (or the server's Retry-After when given).
    pub fn real() -> Self {
        Self {
            min_interval: Duration::from_millis(1100),
            max_retries: 3,
            base_backoff: Duration::from_millis(1000),
            max_backoff: Duration::from_secs(30),
        }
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

/// GET a JSON search URL with per-host pacing and retries on rate-limit responses.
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
                if !is_rate_limited(&error) || attempt >= policy.max_retries {
                    if is_rate_limited(&error) {
                        return Err(format!(
                            "{host} is rate limiting requests; try again in a moment"
                        ));
                    }
                    return Err(error);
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

/// Return up to three candidates: Open Library first, Google Books when it fails or is empty.
pub fn fetch_candidates(meta: &BookMeta, client: &dyn HttpClient) -> Result<Vec<Candidate>> {
    let throttle = Mutex::new(HashMap::new());
    fetch_candidates_with_policy(meta, client, &FetchPolicy::instant(), &throttle)
}

/// Same fetch with an explicit pacing/retry policy and shared per-host throttle state.
pub fn fetch_candidates_with_policy(
    meta: &BookMeta,
    client: &dyn HttpClient,
    policy: &FetchPolicy,
    throttle: &Mutex<HashMap<String, Instant>>,
) -> Result<Vec<Candidate>> {
    let mut ol_error: Option<String> = None;
    match get_with_retry(client, &open_library_url(meta), policy, throttle) {
        Ok(body) => {
            let found = parse_open_library(&body);
            if !found.is_empty() {
                return Ok(attach_previews(found, client));
            }
        }
        Err(e) => ol_error = Some(e),
    }

    match get_with_retry(client, &google_books_url(meta), policy, throttle) {
        Ok(body) => {
            let found = parse_google_books(&body);
            if !found.is_empty() {
                return Ok(attach_previews(found, client));
            }
            let ol_detail = match ol_error {
                Some(e) => format!("Open Library failed ({e})"),
                None => "Open Library returned no results".to_string(),
            };
            Err(CoreError::Metadata(format!(
                "no metadata candidates found: {ol_detail}; Google Books returned no results"
            )))
        }
        Err(gb_error) => Err(CoreError::Metadata(format!(
            "metadata fetch failed: Open Library: {}; Google Books: {gb_error}",
            ol_error.unwrap_or_else(|| "no results".to_string())
        ))),
    }
}

/// The small preview URL for a candidate's cover.
pub fn preview_url(candidate: &Candidate) -> Option<String> {
    let cover = candidate.cover_url.as_deref()?;
    if candidate.source == "openlibrary" && cover.ends_with("-L.jpg") {
        Some(format!("{}-M.jpg", cover.trim_end_matches("-L.jpg")))
    } else {
        Some(cover.to_string())
    }
}

fn preview_data_url(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() || bytes.len() > MAX_PREVIEW_BYTES {
        return None;
    }
    let ext = util::image_ext(bytes)?;
    let mime = match ext {
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "image/jpeg",
    };
    Some(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// Download each candidate's small cover and inline it as a `data:` URL.
fn attach_previews(mut candidates: Vec<Candidate>, client: &dyn HttpClient) -> Vec<Candidate> {
    let jobs: Vec<(usize, String)> = candidates
        .iter()
        .enumerate()
        .filter_map(|(i, c)| preview_url(c).map(|url| (i, url)))
        .collect();
    let results: Vec<(usize, Option<String>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = jobs
            .into_iter()
            .map(|(i, url)| {
                scope.spawn(move || {
                    let preview = client
                        .get_bytes(&url)
                        .ok()
                        .and_then(|b| preview_data_url(&b));
                    (i, preview)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("preview download thread"))
            .collect()
    });
    for (i, preview) in results {
        if preview.is_some() {
            candidates[i].cover_preview = preview;
        }
    }
    candidates
}

fn https_ify(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("http://") {
        format!("https://{rest}")
    } else {
        url.to_string()
    }
}

fn first_string(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(|v| {
            v.as_str().map(str::to_string).or_else(|| {
                v.as_array()
                    .and_then(|a| a.first())
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn string_list(value: &Value, key: &str, cap: usize) -> Vec<String> {
    let Some(list) = value.get(key).and_then(Value::as_array) else {
        return Vec::new();
    };
    util::clean_tags(list.iter().filter_map(Value::as_str).map(str::to_string))
        .into_iter()
        .take(cap)
        .collect()
}

/// Parse Open Library `/search.json` into candidates.
pub fn parse_open_library(body: &str) -> Vec<Candidate> {
    let Ok(json) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(docs) = json.get("docs").and_then(Value::as_array) {
        for doc in docs.iter().take(3) {
            let title = doc
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if title.is_empty() {
                continue;
            }
            let author = doc
                .get("author_name")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(Value::as_str)
                .unwrap_or("Unknown author");
            let year = doc
                .get("first_publish_year")
                .and_then(Value::as_i64)
                .map(|y| y as i32);
            let cover_url = doc
                .get("cover_i")
                .and_then(Value::as_i64)
                .map(|id| format!("https://covers.openlibrary.org/b/id/{id}-L.jpg"));
            let tags = string_list(doc, "subject", 5);
            let publisher = first_string(doc, "publisher");
            let language = first_string(doc, "language");
            let isbn = doc.get("isbn").and_then(Value::as_array).and_then(|list| {
                let cleaned: Vec<String> = list
                    .iter()
                    .filter_map(Value::as_str)
                    .filter_map(util::clean_isbn)
                    .collect();
                cleaned
                    .iter()
                    .find(|i| i.len() == 13)
                    .or_else(|| cleaned.first())
                    .cloned()
            });
            out.push(Candidate {
                title: title.to_string(),
                author: author.to_string(),
                year,
                source: "openlibrary".to_string(),
                tags,
                publisher,
                language,
                isbn,
                cover_url,
                cover_preview: None,
            });
        }
    }
    out
}

/// Parse Google Books `/volumes` JSON into candidates.
pub fn parse_google_books(body: &str) -> Vec<Candidate> {
    let Ok(json) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(items) = json.get("items").and_then(Value::as_array) {
        for item in items.iter().take(3) {
            let Some(info) = item.get("volumeInfo") else {
                continue;
            };
            let title = info
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if title.is_empty() {
                continue;
            }
            let author = info
                .get("authors")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(Value::as_str)
                .unwrap_or("Unknown author");
            let year = info
                .get("publishedDate")
                .and_then(Value::as_str)
                .and_then(|d| d.get(0..4))
                .and_then(|y| y.parse::<i32>().ok());
            let cover_url = info
                .get("imageLinks")
                .and_then(|links| {
                    links
                        .get("thumbnail")
                        .and_then(Value::as_str)
                        .or_else(|| links.get("smallThumbnail").and_then(Value::as_str))
                })
                .map(https_ify);
            let tags = string_list(info, "categories", 5);
            let publisher = info
                .get("publisher")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let language = info
                .get("language")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let isbn = info
                .get("industryIdentifiers")
                .and_then(Value::as_array)
                .and_then(|list| {
                    let mut isbn13: Option<String> = None;
                    let mut other: Option<String> = None;
                    for id in list {
                        let kind = id.get("type").and_then(Value::as_str).unwrap_or("");
                        let value = id.get("identifier").and_then(Value::as_str).unwrap_or("");
                        if let Some(clean) = util::clean_isbn(value) {
                            if kind == "ISBN_13" && clean.len() == 13 {
                                isbn13 = Some(clean);
                                break;
                            }
                            if other.is_none() {
                                other = Some(clean);
                            }
                        }
                    }
                    isbn13.or(other)
                });
            out.push(Candidate {
                title: title.to_string(),
                author: author.to_string(),
                year,
                source: "googlebooks".to_string(),
                tags,
                publisher,
                language,
                isbn,
                cover_url,
                cover_preview: None,
            });
        }
    }
    out
}
