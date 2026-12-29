//! U5: metadata candidate fetch parsing and fallback.

use calibre_lite_core::metadata_fetch::{
    fetch_candidates, google_books_url, open_library_url, parse_google_books, parse_open_library,
    HttpClient,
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
