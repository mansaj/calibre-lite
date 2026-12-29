//! U2: library store, sidecar metadata, multi-format entries, index rebuilds.

use calibre_lite_core::{CoreError, Library, MetaPatch};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn copy_fixture(name: &str, into: &Path) -> PathBuf {
    let dest = into.join(name);
    std::fs::copy(fixture(name), &dest).expect("copy fixture");
    dest
}

#[test]
fn import_epub_creates_book_dir_sidecar_and_row() {
    let tmp = TempDir::new().unwrap();
    let src = copy_fixture("sample.epub", tmp.path());
    let mut lib = Library::open(tmp.path().join("library")).unwrap();

    let books = lib.import_files(&[src]).unwrap();
    assert_eq!(books.len(), 1);
    let book = &books[0];
    assert_eq!(book.meta.title, "The Sample Book");
    assert_eq!(book.meta.author, "Ada Author");
    assert_eq!(book.formats.len(), 1);
    assert_eq!(book.formats[0].ext, "epub");
    assert_eq!(book.meta.cover.as_deref(), Some("cover.png"));

    let dir = lib.book_dir(&book.id);
    assert!(dir.join("sample.epub").is_file());
    assert!(dir.join("cover.png").is_file());
    let sidecar = std::fs::read_to_string(dir.join("metadata.json")).unwrap();
    assert!(sidecar.contains("The Sample Book"));
}

#[test]
fn import_matching_pdf_attaches_format_to_same_book() {
    let tmp = TempDir::new().unwrap();
    let epub = copy_fixture("sample.epub", tmp.path());
    let pdf = copy_fixture("same.pdf", tmp.path());
    let mut lib = Library::open(tmp.path().join("library")).unwrap();

    let books = lib.import_files(&[epub, pdf]).unwrap();
    assert_eq!(books.len(), 2, "each import returns the resulting book");
    let all = lib.list_books().unwrap();
    assert_eq!(all.len(), 1, "one entry for the same title and author");
    let formats: Vec<_> = all[0].formats.iter().map(|f| f.ext.as_str()).collect();
    assert_eq!(formats, vec!["epub", "pdf"]);
    assert_eq!(all[0].meta.title, "The Sample Book");
}

#[test]
fn import_same_title_different_author_creates_second_book() {
    let tmp = TempDir::new().unwrap();
    let epub = copy_fixture("sample.epub", tmp.path());
    let other = copy_fixture("other.pdf", tmp.path());
    let mut lib = Library::open(tmp.path().join("library")).unwrap();

    lib.import_files(&[epub, other]).unwrap();
    let all = lib.list_books().unwrap();
    assert_eq!(all.len(), 2);
    assert!(all.iter().any(|b| b.meta.author == "Ada Author"));
    assert!(all.iter().any(|b| b.meta.author == "Someone Else"));
}

#[test]
fn edits_survive_index_rebuild_with_both_formats() {
    let tmp = TempDir::new().unwrap();
    let epub = copy_fixture("sample.epub", tmp.path());
    let pdf = copy_fixture("same.pdf", tmp.path());
    let mut lib = Library::open(tmp.path().join(".lib")).unwrap();
    lib.import_files(&[epub, pdf]).unwrap();
    let id = lib.list_books().unwrap()[0].id.clone();

    lib.update_meta(
        &id,
        MetaPatch {
            title: Some("Edited Title".into()),
            author: None,
            series: Some(Some("The Series".into())),
            tag: Some(Some("favorite".into())),
        },
    )
    .unwrap();

    // Simulate losing the index by rebuilding from the folder and sidecars.
    let books = lib.rebuild_index().unwrap();
    assert_eq!(books.len(), 1);
    let book = &books[0];
    assert_eq!(book.id, id);
    assert_eq!(book.meta.title, "Edited Title");
    assert_eq!(book.meta.series.as_deref(), Some("The Series"));
    assert_eq!(book.meta.tag.as_deref(), Some("favorite"));
    assert_eq!(book.formats.len(), 2);
    assert_eq!(book.meta.cover.as_deref(), Some("cover.png"));
}

#[test]
fn rebuild_without_sidecar_derives_metadata_from_the_file() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().join(".lib");
    let mut lib = Library::open(&root).unwrap();
    let src = copy_fixture("sample.docx", tmp.path());
    lib.import_files(&[src]).unwrap();
    let id = lib.list_books().unwrap()[0].id.clone();
    let sidecar = lib.book_dir(&id).join("metadata.json");
    assert!(sidecar.is_file());
    std::fs::remove_file(&sidecar).unwrap();

    let books = lib.rebuild_index().unwrap();
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].meta.title, "The Sample Doc");
    assert_eq!(books[0].meta.author, "Doc Author");
}

#[test]
fn corrupt_import_returns_error_and_leaves_no_partial_book_dir() {
    let tmp = TempDir::new().unwrap();
    let mut lib = Library::open(tmp.path().join(".lib")).unwrap();
    let bad = copy_fixture("corrupt.epub", tmp.path());
    let err = lib.import_files(&[bad]).expect_err("must fail");
    assert!(matches!(err, CoreError::Metadata(_)));
    assert!(lib.list_books().unwrap().is_empty());
    let entries: Vec<_> = std::fs::read_dir(lib.root())
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name() != ".calibre-lite")
        .collect();
    assert!(entries.is_empty(), "no book directory was created");
}

#[test]
fn rebuild_empty_library_is_empty_not_an_error() {
    let tmp = TempDir::new().unwrap();
    let mut lib = Library::open(tmp.path().join(".lib")).unwrap();
    let books = lib.rebuild_index().unwrap();
    assert!(books.is_empty());
}

#[test]
fn update_meta_rejects_empty_title() {
    let tmp = TempDir::new().unwrap();
    let src = copy_fixture("sample.epub", tmp.path());
    let mut lib = Library::open(tmp.path().join(".lib")).unwrap();
    lib.import_files(&[src]).unwrap();
    let id = lib.list_books().unwrap()[0].id.clone();
    let err = lib
        .update_meta(
            &id,
            MetaPatch {
                title: Some("   ".into()),
                ..Default::default()
            },
        )
        .expect_err("empty title rejected");
    assert!(matches!(err, CoreError::InvalidLibrary(_)));
    assert_eq!(lib.list_books().unwrap()[0].meta.title, "The Sample Book");
}

#[test]
fn update_only_tag_leaves_title_and_author_unchanged() {
    let tmp = TempDir::new().unwrap();
    let src = copy_fixture("sample.epub", tmp.path());
    let mut lib = Library::open(tmp.path().join(".lib")).unwrap();
    lib.import_files(&[src]).unwrap();
    let id = lib.list_books().unwrap()[0].id.clone();
    let updated = lib
        .update_meta(
            &id,
            MetaPatch {
                tag: Some(Some("to read".into())),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(updated.meta.title, "The Sample Book");
    assert_eq!(updated.meta.author, "Ada Author");
    assert_eq!(updated.meta.tag.as_deref(), Some("to read"));
}
