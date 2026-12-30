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
            ..Default::default()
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
    assert_eq!(book.meta.tags, vec!["favorite"]);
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
fn clearing_series_and_tag_removes_them() {
    let tmp = TempDir::new().unwrap();
    let src = copy_fixture("sample.epub", tmp.path());
    let mut lib = Library::open(tmp.path().join(".lib")).unwrap();
    lib.import_files(&[src]).unwrap();
    let id = lib.list_books().unwrap()[0].id.clone();

    lib.update_meta(
        &id,
        MetaPatch {
            series: Some(Some("Saga".into())),
            tag: Some(Some("keep".into())),
            ..Default::default()
        },
    )
    .unwrap();
    let cleared = lib
        .update_meta(
            &id,
            MetaPatch {
                series: Some(None),
                tag: Some(None),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(cleared.meta.series, None);
    assert!(cleared.meta.tags.is_empty());

    // The cleared state also survives a rebuild.
    let books = lib.rebuild_index().unwrap();
    assert_eq!(books[0].meta.series, None);
    assert!(books[0].meta.tags.is_empty());
}

#[test]
fn zero_byte_file_is_rejected() {
    let tmp = TempDir::new().unwrap();
    let empty = tmp.path().join("empty.txt");
    std::fs::write(&empty, b"").unwrap();
    let mut lib = Library::open(tmp.path().join(".lib")).unwrap();
    let err = lib.import_files(&[empty]).expect_err("empty file rejected");
    assert!(matches!(err, CoreError::Metadata(_)));
    assert!(lib.list_books().unwrap().is_empty());
}

#[test]
fn rebuild_ignores_cover_files_and_recreates_a_missing_sidecar() {
    let tmp = TempDir::new().unwrap();
    let src = copy_fixture("sample.epub", tmp.path());
    let mut lib = Library::open(tmp.path().join(".lib")).unwrap();
    lib.import_files(&[src]).unwrap();
    let id = lib.list_books().unwrap()[0].id.clone();
    std::fs::remove_file(lib.book_dir(&id).join("metadata.json")).unwrap();

    let books = lib.rebuild_index().unwrap();
    assert_eq!(books.len(), 1);
    let formats: Vec<_> = books[0].formats.iter().map(|f| f.ext.as_str()).collect();
    assert_eq!(formats, vec!["epub"], "cover.png is not a format");
    assert_eq!(books[0].meta.cover.as_deref(), Some("cover.png"));
    assert!(
        lib.book_dir(&id).join("metadata.json").is_file(),
        "sidecar is recreated for the next rebuild"
    );
}

#[test]
fn sidecar_cover_path_cannot_escape_the_book_directory() {
    let tmp = TempDir::new().unwrap();
    let src = copy_fixture("plain.epub", tmp.path());
    let mut lib = Library::open(tmp.path().join(".lib")).unwrap();
    lib.import_files(&[src]).unwrap();
    let id = lib.list_books().unwrap()[0].id.clone();
    let outside = tmp.path().join("secret.png");
    std::fs::write(&outside, b"secret").unwrap();

    // Tamper with the sidecar to point at a file outside the library.
    let sidecar_path = lib.book_dir(&id).join("metadata.json");
    let text = std::fs::read_to_string(&sidecar_path).unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&text).unwrap();
    json["cover"] = serde_json::Value::String("../secret.png".to_string());
    std::fs::write(&sidecar_path, serde_json::to_string(&json).unwrap()).unwrap();

    let books = lib.rebuild_index().unwrap();
    assert_eq!(books[0].meta.cover, None, "unsafe cover path is dropped");

    let err = lib
        .checked_file_path(&id, "../secret.png")
        .expect_err("traversal refused");
    assert!(matches!(err, CoreError::InvalidLibrary(_)));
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
    assert_eq!(updated.meta.tags, vec!["to read"]);
}

#[test]
fn delete_moves_the_book_folder_to_the_hidden_trash() {
    let tmp = TempDir::new().unwrap();
    let epub = copy_fixture("sample.epub", tmp.path());
    let docx = copy_fixture("sample.docx", tmp.path());
    let mut lib = Library::open(tmp.path().join(".lib")).unwrap();
    lib.import_files(&[epub, docx]).unwrap();
    let books = lib.list_books().unwrap();
    assert_eq!(books.len(), 2);
    let target = books
        .iter()
        .find(|b| b.meta.title == "The Sample Book")
        .unwrap()
        .id
        .clone();

    lib.delete_book(&target).unwrap();

    let after = lib.list_books().unwrap();
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].meta.title, "The Sample Doc");
    assert!(!lib.book_dir(&target).exists());
    let trash = lib.root().join(".calibre-lite/trash");
    let entries: Vec<_> = std::fs::read_dir(&trash)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .collect();
    assert_eq!(entries.len(), 1);
    assert!(entries[0]
        .file_name()
        .to_string_lossy()
        .starts_with(&target));
    assert!(entries[0].path().join("sample.epub").is_file());

    // A rebuild never resurrects a trashed book.
    let rebuilt = lib.rebuild_index().unwrap();
    assert_eq!(rebuilt.len(), 1);
    assert_eq!(rebuilt[0].meta.title, "The Sample Doc");
}

#[test]
fn delete_unknown_or_unsafe_ids_errors_and_changes_nothing() {
    let tmp = TempDir::new().unwrap();
    let epub = copy_fixture("sample.epub", tmp.path());
    let mut lib = Library::open(tmp.path().join(".lib")).unwrap();
    lib.import_files(&[epub]).unwrap();
    let id = lib.list_books().unwrap()[0].id.clone();

    let err = lib.delete_book("missing-id").expect_err("unknown id");
    assert!(matches!(err, CoreError::InvalidLibrary(_)));
    let err = lib.delete_book("../escape").expect_err("unsafe id");
    assert!(matches!(err, CoreError::InvalidLibrary(_)));
    assert_eq!(lib.list_books().unwrap().len(), 1);

    lib.delete_book(&id).unwrap();
    let err = lib.delete_book(&id).expect_err("already deleted");
    assert!(matches!(err, CoreError::InvalidLibrary(_)));
}

#[test]
fn bulk_update_sets_tag_and_clears_series_without_touching_other_books() {
    let tmp = TempDir::new().unwrap();
    let srcs = [
        copy_fixture("sample.epub", tmp.path()),
        copy_fixture("other.pdf", tmp.path()),
        copy_fixture("sample.docx", tmp.path()),
        copy_fixture("sample.txt", tmp.path()),
    ];
    let mut lib = Library::open(tmp.path().join(".lib")).unwrap();
    lib.import_files(&srcs).unwrap();
    let all = lib.list_books().unwrap();
    assert_eq!(all.len(), 4);

    let selected: Vec<String> = all
        .iter()
        .filter(|b| b.meta.title != "sample")
        .map(|b| b.id.clone())
        .collect();
    let untouched = all
        .iter()
        .find(|b| b.meta.title == "sample")
        .unwrap()
        .id
        .clone();

    // Give one selected book a series first so the clear has something to remove.
    lib.update_meta(
        &selected[0],
        MetaPatch {
            series: Some(Some("Old Saga".into())),
            ..Default::default()
        },
    )
    .unwrap();

    let updated = lib
        .update_many(
            &selected,
            MetaPatch {
                series: Some(None),
                tag: Some(Some("sci-fi".into())),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(updated.len(), 3);
    for book in &updated {
        assert_eq!(book.meta.tags, vec!["sci-fi"]);
        assert_eq!(book.meta.series, None);
    }

    // The fourth book is untouched.
    let other = lib
        .list_books()
        .unwrap()
        .into_iter()
        .find(|b| b.id == untouched)
        .unwrap();
    assert!(other.meta.tags.is_empty());
    assert_eq!(other.meta.series, None);

    // Persisted in sidecars: reopening the library shows the change.
    let reopened = Library::open(tmp.path().join(".lib")).unwrap();
    let books = reopened.list_books().unwrap();
    for id in &selected {
        let b = books.iter().find(|b| &b.id == id).unwrap();
        assert_eq!(b.meta.tags, vec!["sci-fi"]);
        assert_eq!(b.meta.series, None);
    }
}

#[test]
fn bulk_update_rejects_empty_and_unknown_selections_atomically() {
    let tmp = TempDir::new().unwrap();
    let epub = copy_fixture("sample.epub", tmp.path());
    let docx = copy_fixture("sample.docx", tmp.path());
    let mut lib = Library::open(tmp.path().join(".lib")).unwrap();
    lib.import_files(&[epub, docx]).unwrap();
    let good = lib
        .list_books()
        .unwrap()
        .into_iter()
        .find(|b| b.meta.title == "The Sample Book")
        .unwrap()
        .id;

    let err = lib
        .update_many(
            &[],
            MetaPatch {
                tag: Some(Some("x".into())),
                ..Default::default()
            },
        )
        .expect_err("empty selection");
    assert!(matches!(err, CoreError::InvalidLibrary(_)));

    let err = lib
        .update_many(
            &[good.clone(), "missing-id".to_string()],
            MetaPatch {
                tag: Some(Some("x".into())),
                ..Default::default()
            },
        )
        .expect_err("unknown id");
    assert!(matches!(err, CoreError::InvalidLibrary(_)));
    // The valid book was not modified either (validated before any write).
    let book = lib.get_book(&good).unwrap().unwrap();
    assert!(book.meta.tags.is_empty());
}

#[test]
fn update_meta_handles_rating_pubdate_comments_and_identifiers() {
    use std::collections::BTreeMap;
    let tmp = TempDir::new().unwrap();
    let src = copy_fixture("sample.epub", tmp.path());
    let mut lib = Library::open(tmp.path().join("library")).unwrap();
    let book = lib.import_files(&[src]).unwrap().remove(0);
    let mut ids = BTreeMap::new();
    ids.insert("isbn".to_string(), "9783161484100".to_string());
    ids.insert("google".to_string(), "g1".to_string());
    let updated = lib
        .update_meta(
            &book.id,
            MetaPatch {
                rating: Some(Some(4.5)),
                pubdate: Some(Some("1921-05-01".to_string())),
                comments: Some(Some("A great book".to_string())),
                identifiers: Some(ids),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(updated.meta.rating, Some(4.5));
    assert_eq!(updated.meta.pubdate.as_deref(), Some("1921-05-01"));
    assert_eq!(updated.meta.year, Some(1921));
    assert_eq!(updated.meta.comments.as_deref(), Some("A great book"));
    assert_eq!(updated.meta.isbn.as_deref(), Some("9783161484100"));
    assert_eq!(
        updated.meta.identifiers.get("google").map(String::as_str),
        Some("g1")
    );
    // Round-trip through the sidecar and index.
    drop(lib);
    let lib = Library::open(tmp.path().join("library")).unwrap();
    let reloaded = lib.get_book(&book.id).unwrap().unwrap();
    assert_eq!(reloaded.meta.rating, Some(4.5));
    assert_eq!(reloaded.meta.pubdate.as_deref(), Some("1921-05-01"));
    assert_eq!(reloaded.meta.comments.as_deref(), Some("A great book"));
    assert_eq!(
        reloaded.meta.identifiers.get("isbn").map(String::as_str),
        Some("9783161484100")
    );
}

#[test]
fn update_meta_rejects_bad_rating_pubdate_and_identifier_keys() {
    let tmp = TempDir::new().unwrap();
    let src = copy_fixture("sample.epub", tmp.path());
    let mut lib = Library::open(tmp.path().join("library")).unwrap();
    let book = lib.import_files(&[src]).unwrap().remove(0);
    for patch in [
        MetaPatch {
            rating: Some(Some(7.0)),
            ..Default::default()
        },
        MetaPatch {
            rating: Some(Some(f32::NAN)),
            ..Default::default()
        },
        MetaPatch {
            pubdate: Some(Some("20-1".into())),
            ..Default::default()
        },
        MetaPatch {
            pubdate: Some(Some("1921-13".into())),
            ..Default::default()
        },
    ] {
        let err = lib.update_meta(&book.id, patch).unwrap_err();
        assert!(matches!(err, CoreError::InvalidLibrary(_)), "{err}");
    }
    let mut ids = std::collections::BTreeMap::new();
    ids.insert("bad key".to_string(), "x".to_string());
    let err = lib
        .update_meta(
            &book.id,
            MetaPatch {
                identifiers: Some(ids),
                ..Default::default()
            },
        )
        .unwrap_err();
    assert!(matches!(err, CoreError::InvalidLibrary(_)));
    // Clearing works.
    let cleared = lib
        .update_meta(
            &book.id,
            MetaPatch {
                rating: Some(Some(4.0)),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(cleared.meta.rating, Some(4.0));
    let cleared = lib
        .update_meta(
            &book.id,
            MetaPatch {
                rating: Some(None),
                pubdate: Some(None),
                comments: Some(None),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(
        cleared.meta.rating.is_none()
            && cleared.meta.pubdate.is_none()
            && cleared.meta.comments.is_none()
    );
}

#[test]
fn opening_a_library_with_an_empty_index_rebuilds_from_sidecars() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().join("library");
    let src = copy_fixture("sample.epub", tmp.path());
    {
        let mut lib = Library::open(&root).unwrap();
        lib.import_files(&[src]).unwrap();
        assert_eq!(lib.list_books().unwrap().len(), 1);
    }
    std::fs::remove_file(root.join(".calibre-lite").join("index.sqlite")).unwrap();
    let reopened = Library::open(&root).unwrap();
    assert_eq!(reopened.list_books().unwrap().len(), 1);
    assert_eq!(
        reopened.list_books().unwrap()[0].meta.title,
        "The Sample Book"
    );
}

#[test]
fn remove_cover_deletes_file_and_clears_meta() {
    let tmp = TempDir::new().unwrap();
    let src = copy_fixture("sample.epub", tmp.path());
    let mut lib = Library::open(tmp.path().join("library")).unwrap();
    let book = lib.import_files(&[src]).unwrap().remove(0);
    assert!(book.meta.cover.is_some());
    let cover_path = lib.book_dir(&book.id).join(book.meta.cover.unwrap());
    assert!(cover_path.is_file());
    let updated = lib.remove_cover(&book.id).unwrap();
    assert!(updated.meta.cover.is_none());
    assert!(!cover_path.exists());
    let reread = lib.get_book(&book.id).unwrap().unwrap();
    assert!(reread.meta.cover.is_none());
}
