//! U5/U6/U7 backend: the service layer used by the Tauri commands, without a Tauri runtime.

use calibre_lite_core::kindle::{Mailer, Outgoing};
use calibre_lite_core::metadata_fetch::HttpClient;
use calibre_lite_core::settings::{MemorySecrets, SettingsStore};
use calibre_lite_core::{CoreError, KindleSettings, MetaPatch};
use calibre_lite_lib::service::{MailerFactory, Service};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tempfile::TempDir;

const OL_JSON: &str = r#"{"docs": [
  {"title": "The Sample Book", "author_name": ["Ada Author"], "first_publish_year": 1921},
  {"title": "Another Book", "author_name": ["Someone"], "first_publish_year": 1990}
]}"#;

const OL_COVER_JSON: &str = r#"{"docs": [
  {"title": "The Sample Book", "author_name": ["Ada Author"], "first_publish_year": 1921, "cover_i": 12345}
]}"#;

struct MockHttp {
    ol: &'static str,
    bytes: Option<Vec<u8>>,
}

impl HttpClient for MockHttp {
    fn get(&self, _url: &str) -> Result<String, String> {
        Ok(self.ol.to_string())
    }

    fn get_bytes(&self, _url: &str) -> Result<Vec<u8>, String> {
        self.bytes
            .clone()
            .ok_or_else(|| "mock has no bytes".to_string())
    }
}

fn tiny_png() -> Vec<u8> {
    let mut v = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    v.extend_from_slice(&[0u8; 16]);
    v
}

struct RecordingFactory {
    sent: Arc<Mutex<Vec<Outgoing>>>,
    test_calls: Arc<Mutex<usize>>,
    fail_test: bool,
}

impl MailerFactory for RecordingFactory {
    fn make(&self, _settings: KindleSettings, _password: String) -> Box<dyn Mailer> {
        Box::new(RecordingMailer {
            sent: self.sent.clone(),
            test_calls: self.test_calls.clone(),
            fail_test: self.fail_test,
        })
    }
}

struct RecordingMailer {
    sent: Arc<Mutex<Vec<Outgoing>>>,
    test_calls: Arc<Mutex<usize>>,
    fail_test: bool,
}

impl Mailer for RecordingMailer {
    fn send(&self, mail: &Outgoing) -> Result<(), CoreError> {
        self.sent.lock().unwrap().push(mail.clone());
        Ok(())
    }

    fn test_connection(&self) -> Result<(), CoreError> {
        *self.test_calls.lock().unwrap() += 1;
        if self.fail_test {
            Err(CoreError::Smtp(
                "could not connect to the SMTP server".into(),
            ))
        } else {
            Ok(())
        }
    }
}

struct Harness {
    service: Service,
    sent: Arc<Mutex<Vec<Outgoing>>>,
    test_calls: Arc<Mutex<usize>>,
    tmp: TempDir,
}

fn harness() -> Harness {
    harness_with_http(Box::new(MockHttp {
        ol: OL_JSON,
        bytes: None,
    }))
}

fn harness_with_http(http: Box<dyn HttpClient + Send + Sync>) -> Harness {
    let tmp = TempDir::new().unwrap();
    let sent = Arc::new(Mutex::new(Vec::new()));
    let test_calls = Arc::new(Mutex::new(0));
    let factory = RecordingFactory {
        sent: sent.clone(),
        test_calls: test_calls.clone(),
        fail_test: false,
    };
    let service = Service::with_parts(
        SettingsStore::in_memory().unwrap(),
        Box::new(MemorySecrets::default()),
        http,
        Box::new(factory),
        None,
    );
    Harness {
        service,
        sent,
        test_calls,
        tmp,
    }
}

fn fixture(name: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/fixtures")
        .join(name)
        .to_string_lossy()
        .into_owned()
}

fn good_settings() -> KindleSettings {
    KindleSettings {
        kindle_address: "reader@kindle.com".into(),
        smtp_host: "smtp.example.com".into(),
        smtp_port: 465,
        smtp_user: "me@example.com".into(),
    }
}

fn with_library_and_books(h: &Harness) -> Vec<calibre_lite_core::Book> {
    let library = h.tmp.path().join("library");
    h.service.set_library(library.to_str().unwrap()).unwrap();
    h.service
        .import_files(&[fixture("sample.epub"), fixture("same.pdf")])
        .unwrap()
        .books
}

#[test]
fn set_library_remembers_path_and_empty_list() {
    let h = harness();
    let library = h.tmp.path().join("library");
    let books = h.service.set_library(library.to_str().unwrap()).unwrap();
    assert!(books.is_empty());
    assert_eq!(
        h.service.library_path().unwrap().as_deref(),
        Some(library.to_str().unwrap())
    );
}

#[test]
fn no_library_selected_is_a_typed_error() {
    let h = harness();
    let err = h.service.list_books().expect_err("must fail");
    assert!(matches!(err, CoreError::InvalidLibrary(_)));
}

#[test]
fn import_groups_matching_formats_under_one_book() {
    let h = harness();
    let books = with_library_and_books(&h);
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].meta.title, "The Sample Book");
    let formats: Vec<_> = books[0].formats.iter().map(|f| f.ext.as_str()).collect();
    assert_eq!(formats, vec!["epub", "pdf"]);
}

#[test]
fn open_book_prefers_epub_and_returns_existing_file() {
    let h = harness();
    let books = with_library_and_books(&h);
    let path = h.service.open_book(&books[0].id).unwrap();
    assert!(path.ends_with("sample.epub"));
    assert!(PathBuf::from(&path).is_file());
}

#[test]
fn update_book_and_cover_data_url() {
    let h = harness();
    let books = with_library_and_books(&h);
    let id = books[0].id.clone();
    let updated = h
        .service
        .update_book(
            &id,
            MetaPatch {
                title: Some("New Title".into()),
                series: Some(Some("Saga".into())),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(updated.meta.title, "New Title");
    assert_eq!(updated.meta.series.as_deref(), Some("Saga"));
    assert_eq!(h.service.list_books().unwrap()[0].meta.title, "New Title");

    let url = h
        .service
        .cover_thumb_url(&id)
        .unwrap()
        .expect("cover present");
    assert!(
        url.starts_with("data:image/jpeg;base64,") || url.starts_with("data:image/png;base64,"),
        "thumbnail or original fallback expected"
    );
}

#[test]
fn fetch_metadata_uses_the_metadata_source() {
    let h = harness();
    let books = with_library_and_books(&h);
    let outcome = h.service.fetch_metadata(&books[0].id).unwrap();
    assert_eq!(outcome.candidates.len(), 1);
    assert_eq!(outcome.candidates[0].source, "openlibrary");
    assert!(outcome.errors.is_empty());
}

#[test]
fn save_settings_validates_and_stores_password() {
    let h = harness();
    let mut bad = good_settings();
    bad.kindle_address = "me@gmail.com".into();
    let err = h
        .service
        .save_kindle_settings(bad, Some("pw".into()))
        .expect_err("rejected");
    assert!(matches!(err, CoreError::InvalidSettings(_)));
    let (_, has_password) = h.service.get_kindle_settings().unwrap();
    assert!(!has_password, "nothing saved after a rejected save");

    h.service
        .save_kindle_settings(good_settings(), Some("pw".into()))
        .unwrap();
    let (settings, has_password) = h.service.get_kindle_settings().unwrap();
    assert_eq!(settings.kindle_address, "reader@kindle.com");
    assert!(has_password);
}

#[test]
fn saving_settings_without_password_keeps_the_stored_one() {
    let h = harness();
    h.service
        .save_kindle_settings(good_settings(), Some("pw".into()))
        .unwrap();
    h.service
        .save_kindle_settings(good_settings(), None)
        .unwrap();
    let (_, has_password) = h.service.get_kindle_settings().unwrap();
    assert!(has_password);
    assert!(h.service.test_smtp().is_ok());
}

#[test]
fn test_smtp_without_password_is_an_error() {
    let h = harness();
    h.service
        .save_kindle_settings(good_settings(), None)
        .unwrap();
    let err = h.service.test_smtp().expect_err("no password");
    assert!(matches!(err, CoreError::InvalidSettings(_)));
    assert_eq!(*h.test_calls.lock().unwrap(), 0);
}

#[test]
fn test_smtp_calls_the_mailer() {
    let h = harness();
    h.service
        .save_kindle_settings(good_settings(), Some("pw".into()))
        .unwrap();
    h.service.test_smtp().unwrap();
    assert_eq!(*h.test_calls.lock().unwrap(), 1);
}

#[test]
fn send_to_kindle_hands_the_epub_to_the_mailer() {
    let h = harness();
    let books = with_library_and_books(&h);
    h.service
        .save_kindle_settings(good_settings(), Some("pw".into()))
        .unwrap();
    h.service.send_to_kindle(&books[0].id, "epub").unwrap();
    let sent = h.sent.lock().unwrap();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, "reader@kindle.com");
    assert_eq!(sent[0].from, "me@example.com");
    assert_eq!(sent[0].filename, "sample.epub");
    assert!(!sent[0].bytes.is_empty());
}

#[test]
fn send_to_kindle_refuses_mobi_before_the_mailer() {
    let h = harness();
    let books = with_library_and_books(&h);
    h.service
        .save_kindle_settings(good_settings(), Some("pw".into()))
        .unwrap();
    let err = h
        .service
        .send_to_kindle(&books[0].id, "mobi")
        .expect_err("refused");
    assert!(matches!(err, CoreError::UnsupportedFormat(_)));
    assert!(h.sent.lock().unwrap().is_empty());
}

#[test]
fn send_to_kindle_without_password_is_an_error() {
    let h = harness();
    let books = with_library_and_books(&h);
    let err = h
        .service
        .send_to_kindle(&books[0].id, "epub")
        .expect_err("no password");
    assert!(matches!(err, CoreError::InvalidSettings(_)));
    assert!(h.sent.lock().unwrap().is_empty());
}

#[test]
fn send_to_kindle_unknown_format_for_book_is_an_error() {
    let h = harness();
    let books = with_library_and_books(&h);
    h.service
        .save_kindle_settings(good_settings(), Some("pw".into()))
        .unwrap();
    let err = h
        .service
        .send_to_kindle(&books[0].id, "docx")
        .expect_err("book has no docx");
    assert!(matches!(err, CoreError::UnsupportedFormat(_)));
    assert!(h.sent.lock().unwrap().is_empty());
}

#[test]
fn set_library_rebuilds_an_empty_index_from_existing_books() {
    let h = harness();
    let books = with_library_and_books(&h);
    let library = h.tmp.path().join("library");
    assert!(!books.is_empty());
    // Simulate losing the index and reopening the library folder.
    std::fs::remove_file(library.join(".calibre-lite/index.sqlite")).unwrap();
    let service = Service::with_parts(
        SettingsStore::in_memory().unwrap(),
        Box::new(MemorySecrets::default()),
        Box::new(MockHttp {
            ol: OL_JSON,
            bytes: None,
        }),
        Box::new(RecordingFactory {
            sent: Arc::new(Mutex::new(Vec::new())),
            test_calls: Arc::new(Mutex::new(0)),
            fail_test: false,
        }),
        None,
    );
    let rebuilt = service.set_library(library.to_str().unwrap()).unwrap();
    assert_eq!(rebuilt.len(), 1);
    assert_eq!(rebuilt[0].meta.title, "The Sample Book");
    assert_eq!(rebuilt[0].formats.len(), 2);
}

#[test]
fn import_folder_scans_nested_folders_and_skips_non_books() {
    let h = harness();
    h.service
        .set_library(h.tmp.path().join("library").to_str().unwrap())
        .unwrap();
    let src = h.tmp.path().join("incoming");
    std::fs::create_dir_all(src.join("shelf/a")).unwrap();
    std::fs::copy(fixture("sample.epub"), src.join("shelf/a/sample.epub")).unwrap();
    std::fs::copy(fixture("sample.pdf"), src.join("shelf/notes.pdf")).unwrap();
    std::fs::write(src.join("shelf/ignore.jpg"), b"not a book").unwrap();
    std::fs::write(src.join("shelf/ignore.xyz"), b"not a book").unwrap();

    let books = h
        .service
        .import_folder(src.to_str().unwrap())
        .unwrap()
        .books;
    assert_eq!(books.len(), 2, "two books imported from the folder");
}

#[test]
fn open_book_on_deleted_file_is_a_readable_error() {
    let h = harness();
    let books = with_library_and_books(&h);
    let id = &books[0].id;
    let lib_dir = h.tmp.path().join("library").join(id);
    std::fs::remove_file(lib_dir.join("sample.epub")).unwrap();
    std::fs::remove_file(lib_dir.join("same.pdf")).unwrap();
    let err = h.service.open_book(id).expect_err("deleted file");
    assert!(matches!(err, CoreError::NotFound(_)));
}

#[test]
fn test_smtp_with_uses_draft_password_before_saving() {
    let h = harness();
    let mut draft = good_settings();
    draft.smtp_host = "smtp.draft.example".into();
    h.service
        .test_smtp_with(draft, Some("draft-pw".into()))
        .unwrap();
    assert_eq!(*h.test_calls.lock().unwrap(), 1);
}

#[test]
fn rebuild_index_is_exposed_on_the_service() {
    let h = harness();
    let books = with_library_and_books(&h);
    assert_eq!(books.len(), 1);
    let rebuilt = h.service.rebuild_index().unwrap();
    assert_eq!(rebuilt.len(), 1);
    assert_eq!(rebuilt[0].formats.len(), 2);
}

#[test]
fn update_books_patches_many_and_returns_the_full_list() {
    let h = harness();
    let library = h.tmp.path().join("library");
    h.service.set_library(library.to_str().unwrap()).unwrap();
    let books = h
        .service
        .import_files(&[fixture("sample.epub"), fixture("sample.docx")])
        .unwrap()
        .books;
    let ids: Vec<String> = books.iter().map(|b| b.id.clone()).collect();

    let updated = h
        .service
        .update_books(
            &ids,
            MetaPatch {
                tag: Some(Some("sci-fi".into())),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(updated.len(), 2);
    for b in &updated {
        assert_eq!(b.meta.tags, vec!["sci-fi".to_string()]);
    }
}

#[test]
fn delete_books_removes_the_id_and_errors_on_unknown() {
    let h = harness();
    let books = with_library_and_books(&h);
    let id = books[0].id.clone();
    let remaining = h.service.delete_books(std::slice::from_ref(&id)).unwrap();
    assert!(remaining.is_empty());
    let err = h.service.delete_books(&[id]).expect_err("already gone");
    assert!(matches!(err, CoreError::InvalidLibrary(_)));
}

#[test]
fn delete_books_validates_all_ids_before_deleting_any() {
    let h = harness();
    let books = with_library_and_books(&h);
    let id = books[0].id.clone();
    let err = h
        .service
        .delete_books(&[id.clone(), "missing-id".into()])
        .expect_err("unknown id");
    assert!(matches!(err, CoreError::InvalidLibrary(_)));
    assert_eq!(
        h.service.list_books().unwrap().len(),
        1,
        "nothing was deleted"
    );
}

#[test]
fn deleting_every_book_leaves_an_empty_list() {
    let h = harness();
    let books = with_library_and_books(&h);
    let ids: Vec<String> = books.iter().map(|b| b.id.clone()).collect();
    let remaining = h.service.delete_books(&ids).unwrap();
    assert!(remaining.is_empty());
    assert!(h.service.list_books().unwrap().is_empty());
}

#[test]
fn apply_cover_url_downloads_and_applies_the_cover() {
    let h = harness_with_http(Box::new(MockHttp {
        ol: OL_COVER_JSON,
        bytes: Some(tiny_png()),
    }));
    let library = h.tmp.path().join("library");
    h.service.set_library(library.to_str().unwrap()).unwrap();
    let books = h
        .service
        .import_files(&[fixture("sample.epub")])
        .unwrap()
        .books;
    let id = books[0].id.clone();

    let outcome = h.service.fetch_metadata(&id).unwrap();
    assert_eq!(outcome.candidates.len(), 1);
    let candidate = outcome.candidates[0].clone();
    assert_eq!(
        candidate.cover_url.as_deref(),
        Some("https://covers.openlibrary.org/b/id/12345-L.jpg")
    );
    // The mock PNG is not decodable, so no cover option survives validation.
    assert!(outcome.covers.is_empty());

    let outcome = h
        .service
        .apply_cover_url(&id, candidate.cover_url.as_deref().unwrap())
        .unwrap();
    assert!(outcome.cover_applied);
    assert!(outcome.cover_error.is_none());
    assert_eq!(outcome.book.meta.cover.as_deref(), Some("cover.png"));
    let cover_path = PathBuf::from(library.to_str().unwrap())
        .join(&id)
        .join("cover.png");
    assert!(cover_path.is_file());

    // Text fields are applied separately through update_book (per-field opt-in).
    let updated = h
        .service
        .update_book(
            &id,
            MetaPatch {
                year: Some(Some(1921)),
                tags: Some(vec!["Fiction".into()]),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(updated.meta.year, Some(1921));
    assert_eq!(updated.meta.tags, vec!["Fiction".to_string()]);
}

#[test]
fn apply_cover_url_reports_failure_and_keeps_the_book() {
    let h = harness_with_http(Box::new(MockHttp {
        ol: OL_COVER_JSON,
        bytes: None,
    }));
    let library = h.tmp.path().join("library");
    h.service.set_library(library.to_str().unwrap()).unwrap();
    let books = h
        .service
        .import_files(&[fixture("sample.epub")])
        .unwrap()
        .books;
    let id = books[0].id.clone();
    let candidate = h.service.fetch_metadata(&id).unwrap().candidates.remove(0);
    let url = candidate.cover_url.as_deref().unwrap();

    let outcome = h.service.apply_cover_url(&id, url).unwrap();
    assert!(!outcome.cover_applied);
    assert!(outcome.cover_error.is_some());
    // The EPUB's own embedded cover (if any) survives a failed cover download.
    assert_eq!(outcome.book.meta.cover.as_deref(), Some("cover.png"));
    assert_eq!(outcome.book.meta.title, "The Sample Book");
}

#[test]
fn backend_import_never_fetches_metadata_inline() {
    // Auto-fetch runs as a visible background job in the UI; imports must return
    // immediately even when the setting is on.
    let h = harness();
    let library = h.tmp.path().join("library");
    h.service.set_library(library.to_str().unwrap()).unwrap();
    h.service.set_auto_fetch_metadata(true).unwrap();
    let outcome = h.service.import_files(&[fixture("sample.txt")]).unwrap();
    assert_eq!(outcome.auto_fetched, 0);
    assert_eq!(outcome.books[0].meta.author, "Unknown author");
}

#[test]
fn trash_lists_restores_and_empties_removed_books() {
    let h = harness();
    let books = with_library_and_books(&h);
    let library = h.tmp.path().join("library");
    let removed = books[0].id.clone();
    let remaining = h
        .service
        .delete_books(std::slice::from_ref(&removed))
        .unwrap();
    assert!(remaining.is_empty());

    let trash_dir = library.join(".calibre-lite").join("trash");
    let manifests: Vec<_> = std::fs::read_dir(&trash_dir)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".json"))
        .collect();
    assert_eq!(manifests.len(), 1);

    let entries = h.service.list_trash().unwrap();
    assert_eq!(entries.len(), 1);
    let entry = &entries[0];
    assert_eq!(entry.book_id, removed);
    assert_eq!(entry.title, "The Sample Book");
    assert_eq!(entry.reason, "removed");
    assert!(entry.formats.contains(&"epub".to_string()));
    assert!(entry.bytes > 0);

    let restored = h.service.restore_trash(&entry.entry).unwrap();
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].id, removed);
    assert!(h.service.list_trash().unwrap().is_empty());
    assert!(!trash_dir.join(format!("{}.json", entry.entry)).exists());
}

#[test]
fn legacy_trash_folder_lists_and_restores_with_the_original_id() {
    let h = harness();
    let _books = with_library_and_books(&h);
    let library = h.tmp.path().join("library");
    let legacy = library
        .join(".calibre-lite")
        .join("trash")
        .join("legacy-book-1700000000");
    std::fs::create_dir_all(&legacy).unwrap();
    std::fs::copy(fixture("sample.epub"), legacy.join("sample.epub")).unwrap();
    std::fs::write(
        legacy.join("metadata.json"),
        r#"{"title":"Legacy One","author":"Ada Author","added_at":"2026-01-01T00:00:00Z"}"#,
    )
    .unwrap();
    let entries = h.service.list_trash().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].book_id, "legacy-book");
    assert_eq!(entries[0].title, "Legacy One");
    let restored = h.service.restore_trash(&entries[0].entry).unwrap();
    assert!(restored
        .iter()
        .any(|b| b.id == "legacy-book" && b.meta.title == "Legacy One"));
}

#[test]
fn restore_uses_a_free_id_when_the_original_folder_is_occupied() {
    let h = harness();
    let books = with_library_and_books(&h);
    let library = h.tmp.path().join("library");
    let id = books[0].id.clone();
    h.service.delete_books(std::slice::from_ref(&id)).unwrap();
    std::fs::create_dir_all(library.join(&id)).unwrap(); // occupied again
    let entry = h.service.list_trash().unwrap().remove(0);
    let restored = h.service.restore_trash(&entry.entry).unwrap();
    assert!(restored.iter().any(|b| b.id == format!("{id}-r2")));
    assert!(h.service.list_trash().unwrap().is_empty());
}

#[test]
fn empty_trash_removes_folders_and_manifests_only() {
    let h = harness();
    let books = with_library_and_books(&h);
    let library = h.tmp.path().join("library");
    h.service.delete_books(&[books[0].id.clone()]).unwrap();
    let trash = library.join(".calibre-lite").join("trash");
    std::fs::write(trash.join(".keep"), "keep me").unwrap();
    let removed = h.service.empty_trash().unwrap();
    assert_eq!(removed, 1);
    assert!(h.service.list_trash().unwrap().is_empty());
    assert!(trash.join(".keep").exists());
}

#[test]
fn restore_rejects_unsafe_entries() {
    let h = harness();
    with_library_and_books(&h);
    assert!(h.service.restore_trash("../library").is_err());
    assert!(h.service.restore_trash("missing-entry").is_err());
}

#[test]
fn import_calibre_creates_and_opens_the_library() {
    let h = harness();
    let calibre = h.tmp.path().join("calibre");
    let book_dir = calibre.join("Ada Author").join("The Sample Book (1)");
    std::fs::create_dir_all(&book_dir).unwrap();
    std::fs::copy(fixture("sample.epub"), book_dir.join("sample.epub")).unwrap();
    std::fs::write(
        book_dir.join("metadata.opf"),
        r#"<package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
          <dc:title>The Sample Book</dc:title><dc:creator>Ada Author</dc:creator>
          <meta name="calibre:series" content="Saga"/></metadata></package>"#,
    )
    .unwrap();

    let dest = h.tmp.path().join("new-library");
    let outcome = h
        .service
        .import_calibre(calibre.to_str().unwrap(), dest.to_str().unwrap())
        .unwrap();
    assert_eq!(outcome.imported, 1);
    assert_eq!(outcome.books.len(), 1);
    assert_eq!(outcome.books[0].meta.series.as_deref(), Some("Saga"));
    assert_eq!(
        h.service.library_path().unwrap().as_deref(),
        Some(dest.to_str().unwrap())
    );
    assert_eq!(h.service.list_books().unwrap().len(), 1);
}

#[test]
fn find_duplicates_and_merge_through_the_service() {
    let h = harness();
    let library = h.tmp.path().join("library");
    h.service.set_library(library.to_str().unwrap()).unwrap();
    let books = h
        .service
        .import_files(&[fixture("sample.epub"), fixture("sample.docx")])
        .unwrap()
        .books;
    let doc = books
        .iter()
        .find(|b| b.meta.title == "The Sample Doc")
        .unwrap()
        .id
        .clone();
    h.service
        .update_book(
            &doc,
            MetaPatch {
                title: Some("The Sample Book".into()),
                author: Some("Ada Author".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let groups = h.service.find_duplicates().unwrap();
    assert_eq!(groups.len(), 1);
    let keep = groups[0]
        .books
        .iter()
        .find(|b| b.id != doc)
        .unwrap()
        .id
        .clone();
    let merged = h.service.merge_books(&keep, &[doc]).unwrap();
    assert!(merged.formats.len() >= 2);
    assert!(h.service.find_duplicates().unwrap().is_empty());
}

#[test]
fn watch_folder_imports_new_files_and_rejects_library_overlap() {
    let h = harness();
    let library = h.tmp.path().join("library");
    h.service.set_library(library.to_str().unwrap()).unwrap();
    let watched = h.tmp.path().join("inbox");
    std::fs::create_dir_all(&watched).unwrap();
    std::fs::copy(fixture("sample.txt"), watched.join("sample.txt")).unwrap();
    std::fs::write(watched.join("notes.md"), "not a book").unwrap();

    let books = h
        .service
        .set_watch_folder(Some(watched.to_string_lossy().into_owned()))
        .unwrap();
    assert_eq!(books.len(), 1);

    // Nothing new on a second poll.
    assert!(h.service.watch_poll().unwrap().is_none());

    // A newly dropped book is imported on the next poll.
    std::fs::copy(fixture("sample.docx"), watched.join("sample.docx")).unwrap();
    let polled = h.service.watch_poll().unwrap().expect("new book imported");
    assert_eq!(polled.len(), 2);
    assert!(h.service.watch_poll().unwrap().is_none());

    // The watch folder may not be inside the library.
    let inside = library.join("sub");
    std::fs::create_dir_all(&inside).unwrap();
    let err = h
        .service
        .set_watch_folder(Some(inside.to_string_lossy().into_owned()))
        .unwrap_err();
    assert!(matches!(err, CoreError::InvalidLibrary(_)));

    // Clearing stops watching.
    h.service.set_watch_folder(None).unwrap();
    assert!(h.service.watch_poll().unwrap().is_none());
}

#[test]
fn watch_folder_skips_appledouble_sidecars() {
    let h = harness();
    let library = h.tmp.path().join("library");
    h.service.set_library(library.to_str().unwrap()).unwrap();
    let watched = h.tmp.path().join("inbox");
    std::fs::create_dir_all(&watched).unwrap();
    std::fs::copy(fixture("sample.epub"), watched.join("sample.epub")).unwrap();
    std::fs::write(watched.join("._sample.epub"), b"AppleDouble").unwrap();
    let books = h
        .service
        .set_watch_folder(Some(watched.to_string_lossy().into_owned()))
        .unwrap();
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].meta.title, "The Sample Book");
}

#[test]
fn watch_folder_restart_does_not_reimport_edited_books() {
    let tmp = tempfile::TempDir::new().unwrap();
    let config = tmp.path().join("config");
    let library = tmp.path().join("library");
    let watched = tmp.path().join("inbox");
    std::fs::create_dir_all(&watched).unwrap();
    std::fs::copy(fixture("sample.txt"), watched.join("sample.txt")).unwrap();

    let service = Service::open(&config).unwrap();
    service.set_library(library.to_str().unwrap()).unwrap();
    let books = service
        .set_watch_folder(Some(watched.to_string_lossy().into_owned()))
        .unwrap();
    assert_eq!(books.len(), 1);
    service
        .update_book(
            &books[0].id,
            MetaPatch {
                title: Some("User Edited Title".into()),
                ..Default::default()
            },
        )
        .unwrap();
    drop(service);

    let service = Service::open(&config).unwrap();
    assert!(service.watch_poll().unwrap().is_none());
    let books = service.list_books().unwrap();
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].meta.title, "User Edited Title");

    // A file dropped while the app was closed is imported on the next poll.
    std::fs::copy(fixture("sample.docx"), watched.join("sample.docx")).unwrap();
    let polled = service.watch_poll().unwrap().expect("new book imported");
    assert_eq!(polled.len(), 2);
}

#[test]
fn convert_to_kindle_attaches_a_mobi_format() {
    let h = harness();
    let library = h.tmp.path().join("library");
    h.service.set_library(library.to_str().unwrap()).unwrap();
    let books = h
        .service
        .import_files(&[fixture("sample.epub")])
        .unwrap()
        .books;
    let book = h.service.convert_to_kindle(&books[0].id).unwrap();
    assert!(book.formats.iter().any(|f| f.ext == "mobi"));
    let path = PathBuf::from(library.to_str().unwrap())
        .join(&book.id)
        .join("sample.mobi");
    assert!(path.is_file());
}

#[test]
fn usb_send_validates_format_and_file_presence() {
    let h = harness();
    let library = h.tmp.path().join("library");
    h.service.set_library(library.to_str().unwrap()).unwrap();
    let books = h
        .service
        .import_files(&[fixture("sample.txt")])
        .unwrap()
        .books;
    let id = books[0].id.clone();
    let err = h.service.send_to_kindle_usb(&id, "exe").unwrap_err();
    assert!(matches!(err, CoreError::UnsupportedFormat(_)));
    // The book has no EPUB file, so it fails before looking for a device.
    let err = h.service.send_to_kindle_usb(&id, "epub").unwrap_err();
    assert!(matches!(err, CoreError::UnsupportedFormat(_)));
}

#[test]
fn import_calibre_rejects_empty_folders_and_destinations_inside_the_source() {
    let h = harness();
    let calibre = h.tmp.path().join("calibre");
    std::fs::create_dir_all(calibre.join("No Books")).unwrap();
    let dest = h.tmp.path().join("new-library");
    let err = h
        .service
        .import_calibre(calibre.to_str().unwrap(), dest.to_str().unwrap())
        .unwrap_err();
    assert!(matches!(err, CoreError::Metadata(_)));
    assert_eq!(h.service.library_path().unwrap(), None);
    assert!(!dest.exists());

    // Destination inside the calibre folder is refused.
    let real = h.tmp.path().join("real-calibre");
    let book_dir = real.join("Ada Author").join("Book (1)");
    std::fs::create_dir_all(&book_dir).unwrap();
    std::fs::copy(fixture("sample.epub"), book_dir.join("sample.epub")).unwrap();
    let inside = real.join("library");
    let err = h
        .service
        .import_calibre(real.to_str().unwrap(), inside.to_str().unwrap())
        .unwrap_err();
    assert!(matches!(err, CoreError::InvalidLibrary(_)));
}

#[test]
fn watch_folder_bad_file_does_not_block_valid_files() {
    let h = harness();
    let library = h.tmp.path().join("library");
    h.service.set_library(library.to_str().unwrap()).unwrap();
    let watched = h.tmp.path().join("inbox");
    std::fs::create_dir_all(&watched).unwrap();
    // Sorts before sample.txt; a batch import would abort on this file first.
    std::fs::write(watched.join("a-corrupt.epub"), b"not a zip at all").unwrap();
    std::fs::copy(fixture("sample.txt"), watched.join("sample.txt")).unwrap();

    let books = h
        .service
        .set_watch_folder(Some(watched.to_string_lossy().into_owned()))
        .unwrap();
    assert_eq!(
        books.len(),
        1,
        "valid book imported despite bad file sorting first"
    );
    assert!(books[0].meta.title.to_lowercase().contains("sample"));

    // The bad file stays pending: it is retried (and errors) on the next poll, while
    // the good file is not imported again.
    let err = h.service.watch_poll().unwrap_err();
    assert!(matches!(err, CoreError::Metadata(_) | CoreError::Io(_)));
    assert_eq!(h.service.list_books().unwrap().len(), 1);
}

#[test]
fn metadata_sources_can_be_disabled_and_persisted() {
    let h = harness_with_http(Box::new(MockHttp {
        ol: OL_COVER_JSON,
        bytes: None,
    }));
    let library = h.tmp.path().join("library");
    h.service.set_library(library.to_str().unwrap()).unwrap();
    let books = h
        .service
        .import_files(&[fixture("sample.epub")])
        .unwrap()
        .books;
    let id = books[0].id.clone();
    let sources = calibre_lite_core::MetadataSources {
        google_books: false,
        open_library: true,
        internet_archive: false,
    };
    h.service.set_metadata_sources(sources.clone()).unwrap();
    assert_eq!(h.service.get_settings().unwrap().metadata_sources, sources);
    let outcome = h.service.fetch_metadata(&id).unwrap();
    assert_eq!(outcome.candidates.len(), 1);
    let none = calibre_lite_core::MetadataSources {
        google_books: false,
        open_library: false,
        internet_archive: false,
    };
    h.service.set_metadata_sources(none).unwrap();
    let err = h.service.fetch_metadata(&id).unwrap_err().to_string();
    assert!(err.contains("enable a metadata source"));
}

#[test]
fn google_api_key_is_persisted_and_trimmed() {
    let h = harness();
    h.service
        .set_google_api_key(Some("  key-123  ".to_string()))
        .unwrap();
    assert_eq!(
        h.service.get_settings().unwrap().google_api_key.as_deref(),
        Some("key-123")
    );
    h.service
        .set_google_api_key(Some("   ".to_string()))
        .unwrap();
    assert!(h.service.get_settings().unwrap().google_api_key.is_none());
}

#[test]
fn apply_cover_file_and_remove_cover() {
    let h = harness_with_http(Box::new(MockHttp {
        ol: OL_COVER_JSON,
        bytes: None,
    }));
    let library = h.tmp.path().join("library");
    h.service.set_library(library.to_str().unwrap()).unwrap();
    let books = h
        .service
        .import_files(&[fixture("sample.epub")])
        .unwrap()
        .books;
    let id = books[0].id.clone();
    let img = h.tmp.path().join("my-cover.gif");
    std::fs::write(&img, b"GIF89a\x01\x00\x01\x00\x00\x00\x00\x00").unwrap();
    let updated = h
        .service
        .apply_cover_file(&id, img.to_str().unwrap())
        .unwrap();
    assert_eq!(updated.meta.cover.as_deref(), Some("cover.gif"));
    assert!(PathBuf::from(library.to_str().unwrap())
        .join(&id)
        .join("cover.gif")
        .is_file());

    let removed = h.service.remove_cover(&id).unwrap();
    assert!(removed.meta.cover.is_none());
    assert!(!PathBuf::from(library.to_str().unwrap())
        .join(&id)
        .join("cover.gif")
        .exists());

    let missing = h.tmp.path().join("nope.jpg");
    let err = h
        .service
        .apply_cover_file(&id, missing.to_str().unwrap())
        .unwrap_err()
        .to_string();
    assert!(err.contains("nope.jpg") || err.to_lowercase().contains("not found"));
}

#[test]
fn fetch_covers_returns_outcome_for_the_cover_dialog() {
    let h = harness_with_http(Box::new(MockHttp {
        ol: OL_COVER_JSON,
        bytes: None,
    }));
    let library = h.tmp.path().join("library");
    h.service.set_library(library.to_str().unwrap()).unwrap();
    let books = h
        .service
        .import_files(&[fixture("sample.epub")])
        .unwrap()
        .books;
    let outcome = h.service.fetch_covers(&books[0].id).unwrap();
    assert!(outcome.errors.is_empty());
}
