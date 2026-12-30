//! U6: Kindle send gates, settings persistence and mail delivery.

use calibre_lite_core::kindle::{
    check_format, check_size, friendly_smtp_message, send_to_kindle, Mailer, Outgoing,
    DEFAULT_MAX_BYTES,
};
use calibre_lite_core::settings::{MemorySecrets, SecretStore, SettingsStore};
use calibre_lite_core::{AppSettings, CoreError, KindleSettings};
use std::cell::RefCell;
use std::path::PathBuf;
use tempfile::TempDir;

struct RecordingMailer {
    sent: RefCell<Vec<Outgoing>>,
    fail_with: Option<String>,
}

impl RecordingMailer {
    fn new() -> Self {
        Self {
            sent: RefCell::new(Vec::new()),
            fail_with: None,
        }
    }
    fn failing(message: &str) -> Self {
        Self {
            sent: RefCell::new(Vec::new()),
            fail_with: Some(message.to_string()),
        }
    }
    fn sent(&self) -> Vec<Outgoing> {
        self.sent.borrow().clone()
    }
}

impl Mailer for RecordingMailer {
    fn send(&self, mail: &Outgoing) -> Result<(), CoreError> {
        self.sent.borrow_mut().push(mail.clone());
        match &self.fail_with {
            Some(msg) => Err(CoreError::Smtp(msg.clone())),
            None => Ok(()),
        }
    }

    fn test_connection(&self) -> Result<(), CoreError> {
        match &self.fail_with {
            Some(msg) => Err(CoreError::Smtp(msg.clone())),
            None => Ok(()),
        }
    }
}

fn good_settings() -> KindleSettings {
    KindleSettings {
        kindle_address: "reader@kindle.com".into(),
        smtp_host: "smtp.example.com".into(),
        smtp_port: 465,
        smtp_user: "me@example.com".into(),
    }
}

fn temp_file(name: &str, bytes: usize) -> (TempDir, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join(name);
    std::fs::write(&path, vec![0xABu8; bytes]).unwrap();
    (tmp, path)
}

#[test]
fn mobi_is_refused_before_any_mailer_call() {
    let (_tmp, path) = temp_file("book.mobi", 128);
    let mailer = RecordingMailer::new();
    let err = send_to_kindle(&mailer, &good_settings(), &path, "mobi", DEFAULT_MAX_BYTES)
        .expect_err("mobi refused");
    match err {
        CoreError::UnsupportedFormat(msg) => {
            assert!(msg.contains("EPUB, PDF, DOCX and TXT"));
            assert!(msg.contains(".mobi"));
        }
        other => panic!("expected UnsupportedFormat, got {other:?}"),
    }
    assert!(mailer.sent().is_empty(), "no mail constructed or sent");
}

#[test]
fn all_four_accepted_formats_pass_the_gate() {
    for ext in ["epub", "pdf", "docx", "txt", "EPUB"] {
        assert!(check_format(ext).is_ok(), "{ext} accepted");
    }
    assert!(check_format("azw3").is_err());
}

#[test]
fn oversize_file_is_refused() {
    let (_tmp, path) = temp_file("big.epub", 30);
    let mailer = RecordingMailer::new();
    let err = send_to_kindle(&mailer, &good_settings(), &path, "epub", 10).expect_err("too large");
    assert!(matches!(
        err,
        CoreError::TooLarge {
            size: 30,
            limit: 10
        }
    ));
    assert!(mailer.sent().is_empty());
}

#[test]
fn size_limit_boundary_is_inclusive() {
    assert!(check_size(10, 10).is_ok());
    assert!(check_size(11, 10).is_err());
}

#[test]
fn invalid_kindle_address_is_rejected() {
    let mut s = good_settings();
    s.kindle_address = "reader@example.com".into();
    let (_tmp, path) = temp_file("book.epub", 10);
    let mailer = RecordingMailer::new();
    let err = send_to_kindle(&mailer, &s, &path, "epub", DEFAULT_MAX_BYTES).expect_err("bad addr");
    match err {
        CoreError::InvalidSettings(msg) => assert!(msg.contains("@kindle.com")),
        other => panic!("expected InvalidSettings, got {other:?}"),
    }
    assert!(mailer.sent().is_empty());
}

#[test]
fn successful_send_passes_address_filename_and_bytes() {
    let (_tmp, path) = temp_file("My Book.epub", 1234);
    let mailer = RecordingMailer::new();
    send_to_kindle(&mailer, &good_settings(), &path, "epub", DEFAULT_MAX_BYTES).unwrap();
    let sent = mailer.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, "reader@kindle.com");
    assert_eq!(sent[0].from, "me@example.com");
    assert_eq!(sent[0].filename, "My Book.epub");
    assert_eq!(sent[0].bytes, vec![0xABu8; 1234]);
}

#[test]
fn mailer_failure_is_propagated_and_book_stays_unsent() {
    let (_tmp, path) = temp_file("book.epub", 10);
    let mailer = RecordingMailer::failing("SMTP authentication failed");
    let err = send_to_kindle(&mailer, &good_settings(), &path, "epub", DEFAULT_MAX_BYTES)
        .expect_err("send fails");
    assert!(matches!(err, CoreError::Smtp(_)));
    assert_eq!(mailer.sent().len(), 1);
}

#[test]
fn smtp_error_messages_never_echo_server_text_or_secrets() {
    // Server responses can echo the username, address or password; none may survive.
    let mapped = friendly_smtp_message(
        "535 5.7.8 authentication failed for me@example.com password=hunter2",
    );
    assert!(mapped.contains("authentication failed"));
    assert!(!mapped.contains("hunter2"));
    assert!(!mapped.contains("me@example.com"));

    let mapped = friendly_smtp_message("io error: connection refused to smtp.example.com");
    assert!(mapped.starts_with("could not connect"));
    assert!(!mapped.contains("smtp.example.com"));

    let mapped = friendly_smtp_message("unexpected response 421 secret-token");
    assert!(mapped.starts_with("sending failed"));
    assert!(!mapped.contains("secret-token"));
}

#[test]
fn clearing_a_field_with_json_null_reaches_update_meta() {
    use calibre_lite_core::MetaPatch;
    let patch: MetaPatch = serde_json::from_str(r#"{"series": null, "tag": "kept"}"#).unwrap();
    assert_eq!(patch.series, Some(None));
    assert_eq!(patch.tag, Some(Some("kept".to_string())));
    let absent: MetaPatch = serde_json::from_str("{}").unwrap();
    assert_eq!(absent.series, None);
    assert_eq!(absent.tag, None);
}

#[test]
fn settings_round_trip_without_storing_the_password() {
    let store = SettingsStore::in_memory().unwrap();
    let secrets = MemorySecrets::default();
    let settings = AppSettings {
        library_path: Some("/books".into()),
        kindle: good_settings(),
        max_attachment_bytes: 25 * 1024 * 1024,
        auto_fetch_metadata: false,
        watch_folder: None,
        ..Default::default()
    };
    store.save(&settings).unwrap();
    secrets.set_password("hunter2").unwrap();

    let loaded = store.load().unwrap();
    assert_eq!(loaded, settings);
    // The password lives only in the secret store, never in the settings DB.
    let raw = tempfile::NamedTempFile::new().unwrap();
    let file_store = SettingsStore::open(raw.path()).unwrap();
    file_store.save(&settings).unwrap();
    let bytes = String::from_utf8_lossy(&std::fs::read(raw.path()).unwrap()).into_owned();
    assert!(!bytes.contains("hunter2"));
    assert_eq!(secrets.get_password().unwrap().as_deref(), Some("hunter2"));
}

#[test]
fn empty_secret_store_returns_none() {
    let secrets = MemorySecrets::default();
    assert_eq!(secrets.get_password().unwrap(), None);
    secrets.set_password("x").unwrap();
    secrets.delete_password().unwrap();
    assert_eq!(secrets.get_password().unwrap(), None);
}
