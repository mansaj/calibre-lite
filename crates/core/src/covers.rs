//! Cover thumbnails: decode a book cover once, cache a small JPEG under
//! `.calibre-lite/thumbs/`, and return it as a `data:` URL for the UI.

use base64::Engine;
use std::io::Cursor;
use std::path::{Path, PathBuf};

/// Longest edge of a generated thumbnail, in pixels.
pub const THUMB_MAX_EDGE: u32 = 480;
/// Images larger than this are never decoded (decompression-bomb guard).
const MAX_SOURCE_EDGE: u32 = 6000;
const MAX_SOURCE_PIXELS: u64 = 36_000_000;
/// Originals up to this size may be returned as-is when thumbnailing fails.
const MAX_FALLBACK_BYTES: usize = 6 * 1024 * 1024;
const JPEG_QUALITY: u8 = 80;

fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        Some("image/jpeg")
    } else if bytes.len() >= 8 && bytes[..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        Some("image/png")
    } else if bytes.len() >= 6 && (&bytes[..6] == b"GIF87a" || &bytes[..6] == b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

fn original_data_url(bytes: &[u8], mime: &str) -> Option<String> {
    if bytes.len() > MAX_FALLBACK_BYTES {
        return None;
    }
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:{mime};base64,{encoded}"))
}

fn cache_file(thumbs_dir: &Path, id: &str, fingerprinted: &str) -> PathBuf {
    thumbs_dir.join(format!("{id}-{fingerprinted}.jpg"))
}

fn prune_old(thumbs_dir: &Path, id: &str, keep: &Path) {
    let prefix = format!("{id}-");
    let Ok(entries) = std::fs::read_dir(thumbs_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(&prefix) && name.ends_with(".jpg") && entry.path() != keep {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// A JPEG (or fallback original) `data:` URL for a cover, cached by source fingerprint.
pub fn thumb_data_url(
    thumbs_dir: &Path,
    id: &str,
    cover_path: &Path,
    max_edge: u32,
) -> Option<String> {
    let meta = std::fs::metadata(cover_path).ok()?;
    if !meta.is_file() || meta.len() == 0 {
        return None;
    }
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let fingerprint = format!("{}-{mtime}", meta.len());
    let target = cache_file(thumbs_dir, id, &fingerprint);
    if let Ok(cached) = std::fs::read(&target) {
        if !cached.is_empty() {
            let encoded = base64::engine::general_purpose::STANDARD.encode(&cached);
            return Some(format!("data:image/jpeg;base64,{encoded}"));
        }
    }

    let bytes = std::fs::read(cover_path).ok()?;
    let mime = image_mime(&bytes)?;

    // Refuse huge sources before decoding any pixels.
    let dimensions = image::ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .ok()
        .and_then(|reader| reader.into_dimensions().ok());
    let Some((width, height)) = dimensions else {
        return original_data_url(&bytes, mime);
    };
    if width == 0
        || height == 0
        || width > MAX_SOURCE_EDGE
        || height > MAX_SOURCE_EDGE
        || u64::from(width) * u64::from(height) > MAX_SOURCE_PIXELS
    {
        return original_data_url(&bytes, mime);
    }

    let Ok(image) = image::load_from_memory(&bytes) else {
        return original_data_url(&bytes, mime);
    };
    let scale = (max_edge as f32) / (width.max(height) as f32);
    let (tw, th) = if scale < 1.0 {
        (
            ((width as f32 * scale).round() as u32).max(1),
            ((height as f32 * scale).round() as u32).max(1),
        )
    } else {
        (width, height)
    };
    let resized = image.thumbnail(tw, th).to_rgb8();
    let mut jpeg = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY);
    if encoder.encode_image(&resized).is_err() || jpeg.is_empty() {
        return original_data_url(&bytes, mime);
    }

    if std::fs::create_dir_all(thumbs_dir).is_ok() && std::fs::write(&target, &jpeg).is_ok() {
        prune_old(thumbs_dir, id, &target);
    }
    let encoded = base64::engine::general_purpose::STANDARD.encode(&jpeg);
    Some(format!("data:image/jpeg;base64,{encoded}"))
}

/// Decode arbitrary image bytes, validate dimensions and return a small JPEG preview
/// data URL plus the original pixel dimensions. Used by metadata cover candidates.
pub fn image_data_url(bytes: &[u8], max_edge: u32) -> Option<(String, u32, u32)> {
    image_mime(bytes)?;
    if bytes.len() > 20 * 1024 * 1024 {
        return None;
    }
    let (width, height) = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()?;
    if width == 0
        || height == 0
        || width > MAX_SOURCE_EDGE
        || height > MAX_SOURCE_EDGE
        || u64::from(width) * u64::from(height) > MAX_SOURCE_PIXELS
    {
        return None;
    }
    let image = image::load_from_memory(bytes).ok()?;
    let scale = (max_edge as f32) / (width.max(height) as f32);
    let (tw, th) = if scale < 1.0 {
        (
            ((width as f32 * scale).round() as u32).max(1),
            ((height as f32 * scale).round() as u32).max(1),
        )
    } else {
        (width, height)
    };
    let resized = image.thumbnail(tw, th).to_rgb8();
    let mut jpeg = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY);
    encoder.encode_image(&resized).ok()?;
    if jpeg.is_empty() {
        return None;
    }
    let encoded = base64::engine::general_purpose::STANDARD.encode(&jpeg);
    Some((format!("data:image/jpeg;base64,{encoded}"), width, height))
}
