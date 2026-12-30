//! U3: embedded metadata and cover extraction.

use calibre_lite_core::metadata;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

#[test]
fn epub_returns_title_author_and_cover() {
    let out = metadata::extract(&fixture("sample.epub")).expect("epub extracts");
    assert_eq!(out.meta.title, "The Sample Book");
    assert_eq!(out.meta.author, "Ada Author");
    let cover = out.cover.expect("epub cover present");
    assert_eq!(cover.ext, "png");
    assert!(cover.data.starts_with(&[0x89, b'P', b'N', b'G']));
}

#[test]
fn epub_without_cover_returns_none_cover() {
    let out = metadata::extract(&fixture("plain.epub")).expect("epub extracts");
    assert_eq!(out.meta.title, "Plain Book");
    assert!(out.cover.is_none());
}

#[test]
fn pdf_returns_title_and_author_without_cover() {
    let out = metadata::extract(&fixture("sample.pdf")).expect("pdf extracts");
    assert_eq!(out.meta.title, "The Sample PDF");
    assert_eq!(out.meta.author, "PDF Author");
    assert!(out.cover.is_none());
}

#[test]
fn docx_returns_title_and_author() {
    let out = metadata::extract(&fixture("sample.docx")).expect("docx extracts");
    assert_eq!(out.meta.title, "The Sample Doc");
    assert_eq!(out.meta.author, "Doc Author");
    assert!(out.cover.is_none());
}

#[test]
fn txt_derives_title_from_filename() {
    let out = metadata::extract(&fixture("sample.txt")).expect("txt extracts");
    assert_eq!(out.meta.title, "sample");
    assert_eq!(out.meta.author, "Unknown author");
}

#[test]
fn corrupt_epub_is_a_typed_error() {
    let err = metadata::extract(&fixture("corrupt.epub")).expect_err("must fail");
    match err {
        calibre_lite_core::CoreError::Metadata(msg) => assert!(msg.contains("corrupt.epub")),
        other => panic!("expected Metadata error, got {other:?}"),
    }
}

#[test]
fn encrypted_epub_falls_back_to_filename_metadata() {
    let out = metadata::extract(&fixture("encrypted.epub")).expect("still extracts");
    assert_eq!(out.meta.title, "encrypted");
    assert_eq!(out.meta.author, "Unknown author");
    assert!(out.cover.is_none());
}

#[test]
fn missing_file_is_not_found() {
    let err = metadata::extract(&fixture("does-not-exist.epub")).expect_err("must fail");
    assert!(matches!(err, calibre_lite_core::CoreError::NotFound(_)));
}

#[test]
fn calibre_opf_parses_description_rating_identifiers_and_date() {
    let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:opf="http://www.idpf.org/2007/opf">
    <dc:title>The Sample Book</dc:title>
    <dc:creator>Ada Author</dc:creator>
    <dc:publisher>Acme Press</dc:publisher>
    <dc:language>en</dc:language>
    <dc:date>1921-05-01T00:00:00+00:00</dc:date>
    <dc:description>&lt;p&gt;A &lt;b&gt;great&lt;/b&gt; book.&lt;/p&gt;</dc:description>
    <dc:subject>Fiction</dc:subject>
    <dc:identifier opf:scheme="ISBN">9783161484100</dc:identifier>
    <dc:identifier opf:scheme="GOOGLE">g1</dc:identifier>
    <meta name="calibre:rating" content="8"/>
    <meta name="calibre:series" content="Saga"/>
    <meta name="calibre:series_index" content="2"/>
  </metadata>
</package>"#;
    let meta = calibre_lite_core::calibre::parse_calibre_opf(xml).unwrap();
    assert_eq!(meta.publisher.as_deref(), Some("Acme Press"));
    assert_eq!(meta.language.as_deref(), Some("en"));
    assert_eq!(meta.comments.as_deref(), Some("A great book."));
    assert_eq!(meta.rating, Some(4.0));
    assert_eq!(meta.pubdate.as_deref(), Some("1921-05-01"));
    assert_eq!(meta.year, Some(1921));
    assert_eq!(meta.isbn.as_deref(), Some("9783161484100"));
    assert_eq!(
        meta.identifiers.get("google").map(String::as_str),
        Some("g1")
    );
    assert_eq!(meta.series.as_deref(), Some("Saga"));
    assert_eq!(meta.series_index, Some(2.0));
}
