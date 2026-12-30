//! USB-attached Kindle detection and file copy into its `documents` folder.

use crate::error::{CoreError, Result};
use crate::util;
use std::fs;
use std::path::{Path, PathBuf};

/// Formats a USB-attached Kindle can open from its documents folder.
pub const USB_FORMATS: [&str; 7] = ["epub", "pdf", "txt", "azw3", "mobi", "azw", "kfx"];

/// A mounted Kindle volume.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct KindleDevice {
    pub name: String,
    pub root: String,
    pub documents: String,
}

/// Refuse a file type a USB-attached Kindle cannot read.
pub fn check_usb_format(ext: &str) -> Result<()> {
    let ext = ext.trim_start_matches('.').to_ascii_lowercase();
    if USB_FORMATS.contains(&ext.as_str()) {
        Ok(())
    } else {
        Err(CoreError::UnsupportedFormat(format!(
            "a USB-connected Kindle reads EPUB, PDF, TXT, AZW3, MOBI, AZW and KFX files; .{ext} is not supported"
        )))
    }
}

/// True when `dir` looks like a mounted Kindle: a `documents` folder plus either a
/// `system` folder or "kindle" in the volume name.
pub fn is_kindle_volume(dir: &Path) -> bool {
    if !dir.join("documents").is_dir() {
        return false;
    }
    if dir.join("system").is_dir() {
        return true;
    }
    dir.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.to_ascii_lowercase().contains("kindle"))
}

fn device_from(path: &Path) -> KindleDevice {
    KindleDevice {
        name: path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Kindle")
            .to_string(),
        root: path.to_string_lossy().into_owned(),
        documents: path.join("documents").to_string_lossy().into_owned(),
    }
}

/// Parent directories that contain mounted volumes on this OS.
pub fn mount_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "linux")]
    {
        let user = std::env::var("USER").unwrap_or_default();
        if !user.is_empty() {
            roots.push(PathBuf::from("/run/media").join(&user));
            roots.push(PathBuf::from("/media").join(&user));
        }
        roots.push(PathBuf::from("/media"));
        roots.push(PathBuf::from("/mnt"));
    }
    #[cfg(target_os = "macos")]
    {
        roots.push(PathBuf::from("/Volumes"));
    }
    #[cfg(target_os = "windows")]
    {
        for letter in b'D'..=b'Z' {
            roots.push(PathBuf::from(format!("{}:\\", letter as char)));
        }
    }
    roots
}

/// Find Kindle volumes among the given volume-parent directories; a root may itself be
/// a volume (Windows drive letters, explicit mount paths in tests).
pub fn find_kindle_volumes_in(roots: &[PathBuf]) -> Vec<KindleDevice> {
    let mut found: Vec<KindleDevice> = Vec::new();
    let mut push = |path: &Path| {
        let device = device_from(path);
        if !found.iter().any(|d| d.documents == device.documents) {
            found.push(device);
        }
    };
    for root in roots {
        if let Ok(entries) = fs::read_dir(root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() && is_kindle_volume(&path) {
                    push(&path);
                }
            }
        }
        if root.is_dir() && is_kindle_volume(root) {
            push(root);
        }
    }
    found
}

/// Find connected Kindles on this machine.
pub fn find_kindle_volumes() -> Vec<KindleDevice> {
    find_kindle_volumes_in(&mount_roots())
}

/// Copy a book file into a Kindle's `documents` folder.
///
/// Returns the destination path. An identical file already present is treated as
/// success; a different file with the same name is refused rather than overwritten.
pub fn send_file_to_kindle(device: &KindleDevice, src: &Path, ext: &str) -> Result<String> {
    check_usb_format(ext)?;
    if !src.is_file() {
        return Err(CoreError::not_found(src));
    }
    let documents = PathBuf::from(&device.documents);
    if !documents.is_dir() {
        return Err(CoreError::InvalidLibrary(format!(
            "Kindle documents folder not found: {}",
            device.documents
        )));
    }
    let name = util::file_name_of(src);
    let dest = documents.join(&name);
    let src_len = fs::metadata(src)?.len();
    if dest.exists() {
        let existing = fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
        if existing == src_len {
            return Ok(dest.to_string_lossy().into_owned());
        }
        return Err(CoreError::InvalidLibrary(format!(
            "{name} already exists on the Kindle with different contents"
        )));
    }
    let tmp = documents.join(format!(".{name}.calibre-lite-tmp"));
    fs::copy(src, &tmp)?;
    if let Ok(handle) = fs::File::open(&tmp) {
        let _ = handle.sync_all();
    }
    fs::rename(&tmp, &dest)?;
    Ok(dest.to_string_lossy().into_owned())
}
