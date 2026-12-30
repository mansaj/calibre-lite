//! Calibre import: metadata.db is canonical, multi-author support, filename fallback,
//! and duplicate record merging.

use calibre_lite_core::{calibre, util, Library};
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn tiny_png() -> Vec<u8> {
    let mut v = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    v.extend_from_slice(&[0u8; 16]);
    v
}

fn create_db(root: &Path) {
    let conn = Connection::open(root.join("metadata.db")).unwrap();
    conn.execute_batch(
        r#"
        CREATE TABLE books (id INTEGER PRIMARY KEY, title TEXT, path TEXT, series_index REAL, pubdate TEXT, has_cover INTEGER DEFAULT 0);
        CREATE TABLE authors (id INTEGER PRIMARY KEY, name TEXT);
        CREATE TABLE books_authors_link (id INTEGER PRIMARY KEY, book INTEGER, author INTEGER);
        CREATE TABLE tags (id INTEGER PRIMARY KEY, name TEXT);
        CREATE TABLE books_tags_link (id INTEGER PRIMARY KEY, book INTEGER, tag INTEGER);
        CREATE TABLE publishers (id INTEGER PRIMARY KEY, name TEXT);
        CREATE TABLE books_publishers_link (id INTEGER PRIMARY KEY, book INTEGER, publisher INTEGER);
        CREATE TABLE languages (id INTEGER PRIMARY KEY, lang_code TEXT);
        CREATE TABLE books_languages_link (id INTEGER PRIMARY KEY, book INTEGER, lang_code INTEGER, item_order INTEGER DEFAULT 0);
        CREATE TABLE series (id INTEGER PRIMARY KEY, name TEXT);
        CREATE TABLE books_series_link (id INTEGER PRIMARY KEY, book INTEGER, series INTEGER);
        CREATE TABLE ratings (id INTEGER PRIMARY KEY, rating INTEGER);
        CREATE TABLE books_ratings_link (id INTEGER PRIMARY KEY, book INTEGER, rating INTEGER);
        CREATE TABLE comments (id INTEGER PRIMARY KEY, book INTEGER, text TEXT);
        CREATE TABLE identifiers (id INTEGER PRIMARY KEY, book INTEGER, type TEXT, val TEXT);
        "#,
    )
    .unwrap();
    conn.execute_batch(
        r#"
        INSERT INTO books VALUES (1, 'Canonical Title', 'Ada Author/Canonical Title (1)', 2.0, '1965-01-02 00:00:00+00:00', 1);
        INSERT INTO books VALUES (2, 'Canonical Title', 'Bob Writer/Canonical Title (2)', 2.0, '1965-01-02 00:00:00+00:00', 0);
        INSERT INTO authors VALUES (1, 'Ada Author'), (2, 'Bob Writer');
        INSERT INTO books_authors_link VALUES (1, 1, 1), (2, 1, 2), (3, 2, 2), (4, 2, 1);
        INSERT INTO tags VALUES (1, 'Fiction'), (2, 'Second Subject');
        INSERT INTO books_tags_link VALUES (1, 1, 1), (2, 1, 2);
        INSERT INTO publishers VALUES (1, 'Acme Press');
        INSERT INTO books_publishers_link VALUES (1, 1, 1);
        INSERT INTO languages VALUES (1, 'eng');
        INSERT INTO books_languages_link VALUES (1, 1, 1, 0);
        INSERT INTO series VALUES (1, 'Saga');
        INSERT INTO books_series_link VALUES (1, 1, 1);
        INSERT INTO ratings VALUES (1, 8);
        INSERT INTO books_ratings_link VALUES (1, 1, 1);
        INSERT INTO comments VALUES (1, 1, '<p>Great <b>book</b>.</p>');
        INSERT INTO identifiers VALUES (1, 1, 'isbn', '9783161484100'), (2, 1, 'google', 'abc123'), (3, 1, 'amazon', 'B00TEST');
        "#,
    )
    .unwrap();
}

fn make_db_library(root: &Path) {
    let d1 = root.join("Ada Author").join("Canonical Title (1)");
    fs::create_dir_all(&d1).unwrap();
    fs::copy(
        fixture("sample.epub"),
        d1.join("Canonical Title - Ada Author.epub"),
    )
    .unwrap();
    fs::copy(
        fixture("sample.epub"),
        d1.join("Canonical Title - Ada Author.mobi"),
    )
    .unwrap();
    fs::write(d1.join("cover.png"), tiny_png()).unwrap();
    // Stale OPF that must lose to metadata.db.
    fs::write(
        d1.join("metadata.opf"),
        r#"<?xml version='1.0' encoding='utf-8'?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>Stale OPF Title</dc:title>
    <dc:creator>Wrong Author</dc:creator>
  </metadata>
</package>"#,
    )
    .unwrap();

    let d2 = root.join("Bob Writer").join("Canonical Title (2)");
    fs::create_dir_all(&d2).unwrap();
    fs::copy(
        fixture("sample.epub"),
        d2.join("Canonical Title - Bob Writer.mobi"),
    )
    .unwrap();

    // Orphan folder left over from a deleted calibre record; not in metadata.db.
    let orphan = root.join("Orphan Author").join("Orphan Book (99)");
    fs::create_dir_all(&orphan).unwrap();
    fs::copy(fixture("sample.epub"), orphan.join("Orphan Book.epub")).unwrap();
    fs::write(
        orphan.join("metadata.opf"),
        r#"<?xml version='1.0' encoding='utf-8'?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>Orphan Book</dc:title>
    <dc:creator>Orphan Author</dc:creator>
  </metadata>
</package>"#,
    )
    .unwrap();

    create_db(root);
}

#[test]
fn calibre_db_is_canonical_keeps_all_authors_and_merges_duplicate_records() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().join("calibre");
    make_db_library(&root);
    let entries = calibre::scan(&root).unwrap();
    assert_eq!(entries.len(), 2, "only active metadata.db records scanned");

    let mut lib = Library::open(tmp.path().join("library")).unwrap();
    let result = lib.import_calibre(&root).unwrap();
    assert_eq!(result.imported, 2);
    let books = lib.list_books().unwrap();
    assert_eq!(
        books.len(),
        1,
        "duplicate calibre records merge into one book"
    );
    let book = &books[0];
    assert_eq!(book.meta.title, "Canonical Title");
    assert_eq!(book.meta.author, "Ada Author & Bob Writer");
    assert_eq!(book.meta.series.as_deref(), Some("Saga"));
    assert_eq!(book.meta.series_index, Some(2.0));
    assert_eq!(book.meta.tags, vec!["Fiction", "Second Subject"]);
    assert_eq!(book.meta.publisher.as_deref(), Some("Acme Press"));
    assert_eq!(book.meta.language.as_deref(), Some("eng"));
    assert_eq!(book.meta.year, Some(1965));
    assert_eq!(book.meta.pubdate.as_deref(), Some("1965-01-02"));
    assert_eq!(book.meta.rating, Some(4.0));
    assert!(book
        .meta
        .comments
        .as_deref()
        .is_some_and(|c| c.contains("Great book")));
    assert_eq!(book.meta.isbn.as_deref(), Some("9783161484100"));
    assert_eq!(
        book.meta.identifiers.get("google").map(String::as_str),
        Some("abc123")
    );
    assert_eq!(
        book.meta.identifiers.get("amazon").map(String::as_str),
        Some("B00TEST")
    );
    assert_eq!(book.meta.cover.as_deref(), Some("cover.png"));
    let exts: Vec<&str> = book.formats.iter().map(|f| f.ext.as_str()).collect();
    assert!(
        exts.contains(&"epub") && exts.contains(&"mobi"),
        "formats {exts:?}"
    );
    assert!(
        !books.iter().any(|b| b.meta.title == "Orphan Book"),
        "orphan folder not in metadata.db must not be imported"
    );
}

#[test]
fn calibre_import_splits_title_author_from_filename_without_opf() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().join("calibre");
    let dir = root.join("Jane Doe").join("Some Book (9)");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("Some Book - Jane Doe.txt"), "text").unwrap();

    let mut lib = Library::open(tmp.path().join("library")).unwrap();
    lib.import_calibre(&root).unwrap();
    let books = lib.list_books().unwrap();
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].meta.title, "Some Book");
    assert_eq!(books[0].meta.author, "Jane Doe");
}

#[test]
fn calibre_opf_joins_multiple_creators() {
    let meta = calibre::parse_calibre_opf(
        r#"<?xml version='1.0' encoding='utf-8'?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>Shared Book</dc:title>
    <dc:creator>Ada Author</dc:creator>
    <dc:creator>Bob Writer</dc:creator>
  </metadata>
</package>"#,
    )
    .unwrap();
    assert_eq!(meta.author, "Ada Author & Bob Writer");
}

#[test]
fn authors_similar_tolerates_initials_and_coauthor_order() {
    assert!(util::authors_similar(
        "Deepak Chopra",
        "Deepak Chopra M. D."
    ));
    assert!(util::authors_similar(
        "Ada Author & Bob Writer",
        "Bob Writer & Ada Author"
    ));
    assert!(!util::authors_similar(
        "Kenneth Blanchard",
        "Rana Muhammad Abbas"
    ));
    assert!(!util::authors_similar("Stephen King", "Tabitha King"));
}

#[test]
fn calibre_opf_strips_author_suffix_from_merged_title() {
    let meta = calibre::parse_calibre_opf(
        r#"<?xml version='1.0' encoding='utf-8'?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>22 King of Thorns - Mark Lawrence FORBIDDEN</dc:title>
    <dc:creator>Mark Lawrence FORBIDDEN</dc:creator>
  </metadata>
</package>"#,
    )
    .unwrap();
    assert_eq!(meta.title, "22 King of Thorns");
    assert_eq!(meta.author, "Mark Lawrence FORBIDDEN");
}
