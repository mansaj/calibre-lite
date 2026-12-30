//! Calibre-style metadata fetch: queries, validation, ranking, merging, covers.

use calibre_lite_core::metadata_fetch::{
    author_tokens, cleanup_title, collect_cover_options, fetch_candidates,
    fetch_candidates_with_policy, fetch_outcome, fetch_outcome_with_key, google_books_url,
    google_query, open_library_query, open_library_url, parse_google_books, parse_internet_archive,
    parse_open_library, title_tokens, FetchPolicy, HttpClient,
};
use calibre_lite_core::{BookMeta, MetadataSources};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const GOOGLE_JSON: &str = r#"{"items": [
  {"id": "g1", "volumeInfo": {
    "title": "The Sample Book", "subtitle": "A Novel",
    "authors": ["Ada Author", "Bob Writer"], "publisher": "Acme Press",
    "publishedDate": "1921-05-01", "description": "<p>A <b>great</b> book &amp; more.</p>",
    "categories": ["Fiction / Adventure", "Fiction"], "language": "en",
    "industryIdentifiers": [
      {"type": "ISBN_10", "identifier": "316148410X"},
      {"type": "ISBN_13", "identifier": "9783161484100"}
    ],
    "averageRating": 4.5,
    "imageLinks": {"thumbnail": "http://books.google.com/books/content?id=g1&zoom=1"}
  }}
]}"#;

const GOOGLE_OTHER_ISBN: &str = r#"{"items": [
  {"id": "g2", "volumeInfo": {
    "title": "The Sample Book", "authors": ["Ada Author"],
    "industryIdentifiers": [{"type": "ISBN_13", "identifier": "9780000000002"}]
  }},
  {"id": "g3", "volumeInfo": {
    "title": "The Sample Book", "authors": ["Ada Other"],
    "industryIdentifiers": [{"type": "ISBN_13", "identifier": "9783161484100"}],
    "description": "Longer summary text here", "publisher": "Acme Press"
  }}
]}"#;

const OL_JSON: &str = r#"{"docs": [
  {"key": "/works/OL123W", "title": "The Sample Book", "author_name": ["Ada Author"],
   "publisher": ["Acme Press", "Other"], "publish_date": ["1921", "1921-05-01"],
   "first_publish_year": 1921, "language": ["eng"],
   "subject": ["Fiction", "Adventure"], "isbn": ["316148410X", "9783161484100"],
   "cover_i": 12345, "cover_edition_key": "OL999M",
   "ratings_average": 4.0, "ratings_count": 2},
  {"key": "/works/OL999W", "title": "Different Book", "author_name": ["Someone Else"],
   "first_publish_year": 2001, "isbn": ["9780000000002"]}
]}"#;

struct ScriptedHttp {
    get_map: Mutex<HashMap<String, Result<String, String>>>,
    default_get: Result<String, String>,
    bytes_map: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    get_calls: AtomicUsize,
}

impl ScriptedHttp {
    fn new(default_get: Result<String, String>, bytes: Vec<(&str, Vec<u8>)>) -> Self {
        let mut map = HashMap::new();
        for (url, data) in bytes {
            map.insert(url.to_string(), data);
        }
        Self {
            get_map: Mutex::new(HashMap::new()),
            default_get,
            bytes_map: Arc::new(Mutex::new(map)),
            get_calls: AtomicUsize::new(0),
        }
    }
    fn with_get(self, url: &str, reply: Result<String, String>) -> Self {
        self.get_map.lock().unwrap().insert(url.to_string(), reply);
        self
    }
    fn calls(&self) -> usize {
        self.get_calls.load(Ordering::SeqCst)
    }
}

impl HttpClient for ScriptedHttp {
    fn get(&self, url: &str) -> Result<String, String> {
        self.get_calls.fetch_add(1, Ordering::SeqCst);
        if let Some(reply) = self.get_map.lock().unwrap().get(url) {
            return reply.clone();
        }
        self.default_get.clone()
    }
    fn get_bytes(&self, url: &str) -> Result<Vec<u8>, String> {
        self.bytes_map
            .lock()
            .unwrap()
            .get(url)
            .cloned()
            .ok_or_else(|| "no bytes".to_string())
    }
}

fn fast_policy(max_retries: u32) -> FetchPolicy {
    FetchPolicy {
        min_interval: std::time::Duration::ZERO,
        max_retries,
        base_backoff: std::time::Duration::ZERO,
        max_backoff: std::time::Duration::ZERO,
    }
}

fn meta(title: &str, author: &str) -> BookMeta {
    BookMeta::new(title, author)
}

fn meta_with_isbn(isbn: &str) -> BookMeta {
    let mut m = BookMeta::new("The Sample Book", "Ada Author");
    m.isbn = Some(isbn.to_string());
    m
}

fn throttle() -> Mutex<HashMap<String, std::time::Instant>> {
    Mutex::new(HashMap::new())
}

fn png_bytes(w: u32, h: u32) -> Vec<u8> {
    use image::ImageEncoder;
    let img = image::RgbImage::from_fn(w, h, |x, y| {
        image::Rgb([(x % 256) as u8, (y % 256) as u8, 100])
    });
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&img, w, h, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}

#[test]
fn title_and_author_tokens_match_calibre_rules() {
    let tokens = title_tokens("The Sample Book: A Novel (2020 Edition)");
    assert_eq!(tokens, vec!["Sample", "Book", "Novel"]);
    assert!(title_tokens("A").is_empty());
    assert_eq!(author_tokens("Author, Ada"), vec!["Ada", "Author"]);
    assert_eq!(author_tokens("Ada von Author"), vec!["Ada", "Author"]);
    assert_eq!(
        author_tokens("Ada Author & Bob Writer"),
        vec!["Ada", "Author"]
    );
    assert_eq!(cleanup_title("The Moon (Workbook)"), "moon");
}

#[test]
fn queries_use_isbn_first_then_calibre_tokens() {
    let with_isbn = meta_with_isbn("978-3-16-148410-0");
    assert_eq!(google_query(&with_isbn), "isbn:9783161484100");
    assert!(google_books_url(&with_isbn, None).contains("q=isbn%3A9783161484100"));
    assert!(open_library_url(&with_isbn).contains("q=isbn%3A9783161484100"));

    let plain = meta("The Sample Book: A Novel", "Author, Ada");
    assert_eq!(
        google_query(&plain),
        "intitle:Sample intitle:Book intitle:Novel inauthor:Ada inauthor:Author"
    );
    assert_eq!(
        open_library_query(&plain),
        "title:\"Sample Book Novel\" AND author:\"Ada Author\""
    );
}

#[test]
fn google_parser_reads_every_calibre_field() {
    let parsed = parse_google_books(GOOGLE_JSON);
    assert_eq!(parsed.len(), 1);
    let r = &parsed[0];
    assert_eq!(r.title, "The Sample Book: A Novel");
    assert_eq!(r.author, "Ada Author & Bob Writer");
    assert_eq!(r.publisher.as_deref(), Some("Acme Press"));
    assert_eq!(r.pubdate.as_deref(), Some("1921-05-01"));
    assert_eq!(r.year, Some(1921));
    assert_eq!(r.language.as_deref(), Some("en"));
    assert_eq!(r.tags, vec!["Fiction", "Adventure"]);
    assert_eq!(r.comments.as_deref(), Some("A great book & more."));
    assert_eq!(r.rating, Some(4.5));
    assert_eq!(r.isbn.as_deref(), Some("9783161484100"));
    assert_eq!(
        r.identifiers.get("isbn").map(String::as_str),
        Some("9783161484100")
    );
    assert_eq!(r.identifiers.get("google").map(String::as_str), Some("g1"));
    assert_eq!(
        r.cover_url.as_deref(),
        Some("https://books.google.com/books/content?id=g1&zoom=0")
    );
    assert!(r.has_cover && r.has_summary);
}

#[test]
fn open_library_parser_reads_every_calibre_field() {
    let parsed = parse_open_library(OL_JSON);
    assert_eq!(parsed.len(), 2);
    let r = &parsed[0];
    assert_eq!(r.title, "The Sample Book");
    assert_eq!(r.author, "Ada Author");
    assert_eq!(r.publisher.as_deref(), Some("Acme Press"));
    assert_eq!(r.pubdate.as_deref(), Some("1921"));
    assert_eq!(r.year, Some(1921));
    assert_eq!(r.language.as_deref(), Some("en"));
    assert_eq!(r.tags, vec!["Fiction", "Adventure"]);
    assert_eq!(r.rating, Some(4.0));
    assert_eq!(r.isbn.as_deref(), Some("9783161484100"));
    assert_eq!(
        r.identifiers.get("openlibrary").map(String::as_str),
        Some("OL123W")
    );
    assert_eq!(
        r.identifiers.get("openlibrary_edition").map(String::as_str),
        Some("OL999M")
    );
    assert!(r
        .cover_candidates
        .iter()
        .any(|(url, _)| url == "https://covers.openlibrary.org/b/id/12345-L.jpg"));
    assert!(r
        .cover_candidates
        .iter()
        .any(|(url, _)| url.contains("/isbn/9783161484100-L.jpg")));
    assert!(r.has_cover);
    assert!(!r.has_summary);
}

#[test]
fn validation_drops_wrong_isbn_and_token_mismatches() {
    let http = ScriptedHttp::new(Ok(GOOGLE_OTHER_ISBN.to_string()), vec![]);
    let out = fetch_outcome(
        &meta_with_isbn("9783161484100"),
        &http,
        &fast_policy(0),
        &throttle(),
        &MetadataSources {
            google_books: true,
            open_library: false,
            internet_archive: false,
        },
    )
    .unwrap();
    assert_eq!(out.candidates.len(), 1);
    assert_eq!(out.candidates[0].author, "Ada Other");
    let plain = meta("The Sample Book", "Ada Author");
    let out2 = fetch_outcome(
        &plain,
        &http,
        &fast_policy(0),
        &throttle(),
        &MetadataSources {
            google_books: true,
            open_library: false,
            internet_archive: false,
        },
    )
    .unwrap();
    assert_eq!(out2.candidates.len(), 1);
}

#[test]
fn merging_combines_sources_with_calibre_field_rules() {
    let google_url = google_books_url(&meta_with_isbn("9783161484100"), None);
    let ol_url = open_library_url(&meta_with_isbn("9783161484100"));
    let http = ScriptedHttp::new(Ok(String::new()), vec![])
        .with_get(&google_url, Ok(GOOGLE_JSON.to_string()))
        .with_get(&ol_url, Ok(OL_JSON.to_string()));
    let out = fetch_outcome(
        &meta_with_isbn("9783161484100"),
        &http,
        &fast_policy(0),
        &throttle(),
        &MetadataSources::default(),
    )
    .unwrap();
    assert_eq!(out.candidates.len(), 1);
    let c = &out.candidates[0];
    assert_eq!(c.title, "The Sample Book");
    assert_eq!(c.author, "Ada Author & Bob Writer");
    assert_eq!(c.publisher.as_deref(), Some("Acme Press"));
    assert_eq!(c.pubdate.as_deref(), Some("1921"));
    assert_eq!(c.year, Some(1921));
    assert_eq!(c.language.as_deref(), Some("en"));
    assert_eq!(c.comments.as_deref(), Some("A great book & more."));
    assert_eq!(c.rating, Some(4.5));
    assert_eq!(c.isbn.as_deref(), Some("9783161484100"));
    assert_eq!(c.identifiers.get("google").map(String::as_str), Some("g1"));
    assert_eq!(
        c.identifiers.get("openlibrary").map(String::as_str),
        Some("OL123W")
    );
    assert_eq!(c.sources, vec!["Google Books", "Open Library"]);
    assert_eq!(
        c.field_sources.get("title").map(String::as_str),
        Some("Open Library")
    );
    assert_eq!(
        c.field_sources.get("author").map(String::as_str),
        Some("Google Books")
    );
    assert_eq!(
        c.field_sources.get("comments").map(String::as_str),
        Some("Google Books")
    );
    assert_eq!(
        c.field_sources.get("pubdate").map(String::as_str),
        Some("Open Library")
    );
    assert_eq!(
        c.field_sources.get("rating").map(String::as_str),
        Some("Average")
    );
    assert!(c.has_cover && c.has_summary);
}

#[test]
fn per_source_errors_do_not_hide_the_other_source() {
    let google_url = google_books_url(&meta_with_isbn("9783161484100"), None);
    let http = ScriptedHttp::new(Err("RATE_LIMITED:429:0".to_string()), vec![])
        .with_get(&google_url, Ok(GOOGLE_JSON.to_string()));
    let out = fetch_outcome(
        &meta_with_isbn("9783161484100"),
        &http,
        &fast_policy(0),
        &throttle(),
        &MetadataSources {
            google_books: true,
            open_library: true,
            internet_archive: false,
        },
    )
    .unwrap();
    assert_eq!(out.candidates.len(), 1);
    assert_eq!(out.errors.len(), 1);
    assert_eq!(out.errors[0].source, "Open Library");
    assert!(out.errors[0].message.contains("rate limiting"));
}

#[test]
fn both_sources_disabled_is_a_clear_error() {
    let http = ScriptedHttp::new(Ok(String::new()), vec![]);
    let err = fetch_outcome(
        &meta_with_isbn("9783161484100"),
        &http,
        &fast_policy(0),
        &throttle(),
        &MetadataSources {
            google_books: false,
            open_library: false,
            internet_archive: false,
        },
    )
    .unwrap_err()
    .to_string();
    assert!(err.contains("enable a metadata source"));
    assert_eq!(http.calls(), 0);
}

#[test]
fn cover_options_are_validated_previewed_and_ranked_by_area() {
    let big = "https://covers.openlibrary.org/b/id/12345-L.jpg";
    let small = "https://covers.openlibrary.org/b/isbn/9783161484100-L.jpg?default=false";
    let bad = "https://covers.openlibrary.org/b/olid/OL999M-L.jpg?default=false";
    let http = ScriptedHttp::new(
        Ok(String::new()),
        vec![
            (small, png_bytes(60, 90)),
            (big, png_bytes(120, 180)),
            (bad, b"not an image".to_vec()),
        ],
    );
    let mut parsed = parse_open_library(OL_JSON);
    let r = parsed.remove(0);
    let options = collect_cover_options(&[r], &http);
    assert_eq!(options.len(), 2);
    assert_eq!(options[0].url, big);
    assert_eq!((options[0].width, options[0].height), (120, 180));
    assert_eq!(options[1].url, small);
    assert_eq!(options[0].preview, big);

    let tiny = parse_open_library(r#"{"docs":[{"title":"Tiny","author_name":["A"],"cover_i":1}]}"#)
        .remove(0);
    let small_on_the_side = collect_cover_options(
        &[tiny],
        &ScriptedHttp::new(
            Ok(String::new()),
            vec![(
                "https://covers.openlibrary.org/b/id/1-L.jpg",
                png_bytes(32, 32),
            )],
        ),
    );
    assert!(small_on_the_side.is_empty());
}

#[test]
fn rate_limited_source_is_retried_then_succeeds() {
    let google_url = google_books_url(&meta_with_isbn("9783161484100"), None);
    let ol_url = open_library_url(&meta_with_isbn("9783161484100"));
    let http = ScriptedHttp::new(Ok(String::new()), vec![])
        .with_get(&ol_url, Ok(OL_JSON.to_string()))
        .with_get(&google_url, Err("RATE_LIMITED:429:0".to_string()));
    let out = fetch_outcome(
        &meta_with_isbn("9783161484100"),
        &http,
        &fast_policy(2),
        &throttle(),
        &MetadataSources::default(),
    )
    .unwrap();
    assert!(!out.candidates.is_empty());
    assert_eq!(out.errors.len(), 1);
    assert_eq!(out.errors[0].source, "Google Books");
    assert!(out.errors[0].message.contains("Google Books quota"));
}

#[test]
fn wrapper_returns_merged_candidates_and_keeps_distinct_books_separate() {
    let http = ScriptedHttp::new(Ok(OL_JSON.to_string()), vec![]);
    let candidates = fetch_candidates(&meta("The Sample Book", "Ada Author"), &http).unwrap();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].title, "The Sample Book");

    let via_policy = fetch_candidates_with_policy(
        &meta("The Sample Book", "Ada Author"),
        &http,
        &fast_policy(0),
        &throttle(),
    )
    .unwrap();
    assert_eq!(via_policy.len(), 1);

    let out = fetch_outcome(
        &meta("Book", ""),
        &http,
        &fast_policy(0),
        &throttle(),
        &MetadataSources {
            google_books: false,
            open_library: true,
            internet_archive: false,
        },
    )
    .unwrap();
    assert_eq!(out.candidates.len(), 2);
}

const IA_JSON: &str = r#"{"response": {"numFound": 1, "docs": [
  {"identifier": "dune0000fran", "title": "Dune", "creator": ["Frank Herbert"],
   "publisher": ["Chilton Book Company"], "date": "1965-01-01T00:00:00Z",
   "language": ["eng"], "subject": ["Science Fiction", "BIOGRAPHY & AUTOBIOGRAPHY / Science & Technology", "science fiction"],
   "isbn": ["9780441172719", "0441172717"],
   "description": "<p>Set on the desert planet Arrakis.</p>"}
]}}"#;

#[test]
fn internet_archive_parse_query_and_cover() {
    let meta = meta("Dune", "Herbert, Frank");
    assert_eq!(
        calibre_lite_core::metadata_fetch::internet_archive_query(&meta),
        "title:(Dune) AND creator:(Frank AND Herbert)"
    );
    assert!(calibre_lite_core::metadata_fetch::internet_archive_url(&meta).contains("output=json"));
    let parsed = parse_internet_archive(IA_JSON);
    assert_eq!(parsed.len(), 1);
    let r = &parsed[0];
    assert_eq!(r.source_label, "Internet Archive");
    assert_eq!(r.title, "Dune");
    assert_eq!(r.author, "Frank Herbert");
    assert_eq!(r.publisher.as_deref(), Some("Chilton Book Company"));
    assert_eq!(r.pubdate.as_deref(), Some("1965-01-01"));
    assert_eq!(r.year, Some(1965));
    assert_eq!(r.language.as_deref(), Some("en"));
    assert_eq!(r.tags, vec!["Science Fiction", "Science & Technology"]);
    assert_eq!(
        r.comments.as_deref(),
        Some("Set on the desert planet Arrakis.")
    );
    assert_eq!(r.isbn.as_deref(), Some("9780441172719"));
    assert_eq!(
        r.identifiers.get("internetarchive").map(String::as_str),
        Some("dune0000fran")
    );
    assert_eq!(
        r.cover_url.as_deref(),
        Some("https://archive.org/services/img/dune0000fran")
    );
    assert!(r.has_cover && r.has_summary);
}

#[test]
fn clean_subjects_splits_caps_and_dedupes() {
    let cleaned = calibre_lite_core::util::clean_subjects(&[
        "Fiction".into(),
        "fiction".into(),
        "COMPUTERS / Information Theory".into(),
        "Fiction, science fiction, general".into(),
        "a very long subject heading that should definitely be dropped because it exceeds forty chars".into(),
    ]);
    assert_eq!(
        cleaned,
        vec![
            "Fiction",
            "Information Theory",
            "science fiction",
            "general"
        ]
    );
}

#[test]
fn google_url_appends_api_key_and_quota_fails_fast() {
    let meta = meta_with_isbn("9783161484100");
    let url = google_books_url(&meta, Some("abc 123"));
    assert!(url.ends_with("&key=abc%20123"));
    let fast = ScriptedHttp::new(Err("RATE_LIMITED:429:".to_string()), vec![]);
    let out = fetch_outcome_with_key(
        &meta,
        &fast,
        &fast_policy(3),
        &throttle(),
        &MetadataSources {
            google_books: true,
            open_library: false,
            internet_archive: false,
        },
        None,
    )
    .unwrap();
    assert_eq!(fast.calls(), 1, "Google quota 429 must not sleep-retry");
    assert_eq!(out.errors.len(), 1);
    assert!(out.errors[0].message.contains("Google Books quota"));
    assert!(out.errors[0].message.contains("API key"));
}

#[test]
fn internet_archive_can_be_disabled() {
    let meta = meta("Dune", "Frank Herbert");
    let ia_url = calibre_lite_core::metadata_fetch::internet_archive_url(&meta);
    let http =
        ScriptedHttp::new(Ok(String::new()), vec![]).with_get(&ia_url, Ok(IA_JSON.to_string()));
    let out = fetch_outcome(
        &meta,
        &http,
        &fast_policy(0),
        &throttle(),
        &MetadataSources {
            google_books: false,
            open_library: false,
            internet_archive: false,
        },
    );
    assert!(out.is_err());
    let out = fetch_outcome(
        &meta,
        &http,
        &fast_policy(0),
        &throttle(),
        &MetadataSources {
            google_books: false,
            open_library: false,
            internet_archive: true,
        },
    )
    .unwrap();
    assert_eq!(out.candidates.len(), 1);
    assert_eq!(out.candidates[0].sources, vec!["Internet Archive"]);
}

#[test]
fn open_library_prefers_english_in_multi_language_lists() {
    let mut parsed = parse_open_library(
        r#"{"docs":[{"title":"Dune","author_name":["Frank Herbert"],"language":["dut","fre","eng"]}]}"#,
    );
    let r = parsed.remove(0);
    assert_eq!(r.language.as_deref(), Some("en"));
}

#[test]
fn internet_archive_normalizes_last_comma_first_creators() {
    let mut parsed = parse_internet_archive(
        r#"{"response":{"docs":[{"identifier":"dune-ia","title":"Dune","creator":"Herbert, Frank"}]}}"#,
    );
    let r = parsed.remove(0);
    assert_eq!(r.author, "Frank Herbert");
}

#[test]
fn cover_options_only_come_from_exact_title_matches() {
    let ol = r#"{"docs":[
      {"title":"Dune","author_name":["Frank Herbert"],"cover_i":1},
      {"title":"Dune Messiah","author_name":["Frank Herbert"],"cover_i":2}
    ]}"#;
    let http = ScriptedHttp::new(
        Ok(ol.to_string()),
        vec![
            (
                "https://covers.openlibrary.org/b/id/1-L.jpg",
                png_bytes(60, 90),
            ),
            (
                "https://covers.openlibrary.org/b/id/2-L.jpg",
                png_bytes(70, 100),
            ),
        ],
    );
    let out = fetch_outcome(
        &meta("Dune", "Frank Herbert"),
        &http,
        &fast_policy(0),
        &throttle(),
        &MetadataSources {
            google_books: false,
            open_library: true,
            internet_archive: false,
        },
    )
    .unwrap();
    let urls: Vec<&str> = out.covers.iter().map(|c| c.url.as_str()).collect();
    assert!(urls.contains(&"https://covers.openlibrary.org/b/id/1-L.jpg"));
    assert!(!urls.contains(&"https://covers.openlibrary.org/b/id/2-L.jpg"));
}

#[test]
fn transport_errors_are_reported_in_plain_language() {
    let http = ScriptedHttp::new(Err("timeout: global".to_string()), vec![]);
    let out = fetch_outcome(
        &meta("Dune", "Frank Herbert"),
        &http,
        &fast_policy(0),
        &throttle(),
        &MetadataSources {
            google_books: false,
            open_library: true,
            internet_archive: false,
        },
    )
    .unwrap();
    assert_eq!(out.errors.len(), 1);
    assert_eq!(out.errors[0].message, "Open Library timed out; try again");
}
