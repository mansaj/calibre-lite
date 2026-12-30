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

struct MockHttp;

impl HttpClient for MockHttp {
    fn get(&self, _url: &str) -> Result<String, String> {
        Ok(OL_JSON.to_string())
    }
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
        Box::new(MockHttp),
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
        .cover_data_url(&id)
        .unwrap()
        .expect("cover present");
    assert!(url.starts_with("data:image/png;base64,"));
}

#[test]
fn fetch_metadata_uses_the_metadata_source() {
    let h = harness();
    let books = with_library_and_books(&h);
    let candidates = h.service.fetch_metadata(&books[0].id).unwrap();
    assert_eq!(candidates.len(), 2);
    assert_eq!(candidates[0].source, "openlibrary");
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
        Box::new(MockHttp),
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

    let books = h.service.import_folder(src.to_str().unwrap()).unwrap();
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
        .unwrap();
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
        assert_eq!(b.meta.tag.as_deref(), Some("sci-fi"));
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
