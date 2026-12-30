//! U5: metadata candidate fetch parsing and fallback.

use calibre_lite_core::metadata_fetch::{
    fetch_candidates, fetch_candidates_with_policy, google_books_url, open_library_url,
    parse_google_books, parse_open_library, FetchPolicy, HttpClient,
};
use calibre_lite_core::{BookMeta, CoreError};

const OL_JSON: &str = r#"{
  "numFound": 3,
  "docs": [
    {"title": "The Sample Book", "author_name": ["Ada Author"], "first_publish_year": 1921},
    {"title": "Sample Book: Second", "author_name": ["Ada Author"], "first_publish_year": 1950},
    {"title": "Third Title", "author_name": ["Other Author"], "first_publish_year": 1999}
  ]
}"#;

const GB_JSON: &str = r#"{
  "items": [
    {"volumeInfo": {"title": "Google Candidate", "authors": ["Grace Writer"], "publishedDate": "2004-05-01"}},
    {"volumeInfo": {"title": "Second Google", "authors": ["Grace Writer"], "publishedDate": "2011"}}
  ]
}"#;

struct MockHttp {
    ol: Result<&'static str, &'static str>,
    gb: Result<&'static str, &'static str>,
}

impl HttpClient for MockHttp {
    fn get(&self, url: &str) -> Result<String, String> {
        if url.contains("openlibrary.org") {
            self.ol.map(str::to_string).map_err(str::to_string)
        } else {
            self.gb.map(str::to_string).map_err(str::to_string)
        }
    }

    fn get_bytes(&self, _url: &str) -> Result<Vec<u8>, String> {
        Err("no preview bytes in this mock".to_string())
    }
}

/// A mock that also serves a tiny PNG for `-M.jpg` preview URLs.
struct PreviewHttp {
    ol: &'static str,
    png: Vec<u8>,
}

impl HttpClient for PreviewHttp {
    fn get(&self, url: &str) -> Result<String, String> {
        if url.contains("openlibrary.org") {
            Ok(self.ol.to_string())
        } else {
            Err("google disabled".to_string())
        }
    }

    fn get_bytes(&self, url: &str) -> Result<Vec<u8>, String> {
        if url.ends_with("-M.jpg") {
            Ok(self.png.clone())
        } else {
            Err("not found".to_string())
        }
    }
}

fn tiny_png() -> Vec<u8> {
    vec![
        0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D,
    ]
}

const OL_WITH_COVER: &str = r#"{
  "docs": [
    {"title": "Covered Book", "author_name": ["Ada Author"], "first_publish_year": 1921, "cover_i": 12345},
    {"title": "No Cover Book", "author_name": ["Ada Author"], "first_publish_year": 1950}
  ]
}"#;

const GB_WITH_COVER: &str = r#"{
  "items": [
    {"volumeInfo": {"title": "Google Covered", "authors": ["Grace Writer"],
      "imageLinks": {"thumbnail": "http://books.google.com/books/content?id=abc&zoom=1"}}}
  ]
}"#;

#[test]
fn open_library_cover_i_becomes_a_cover_url() {
    let c = parse_open_library(OL_WITH_COVER);
    assert_eq!(
        c[0].cover_url.as_deref(),
        Some("https://covers.openlibrary.org/b/id/12345-L.jpg")
    );
    assert!(c[0].cover_preview.is_none());
    assert_eq!(c[1].cover_url, None);
}

#[test]
fn google_books_thumbnail_is_upgraded_to_https() {
    let c = parse_google_books(GB_WITH_COVER);
    assert_eq!(
        c[0].cover_url.as_deref(),
        Some("https://books.google.com/books/content?id=abc&zoom=1")
    );
}

#[test]
fn fetch_inlines_a_small_cover_preview_as_a_data_url() {
    let http = PreviewHttp {
        ol: OL_WITH_COVER,
        png: tiny_png(),
    };
    let found = fetch_candidates(&meta(), &http).unwrap();
    assert_eq!(found.len(), 2);
    let preview = found[0]
        .cover_preview
        .as_deref()
        .expect("preview for covered candidate");
    assert!(
        preview.starts_with("data:image/png;base64,"),
        "got {preview}"
    );
    assert!(found[1].cover_preview.is_none());
}

#[test]
fn a_failed_preview_never_fails_the_fetch() {
    let http = PreviewHttp {
        ol: OL_WITH_COVER,
        png: vec![],
    };
    let found = fetch_candidates(&meta(), &http).unwrap();
    assert_eq!(found.len(), 2);
    assert!(found[0].cover_preview.is_none());
}

fn meta() -> BookMeta {
    BookMeta::new("The Sample Book", "Ada Author")
}

#[test]
fn urls_are_percent_encoded() {
    let m = BookMeta::new("A B", "C D");
    assert_eq!(
        open_library_url(&m),
        "https://openlibrary.org/search.json?q=A%20B%20C%20D&limit=3"
    );
    assert_eq!(
        google_books_url(&m),
        "https://www.googleapis.com/books/v1/volumes?q=A%20B%20C%20D&maxResults=3"
    );
}

#[test]
fn open_library_json_yields_three_candidates() {
    let c = parse_open_library(OL_JSON);
    assert_eq!(c.len(), 3);
    assert_eq!(c[0].title, "The Sample Book");
    assert_eq!(c[0].author, "Ada Author");
    assert_eq!(c[0].year, Some(1921));
    assert_eq!(c[0].source, "openlibrary");
}

#[test]
fn google_books_json_parses_year_from_published_date() {
    let c = parse_google_books(GB_JSON);
    assert_eq!(c.len(), 2);
    assert_eq!(c[0].author, "Grace Writer");
    assert_eq!(c[0].year, Some(2004));
    assert_eq!(c[1].year, Some(2011));
}

#[test]
fn fetch_prefers_open_library() {
    let client = MockHttp {
        ol: Ok(OL_JSON),
        gb: Ok(GB_JSON),
    };
    let c = fetch_candidates(&meta(), &client).unwrap();
    assert_eq!(c[0].source, "openlibrary");
}

#[test]
fn empty_open_library_falls_back_to_google_books() {
    let client = MockHttp {
        ol: Ok(r#"{"docs": []}"#),
        gb: Ok(GB_JSON),
    };
    let c = fetch_candidates(&meta(), &client).unwrap();
    assert_eq!(c[0].source, "googlebooks");
    assert_eq!(c[0].title, "Google Candidate");
}

#[test]
fn open_library_error_falls_back_to_google_books() {
    let client = MockHttp {
        ol: Err("timed out"),
        gb: Ok(GB_JSON),
    };
    let c = fetch_candidates(&meta(), &client).unwrap();
    assert_eq!(c.len(), 2);
}

#[test]
fn both_sources_failing_is_a_typed_metadata_error() {
    let client = MockHttp {
        ol: Err("timeout"),
        gb: Err("dns failure"),
    };
    let err = fetch_candidates(&meta(), &client).expect_err("must fail");
    match err {
        CoreError::Metadata(msg) => {
            assert!(msg.contains("Open Library"));
            assert!(msg.contains("Google Books"));
        }
        other => panic!("expected Metadata error, got {other:?}"),
    }
}

#[test]
fn malformed_json_is_ignored_not_panicked() {
    assert!(parse_open_library("not json").is_empty());
    assert!(parse_google_books("{{{").is_empty());
}

const OL_EXTRA: &str = r#"{"docs": [{"title": "Rich Book", "author_name": ["Ada Author"],
  "first_publish_year": 1965, "subject": ["Fiction", "Space", "Fiction", "A", "B", "C"],
  "publisher": ["Acme Press", "Other"], "language": ["en"], "isbn": ["0000000000", "9783161484100"]}]}"#;

const GB_EXTRA: &str = r#"{"items": [{"volumeInfo": {"title": "Rich GBook", "authors": ["Grace Writer"],
  "publishedDate": "2004-05-01", "categories": ["Science", "Fiction"],
  "publisher": "GB Press", "language": "en",
  "industryIdentifiers": [
    {"type": "ISBN_10", "identifier": "316148410X"},
    {"type": "ISBN_13", "identifier": "9783161484100"}
  ]}}]}"#;

#[test]
fn open_library_extra_fields_are_parsed_and_capped() {
    let c = parse_open_library(OL_EXTRA);
    assert_eq!(c.len(), 1);
    let book = &c[0];
    assert_eq!(book.tags, vec!["Fiction", "Space", "A", "B", "C"]);
    assert_eq!(book.publisher.as_deref(), Some("Acme Press"));
    assert_eq!(book.language.as_deref(), Some("en"));
    assert_eq!(book.isbn.as_deref(), Some("9783161484100"));
    assert_eq!(book.year, Some(1965));
}

#[test]
fn google_books_extra_fields_prefer_isbn_13() {
    let c = parse_google_books(GB_EXTRA);
    assert_eq!(c.len(), 1);
    let book = &c[0];
    assert_eq!(book.tags, vec!["Science", "Fiction"]);
    assert_eq!(book.publisher.as_deref(), Some("GB Press"));
    assert_eq!(book.language.as_deref(), Some("en"));
    assert_eq!(book.isbn.as_deref(), Some("9783161484100"));
}

struct SeqHttp {
    replies: std::sync::Mutex<std::collections::VecDeque<Result<String, String>>>,
    calls: std::sync::atomic::AtomicUsize,
}

impl SeqHttp {
    fn new(replies: Vec<Result<String, String>>) -> Self {
        Self {
            replies: std::sync::Mutex::new(replies.into()),
            calls: std::sync::atomic::AtomicUsize::new(0),
        }
    }
    fn calls(&self) -> usize {
        self.calls.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl HttpClient for SeqHttp {
    fn get(&self, _url: &str) -> Result<String, String> {
        self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.replies
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Err("no scripted reply".to_string()))
    }
    fn get_bytes(&self, _url: &str) -> Result<Vec<u8>, String> {
        Err("no bytes".to_string())
    }
}

fn fast_retry_policy(max_retries: u32) -> FetchPolicy {
    FetchPolicy {
        min_interval: std::time::Duration::ZERO,
        max_retries,
        base_backoff: std::time::Duration::ZERO,
        max_backoff: std::time::Duration::ZERO,
    }
}

#[test]
fn rate_limited_open_library_is_retried_then_succeeds() {
    let meta = BookMeta::new("The Sample Book", "Ada Author");
    let client = SeqHttp::new(vec![
        Err("RATE_LIMITED:429:0".to_string()),
        Ok(OL_JSON.to_string()),
    ]);
    let throttle = std::sync::Mutex::new(std::collections::HashMap::new());
    let found = fetch_candidates_with_policy(&meta, &client, &fast_retry_policy(2), &throttle)
        .expect("second attempt succeeds");
    assert!(!found.is_empty());
    assert_eq!(client.calls(), 2);
}

#[test]
fn exhausted_rate_limit_reports_a_readable_error_after_retries() {
    let meta = BookMeta::new("The Sample Book", "Ada Author");
    let client = SeqHttp::new(vec![
        Err("RATE_LIMITED:429:0".to_string()),
        Err("RATE_LIMITED:429:0".to_string()),
        Err("RATE_LIMITED:429:0".to_string()),
        Err("RATE_LIMITED:429:0".to_string()),
        Err("RATE_LIMITED:429:0".to_string()),
        Err("RATE_LIMITED:429:0".to_string()),
    ]);
    let throttle = std::sync::Mutex::new(std::collections::HashMap::new());
    let err = fetch_candidates_with_policy(&meta, &client, &fast_retry_policy(2), &throttle)
        .unwrap_err()
        .to_string();
    assert!(err.contains("rate limiting"), "err: {err}");
    assert_eq!(client.calls(), 6); // 3 attempts for Open Library + 3 for Google Books
}
