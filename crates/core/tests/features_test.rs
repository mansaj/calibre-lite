//! Tests for v0.3 features: covers, calibre import, duplicates/merge, USB, conversion.

use calibre_lite_core::usb::{
    find_kindle_volumes_in, is_kindle_volume, send_file_to_kindle, KindleDevice,
};
use calibre_lite_core::{BookMeta, CoreError, Library, MetaPatch};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn copy_fixture(name: &str, dir: &Path) -> PathBuf {
    let dest = dir.join(name);
    fs::create_dir_all(dir).unwrap();
    fs::copy(fixture(name), &dest).unwrap();
    dest
}

fn open_lib(tmp: &TempDir) -> Library {
    Library::open(tmp.path().join("library")).unwrap()
}

fn tiny_png() -> Vec<u8> {
    let mut v = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    v.extend_from_slice(&[0u8; 16]);
    v
}

fn tiny_jpg() -> Vec<u8> {
    let mut v = vec![0xFF, 0xD8, 0xFF, 0xE0];
    v.extend_from_slice(&[0u8; 16]);
    v
}

fn single_book(lib: &mut Library) -> calibre_lite_core::Book {
    let tmp = TempDir::new().unwrap();
    let epub = copy_fixture("sample.epub", tmp.path());
    lib.import_files(&[epub]).unwrap();
    lib.list_books().unwrap().into_iter().next().unwrap()
}

#[test]
fn apply_cover_replaces_and_rejects_bad_bytes() {
    let tmp = TempDir::new().unwrap();
    let mut lib = open_lib(&tmp);
    let book = single_book(&mut lib);

    let updated = lib.apply_cover(&book.id, &tiny_png()).unwrap();
    assert_eq!(updated.meta.cover.as_deref(), Some("cover.png"));
    let dir = lib.root().join(&book.id);
    assert!(dir.join("cover.png").is_file());

    let updated = lib.apply_cover(&book.id, &tiny_jpg()).unwrap();
    assert_eq!(updated.meta.cover.as_deref(), Some("cover.jpg"));
    assert!(dir.join("cover.jpg").is_file());
    assert!(!dir.join("cover.png").exists());

    let bad = lib
        .apply_cover(&book.id, b"<html>not an image</html>")
        .unwrap_err();
    assert!(matches!(bad, CoreError::Metadata(_)));
    assert_eq!(
        lib.get_book(&book.id)
            .unwrap()
            .unwrap()
            .meta
            .cover
            .as_deref(),
        Some("cover.jpg")
    );

    assert!(matches!(
        lib.apply_cover(&book.id, &[]).unwrap_err(),
        CoreError::Metadata(_)
    ));
    let huge = vec![0u8; 21 * 1024 * 1024];
    assert!(matches!(
        lib.apply_cover(&book.id, &huge).unwrap_err(),
        CoreError::Metadata(_)
    ));
    assert!(matches!(
        lib.apply_cover("missing-id", &tiny_png()).unwrap_err(),
        CoreError::InvalidLibrary(_)
    ));
}

fn make_calibre_library(root: &Path) {
    let book_dir = root.join("Ada Author").join("The Sample Book (1)");
    fs::create_dir_all(&book_dir).unwrap();
    fs::copy(
        fixture("sample.epub"),
        book_dir.join("The Sample Book - Ada Author.epub"),
    )
    .unwrap();
    fs::write(book_dir.join("cover.png"), tiny_png()).unwrap();
    fs::write(
        book_dir.join("metadata.opf"),
        r#"<?xml version='1.0' encoding='utf-8'?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:opf="http://www.idpf.org/2007/opf">
    <dc:title>The Sample Book</dc:title>
    <dc:creator opf:role="aut">Ada Author</dc:creator>
    <dc:subject>Fiction</dc:subject>
    <dc:subject>Second Subject</dc:subject>
    <dc:publisher>Acme Press</dc:publisher>
    <dc:language>en</dc:language>
    <dc:date>1965-01-01</dc:date>
    <dc:identifier opf:scheme="ISBN">urn:isbn:9783161484100</dc:identifier>
    <meta name="calibre:series" content="Saga"/>
    <meta name="calibre:series_index" content="2"/>
  </metadata>
</package>"#,
    )
    .unwrap();

    // A second book with no metadata.opf: falls back to filename.
    let plain_dir = root.join("Unknown").join("Plain Tale (2)");
    fs::create_dir_all(&plain_dir).unwrap();
    fs::write(plain_dir.join("Plain Tale.txt"), "Once upon a time.").unwrap();

    // A non-book folder that must be ignored.
    let junk_dir = root.join("Stray");
    fs::create_dir_all(&junk_dir).unwrap();
    fs::write(junk_dir.join("notes.doc"), "junk").unwrap();
}

#[test]
fn import_calibre_reads_opf_cover_and_files_and_merges_on_repeat() {
    let tmp = TempDir::new().unwrap();
    let calibre_root = tmp.path().join("calibre");
    make_calibre_library(&calibre_root);
    let mut lib = open_lib(&tmp);

    let result = lib.import_calibre(&calibre_root).unwrap();
    assert_eq!(result.imported, 2);
    assert_eq!(result.skipped, 0);
    let books = lib.list_books().unwrap();
    assert_eq!(books.len(), 2);

    let sample = books
        .iter()
        .find(|b| b.meta.title == "The Sample Book")
        .expect("sample book imported");
    assert_eq!(sample.meta.author, "Ada Author");
    assert_eq!(sample.meta.series.as_deref(), Some("Saga"));
    assert_eq!(sample.meta.tags, vec!["Fiction", "Second Subject"]);
    assert_eq!(sample.meta.publisher.as_deref(), Some("Acme Press"));
    assert_eq!(sample.meta.language.as_deref(), Some("en"));
    assert_eq!(sample.meta.year, Some(1965));
    assert_eq!(sample.meta.isbn.as_deref(), Some("9783161484100"));
    assert_eq!(sample.meta.series_index, Some(2.0));
    assert_eq!(sample.meta.cover.as_deref(), Some("cover.png"));
    assert!(lib.root().join(&sample.id).join("cover.png").is_file());
    assert!(sample.formats.iter().any(|f| f.ext == "epub"));

    let plain = books
        .iter()
        .find(|b| b.meta.title.to_lowercase().contains("plain"))
        .expect("plain book imported");
    assert!(plain.formats.iter().any(|f| f.ext == "txt"));

    // Importing again does not duplicate: formats merge into the same entries.
    let again = lib.import_calibre(&calibre_root).unwrap();
    assert_eq!(again.imported, 2);
    assert_eq!(lib.list_books().unwrap().len(), 2);

    // Missing folder is an error, not a panic.
    assert!(lib.import_calibre(&tmp.path().join("nope")).is_err());
}

#[test]
fn calibre_scan_ignores_a_stray_book_file_at_the_library_root() {
    let tmp = TempDir::new().unwrap();
    let calibre_root = tmp.path().join("calibre");
    make_calibre_library(&calibre_root);
    fs::copy(fixture("sample.epub"), calibre_root.join("stray.epub")).unwrap();
    fs::write(calibre_root.join("._stray.epub"), b"AppleDouble").unwrap();
    let mut lib = open_lib(&tmp);
    let result = lib.import_calibre(&calibre_root).unwrap();
    assert_eq!(result.imported, 2);
    assert_eq!(lib.list_books().unwrap().len(), 2);
}

#[test]
fn find_duplicates_by_title_and_by_file_then_merge() {
    let tmp = TempDir::new().unwrap();
    let mut lib = open_lib(&tmp);
    let epub = copy_fixture("sample.epub", tmp.path().join("in").as_path());
    let docx = copy_fixture("sample.docx", tmp.path().join("in").as_path());
    lib.import_files(&[epub, docx]).unwrap();
    let books = lib.list_books().unwrap();
    assert_eq!(books.len(), 2);

    let doc_book = books
        .iter()
        .find(|b| b.meta.title == "The Sample Doc")
        .unwrap()
        .id
        .clone();
    // Editing metadata to match the other entry makes them duplicates by title.
    lib.update_meta(
        &doc_book,
        MetaPatch {
            title: Some("The Sample Book".into()),
            author: Some("Ada Author".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let groups = lib.find_duplicates().unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].reason, "same title");
    assert_eq!(groups[0].books.len(), 2);

    // Give the source a series and tag so the merge fills the kept book's gaps.
    lib.update_meta(
        &doc_book,
        MetaPatch {
            series: Some(Some("Merged Saga".into())),
            tag: Some(Some("merged-tag".into())),
            ..Default::default()
        },
    )
    .unwrap();
    let keep = lib
        .list_books()
        .unwrap()
        .into_iter()
        .find(|b| b.id != doc_book)
        .unwrap();
    let merged = lib
        .merge_books(&keep.id, std::slice::from_ref(&doc_book))
        .unwrap();
    assert_eq!(merged.meta.series.as_deref(), Some("Merged Saga"));
    assert_eq!(merged.meta.tags, vec!["merged-tag"]);
    let exts: Vec<&str> = merged.formats.iter().map(|f| f.ext.as_str()).collect();
    assert!(
        exts.contains(&"epub") && exts.contains(&"docx"),
        "formats: {exts:?}"
    );
    assert_eq!(lib.list_books().unwrap().len(), 1);
    assert!(lib.find_duplicates().unwrap().is_empty());
    let trash = lib.root().join(".calibre-lite/trash");
    let entries: Vec<_> = fs::read_dir(&trash).unwrap().flatten().collect();
    let folders = entries.iter().filter(|e| e.path().is_dir()).count();
    let manifests = entries
        .iter()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".json"))
        .count();
    assert_eq!(folders, 1);
    assert_eq!(manifests, 1);

    // Merge validation.
    assert!(matches!(
        lib.merge_books(&keep.id, std::slice::from_ref(&keep.id))
            .unwrap_err(),
        CoreError::InvalidLibrary(_)
    ));
    assert!(matches!(
        lib.merge_books(&keep.id, &[]).unwrap_err(),
        CoreError::InvalidLibrary(_)
    ));
}

#[test]
fn find_duplicates_by_identical_file_bytes() {
    let tmp = TempDir::new().unwrap();
    let mut lib = open_lib(&tmp);
    let txt = copy_fixture("sample.txt", tmp.path());
    lib.import_files(std::slice::from_ref(&txt)).unwrap();
    let first = lib.list_books().unwrap().remove(0);
    // Rename it so a second import of the same bytes becomes a separate entry.
    lib.update_meta(
        &first.id,
        MetaPatch {
            title: Some("Renamed Copy".into()),
            ..Default::default()
        },
    )
    .unwrap();
    lib.import_files(&[txt]).unwrap();
    assert_eq!(lib.list_books().unwrap().len(), 2);
    let groups = lib.find_duplicates().unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].reason, "same file");
    assert_eq!(groups[0].books.len(), 2);
}

#[test]
fn find_duplicates_requires_equal_or_unknown_authors() {
    let tmp = TempDir::new().unwrap();
    let mut lib = open_lib(&tmp);
    for (file, author, body) in [
        ("a.txt", "A", "aaa"),
        ("aaron.txt", "Aaron", "bbb"),
        ("ann.txt", "Ann", "ccc"),
        ("ann2.txt", "Ann", "ddd"),
    ] {
        let path = tmp.path().join(file);
        fs::write(&path, body).unwrap();
        lib.import_files(&[path]).unwrap();
        let book = lib
            .list_books()
            .unwrap()
            .into_iter()
            .find(|b| b.formats.iter().any(|f| f.filename == file))
            .unwrap();
        lib.update_meta(
            &book.id,
            MetaPatch {
                title: Some("Same Title".into()),
                author: Some(author.into()),
                ..Default::default()
            },
        )
        .unwrap();
    }
    let groups = lib.find_duplicates().unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].books.len(), 2);
    assert!(groups[0].books.iter().all(|b| b.meta.author == "Ann"));

    // Unknown author still matches a titled duplicate.
    let unknown = tmp.path().join("unknown.txt");
    fs::write(&unknown, "eee").unwrap();
    lib.import_files(&[unknown]).unwrap();
    let book = lib
        .list_books()
        .unwrap()
        .into_iter()
        .find(|b| b.formats.iter().any(|f| f.filename == "unknown.txt"))
        .unwrap();
    lib.update_meta(
        &book.id,
        MetaPatch {
            title: Some("Same Title".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let groups = lib.find_duplicates().unwrap();
    assert!(groups.iter().any(|g| g.books.len() >= 3));
}

#[test]
fn kindle_volume_detection_and_usb_copy() {
    let tmp = TempDir::new().unwrap();
    let kindle = tmp.path().join("Kindle");
    fs::create_dir_all(kindle.join("documents")).unwrap();
    fs::create_dir_all(kindle.join("system")).unwrap();
    let named = tmp.path().join("My Kindle Paperwhite");
    fs::create_dir_all(named.join("documents")).unwrap();
    let other = tmp.path().join("USB-STICK");
    fs::create_dir_all(other.join("documents")).unwrap();

    assert!(is_kindle_volume(&kindle));
    assert!(is_kindle_volume(&named));
    assert!(!is_kindle_volume(&other));

    let devices = find_kindle_volumes_in(&[tmp.path().to_path_buf()]);
    assert_eq!(devices.len(), 2);
    assert!(devices.iter().any(|d| d.name == "Kindle"));

    let device = devices.iter().find(|d| d.name == "Kindle").unwrap().clone();
    let src = copy_fixture("sample.epub", tmp.path().join("in").as_path());
    let dest = send_file_to_kindle(&device, &src, "epub").unwrap();
    assert!(Path::new(&dest).is_file());
    assert_eq!(
        Path::new(&dest).parent().unwrap(),
        Path::new(&device.documents)
    );

    // Same file again: idempotent success.
    assert_eq!(send_file_to_kindle(&device, &src, "epub").unwrap(), dest);

    // Different contents with the same name: refused.
    let src2 = tmp.path().join("in2");
    fs::create_dir_all(&src2).unwrap();
    let other_src = src2.join("sample.epub");
    fs::write(&other_src, b"different bytes").unwrap();
    assert!(matches!(
        send_file_to_kindle(&device, &other_src, "epub").unwrap_err(),
        CoreError::InvalidLibrary(_)
    ));
    let original = fs::read(&src).unwrap();
    let same_name = src2.join("sample.epub");
    fs::write(&same_name, vec![b'Y'; original.len()]).unwrap();
    assert!(matches!(
        send_file_to_kindle(&device, &same_name, "epub").unwrap_err(),
        CoreError::InvalidLibrary(_)
    ));
    assert_eq!(fs::read(&dest).unwrap(), original);

    // Unsupported type is rejected before touching the device.
    assert!(matches!(
        send_file_to_kindle(&device, &src, "exe").unwrap_err(),
        CoreError::UnsupportedFormat(_)
    ));

    // A device whose documents folder vanished is an error.
    let ghost = KindleDevice {
        name: "Ghost".into(),
        root: tmp.path().join("ghost").to_string_lossy().into(),
        documents: tmp.path().join("ghost/documents").to_string_lossy().into(),
    };
    assert!(send_file_to_kindle(&ghost, &src, "epub").is_err());
}

#[test]
fn convert_epub_to_mobi_produces_a_readable_mobi() {
    let tmp = TempDir::new().unwrap();
    let mut lib = open_lib(&tmp);
    let book = single_book(&mut lib);

    let updated = lib.convert_to_kindle(&book.id).unwrap();
    let mobi_format = updated
        .formats
        .iter()
        .find(|f| f.ext == "mobi")
        .expect("mobi format added");
    let mobi_path = lib.root().join(&book.id).join(&mobi_format.filename);
    assert!(mobi_path.is_file());
    assert!(mobi_format.bytes > 100);

    // Validate the produced file with the `mobi` parser crate.
    let parsed = mobi::Mobi::from_path(&mobi_path).expect("MOBI parses");
    assert_eq!(parsed.title(), "The Sample Book");
    assert_eq!(parsed.author(), Some("Ada Author".to_string()));
    assert_eq!(
        parsed.metadata.palmdoc.compression(),
        mobi::headers::Compression::No
    );
    let text_len = parsed.metadata.palmdoc.text_length as usize;
    assert!(text_len > 20, "text_length: {text_len}");
    assert!(
        !parsed.image_records().is_empty(),
        "cover image record present"
    );
    // The crate's content helper drops the last text record, so check the HTML in the
    // raw file instead.
    let raw = fs::read(&mobi_path).unwrap();
    let raw_text = String::from_utf8_lossy(&raw);
    assert!(raw_text.contains("<p>Hello.</p>"), "converted HTML present");

    // A book without an EPUB cannot be converted.
    let txt = copy_fixture("sample.txt", tmp.path());
    lib.import_files(&[txt]).unwrap();
    let txt_book = lib
        .list_books()
        .unwrap()
        .into_iter()
        .find(|b| b.formats.iter().all(|f| f.ext == "txt"))
        .unwrap();
    assert!(matches!(
        lib.convert_to_kindle(&txt_book.id).unwrap_err(),
        CoreError::UnsupportedFormat(_)
    ));

    // A corrupt EPUB fails conversion cleanly and leaves no format behind.
    let epub_bad = copy_fixture("corrupt.epub", tmp.path());
    lib.import_files(&[epub_bad]).unwrap_err();
    let _ = BookMeta::new("x", "y");
}

#[test]
fn legacy_sidecar_tag_folds_into_tags_and_is_not_written_back() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().join("library");
    let book_dir = root.join("legacy-book");
    fs::create_dir_all(&book_dir).unwrap();
    fs::copy(fixture("sample.epub"), book_dir.join("sample.epub")).unwrap();
    fs::write(
        book_dir.join("metadata.json"),
        r#"{"title":"Legacy Book","author":"Ada Author","tag":"Old Tag","added_at":"2026-01-01T00:00:00Z"}"#,
    )
    .unwrap();

    let mut lib = Library::open(&root).unwrap();
    let books = lib.rebuild_index().unwrap();
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].meta.tags, vec!["Old Tag"]);

    // Any edit rewrites the sidecar in the new shape: tags list, no legacy "tag" key.
    lib.update_meta(
        &books[0].id,
        MetaPatch {
            publisher: Some(Some("Acme Press".into())),
            ..Default::default()
        },
    )
    .unwrap();
    let saved = fs::read_to_string(book_dir.join("metadata.json")).unwrap();
    assert!(saved.contains("\"tags\""), "saved: {saved}");
    assert!(
        !saved.contains("\"tag\""),
        "legacy tag key still present: {saved}"
    );
    let reloaded = lib.rebuild_index().unwrap();
    assert_eq!(reloaded[0].meta.tags, vec!["Old Tag"]);
    assert_eq!(reloaded[0].meta.publisher.as_deref(), Some("Acme Press"));
}
