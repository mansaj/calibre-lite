use base64::Engine;
use calibre_lite_core::{BookMeta, Library};
use image::ImageEncoder;
use std::path::PathBuf;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "calibre-lite-covers-{tag}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn png_bytes(width: u32, height: u32) -> Vec<u8> {
    let img = image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([(x % 256) as u8, (y % 256) as u8, 120])
    });
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&img, width, height, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}

fn make_library_with_cover(cover: &[u8], name: &str) -> (PathBuf, Library, String) {
    let root = temp_dir("lib");
    let id = "book-1".to_string();
    let dir = root.join(&id);
    std::fs::create_dir_all(&dir).unwrap();
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/sample.epub");
    std::fs::copy(fixture, dir.join("sample.epub")).unwrap();
    std::fs::write(dir.join(name), cover).unwrap();
    std::fs::write(
        dir.join("metadata.json"),
        format!(
            r#"{{"title":"Cover Test","author":"Ada Author","cover":"{name}","added_at":"2026-01-01T00:00:00Z"}}"#
        ),
    )
    .unwrap();
    let mut lib = Library::open(&root).unwrap();
    lib.rebuild_index().unwrap();
    (root, lib, id)
}

fn decode_data_url(url: &str) -> (String, Vec<u8>) {
    let (head, payload) = url.split_once(',').unwrap();
    let mime = head
        .trim_start_matches("data:")
        .trim_end_matches(";base64")
        .to_string();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload)
        .unwrap();
    (mime, bytes)
}

#[test]
fn thumbnail_is_small_cached_jpeg_and_second_call_reuses_cache() {
    let big = png_bytes(1200, 1800);
    let (root, lib, id) = make_library_with_cover(&big, "cover.png");
    let first = lib.cover_thumb_url(&id).unwrap().expect("thumbnail");
    let (mime, bytes) = decode_data_url(&first);
    assert_eq!(mime, "image/jpeg");
    assert_eq!(&bytes[..3], &[0xFF, 0xD8, 0xFF]);
    let dims = image::ImageReader::new(std::io::Cursor::new(&bytes))
        .with_guessed_format()
        .unwrap()
        .into_dimensions()
        .unwrap();
    assert!(dims.0 <= 480 && dims.1 <= 480, "dims {dims:?}");

    let thumbs = root.join(".calibre-lite").join("thumbs");
    let files: Vec<_> = std::fs::read_dir(&thumbs).unwrap().flatten().collect();
    assert_eq!(files.len(), 1);
    let mtime_before = files[0].metadata().unwrap().modified().unwrap();
    let second = lib.cover_thumb_url(&id).unwrap().unwrap();
    assert_eq!(first, second);
    let mtime_after = files[0].metadata().unwrap().modified().unwrap();
    assert_eq!(mtime_before, mtime_after, "cache hit must not rewrite");

    // Replacing the cover changes the fingerprint and prunes the old thumb.
    std::fs::write(root.join(&id).join("cover.png"), png_bytes(600, 900)).unwrap();
    let third = lib.cover_thumb_url(&id).unwrap().unwrap();
    assert_ne!(first, third);
    let files_after: Vec<_> = std::fs::read_dir(&thumbs).unwrap().flatten().collect();
    assert_eq!(files_after.len(), 1, "old thumbnail pruned");
}

#[test]
fn corrupt_jpeg_falls_back_to_original_bytes() {
    let broken = [0xFF, 0xD8, 0xFF, 0x00, 0x01, 0x02, 0x03];
    let (root, lib, id) = make_library_with_cover(&broken, "cover.jpg");
    let url = lib.cover_thumb_url(&id).unwrap().expect("fallback");
    let (mime, bytes) = decode_data_url(&url);
    assert_eq!(mime, "image/jpeg");
    assert_eq!(bytes, broken);
    assert!(!root.join(".calibre-lite").join("thumbs").exists());
}

#[test]
fn huge_dimension_source_is_not_decoded() {
    // PNG header claiming 9000x9000 without pixel data.
    let mut header = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    header.extend_from_slice(&[0, 0, 0, 13]);
    header.extend_from_slice(b"IHDR");
    header.extend_from_slice(&9000u32.to_be_bytes());
    header.extend_from_slice(&9000u32.to_be_bytes());
    header.extend_from_slice(&[8, 2, 0, 0, 0, 0, 0, 0, 0]);
    let (root, lib, id) = make_library_with_cover(&header, "cover.png");
    let url = lib
        .cover_thumb_url(&id)
        .unwrap()
        .expect("fallback original");
    let (mime, _) = decode_data_url(&url);
    assert_eq!(mime, "image/png");
    assert!(!root.join(".calibre-lite").join("thumbs").exists());
}

#[test]
fn book_without_cover_returns_none() {
    let root = temp_dir("nocover");
    let id = "book-x";
    let dir = root.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/sample.txt");
    std::fs::copy(fixture, dir.join("sample.txt")).unwrap();
    let mut lib = Library::open(&root).unwrap();
    lib.rebuild_index().unwrap();
    assert!(lib.cover_thumb_url(id).unwrap().is_none());
    let _ = BookMeta::new("x", "y");
}

#[test]
fn tiny_rgba_png_is_thumbnailed_as_jpeg() {
    let img = image::RgbaImage::from_pixel(1, 1, image::Rgba([255, 0, 0, 255]));
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&img, 1, 1, image::ExtendedColorType::Rgba8)
        .unwrap();
    let (root, lib, id) = make_library_with_cover(&out, "cover.png");
    let url = lib.cover_thumb_url(&id).unwrap().expect("thumb");
    let (mime, _) = decode_data_url(&url);
    assert_eq!(mime, "image/jpeg", "root={}", root.display());
}
