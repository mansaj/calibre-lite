//! In-app self-update installer (Linux tarball, macOS dmg, Windows installer).
//!
//! The download is verified by `calibre_lite_core::update::download_asset` before
//! anything touches the installed app. The old app is backed up during a macOS
//! replacement and restored if the swap fails.

use calibre_lite_core::update;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

/// Download and install an update, relaunching the app on success.
pub fn install(
    asset_url: &str,
    asset_name: &str,
    asset_digest: Option<&str>,
) -> Result<String, String> {
    if asset_name.is_empty()
        || asset_name.contains('/')
        || asset_name.contains('\\')
        || asset_name.contains("..")
    {
        return Err("unexpected update file name".to_string());
    }
    let lower = asset_name.to_ascii_lowercase();
    let bytes = update::download_asset(asset_url, asset_digest)?;

    let dir = std::env::temp_dir().join(format!("calibre-lite-update-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| format!("could not prepare update folder: {e}"))?;
    let file = dir.join(asset_name);
    fs::write(&file, &bytes).map_err(|e| format!("could not save update download: {e}"))?;

    let result = {
        #[cfg(target_os = "macos")]
        {
            if !lower.ends_with(".dmg") {
                Err("this update is not a macOS disk image".to_string())
            } else {
                install_macos(&file, &dir)
            }
        }
        #[cfg(target_os = "windows")]
        {
            if !(lower.ends_with(".exe") || lower.ends_with(".msi")) {
                Err("this update is not a Windows installer".to_string())
            } else {
                install_windows(&file, &lower)
            }
        }
        #[cfg(target_os = "linux")]
        {
            if lower.ends_with(".deb") {
                Err("automatic install is not available for the .deb package; download it from the release page".to_string())
            } else if !lower.ends_with(".tar.gz") {
                Err("this update is not a Linux archive".to_string())
            } else {
                install_linux(&file, &dir)
            }
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
        {
            let _ = (&lower, &file, &dir);
            Err("automatic updates are not supported on this platform".to_string())
        }
    };
    let _ = fs::remove_dir_all(&dir);
    result
}

fn schedule_exit_after_relaunch() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(1400));
        std::process::exit(0);
    });
}

#[cfg(target_os = "macos")]
fn find_app_bundle(dir: &Path) -> Option<std::path::PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.is_dir() && p.extension().is_some_and(|e| e == "app"))
}

#[cfg(target_os = "macos")]
fn install_macos(file: &Path, dir: &Path) -> Result<String, String> {
    let mount = dir.join("mnt");
    fs::create_dir_all(&mount).map_err(|e| format!("could not prepare mount point: {e}"))?;
    let attach = Command::new("hdiutil")
        .args([
            "attach",
            "-nobrowse",
            "-readonly",
            "-noautoopen",
            "-mountpoint",
        ])
        .arg(&mount)
        .arg(file)
        .output()
        .map_err(|e| format!("could not open the update disk image: {e}"))?;
    if !attach.status.success() {
        let _ = Command::new("hdiutil")
            .args(["detach", "-force"])
            .arg(&mount)
            .status();
        return Err(format!(
            "could not mount the update disk image: {}",
            String::from_utf8_lossy(&attach.stderr).trim()
        ));
    }
    let result = (|| -> Result<String, String> {
        let new_app = find_app_bundle(&mount)
            .ok_or_else(|| "the update disk image did not contain an app".to_string())?;
        let current =
            std::env::current_exe().map_err(|e| format!("could not locate the app: {e}"))?;
        let app_path = current
            .ancestors()
            .find(|p| p.extension().is_some_and(|e| e == "app"))
            .map(Path::to_path_buf)
            .ok_or_else(|| {
                "Calibre Lite is not running from an app bundle; move it to Applications and try again"
                    .to_string()
            })?;
        let parent = app_path
            .parent()
            .ok_or_else(|| "could not locate the Applications folder".to_string())?;
        if parent.starts_with("/Volumes") || !parent.is_dir() {
            return Err(
                "Calibre Lite is running from a mounted disk image; drag it into Applications first"
                    .to_string(),
            );
        }
        let pid = std::process::id();
        let name = app_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Calibre Lite.app");
        let staging = parent.join(format!(".{name}.update-{pid}"));
        let backup = parent.join(format!(".{name}.backup-{pid}"));
        let _ = fs::remove_dir_all(&staging);
        let _ = fs::remove_dir_all(&backup);
        let copy = Command::new("ditto")
            .arg(&new_app)
            .arg(&staging)
            .output()
            .map_err(|e| format!("could not copy the new app: {e}"))?;
        if !copy.status.success() {
            let _ = fs::remove_dir_all(&staging);
            return Err(format!(
                "could not copy the new app: {}",
                String::from_utf8_lossy(&copy.stderr).trim()
            ));
        }
        fs::rename(&app_path, &backup).map_err(|e| {
            let _ = fs::remove_dir_all(&staging);
            format!(
                "could not replace {} — check that it is in a writable folder such as Applications ({e})",
                app_path.display()
            )
        })?;
        if let Err(e) = fs::rename(&staging, &app_path) {
            let _ = fs::rename(&backup, &app_path);
            let _ = fs::remove_dir_all(&staging);
            return Err(format!("could not activate the new app: {e}"));
        }
        let _ = Command::new("xattr").args(["-cr"]).arg(&app_path).status();
        let opened = Command::new("open").arg("-n").arg(&app_path).status();
        if opened.map(|s| s.success()).unwrap_or(false) {
            let _ = fs::remove_dir_all(&backup);
            schedule_exit_after_relaunch();
            Ok("Update installed — restarting Calibre Lite…".to_string())
        } else {
            // Put the previous version back if the new bundle cannot launch.
            let _ = fs::remove_dir_all(&app_path);
            let _ = fs::rename(&backup, &app_path);
            Err(
                "the new version could not be opened; the previous version was restored"
                    .to_string(),
            )
        }
    })();
    let _ = Command::new("hdiutil")
        .args(["detach", "-force"])
        .arg(&mount)
        .status();
    result
}

#[cfg(target_os = "windows")]
fn install_windows(file: &Path, lower_name: &str) -> Result<String, String> {
    let status = if lower_name.ends_with(".msi") {
        Command::new("msiexec")
            .arg("/i")
            .arg(file)
            .args(["/qn", "/norestart"])
            .status()
    } else {
        Command::new(file).arg("/S").status()
    }
    .map_err(|e| format!("could not run the update installer: {e}"))?;
    if !status.success() {
        return Err("the update installer did not finish successfully".to_string());
    }
    let current = std::env::current_exe().map_err(|e| format!("could not locate the app: {e}"))?;
    let relaunched = Command::new(&current).spawn().is_ok();
    if relaunched {
        schedule_exit_after_relaunch();
        Ok("Update installed — restarting Calibre Lite…".to_string())
    } else {
        Ok("Update installed. Reopen Calibre Lite to use the new version.".to_string())
    }
}

#[cfg(target_os = "linux")]
fn install_linux(file: &Path, dir: &Path) -> Result<String, String> {
    let extract = dir.join("extract");
    fs::create_dir_all(&extract).map_err(|e| format!("could not prepare update folder: {e}"))?;
    let tar = Command::new("tar")
        .arg("-xzf")
        .arg(file)
        .arg("-C")
        .arg(&extract)
        .output()
        .map_err(|e| format!("could not unpack the update: {e}"))?;
    if !tar.status.success() {
        return Err(format!(
            "could not unpack the update: {}",
            String::from_utf8_lossy(&tar.stderr).trim()
        ));
    }
    let new_bin = extract.join("calibre-lite");
    if !new_bin.is_file() {
        return Err("the update archive did not contain the app binary".to_string());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&new_bin, fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("could not set permissions on the update: {e}"))?;
    }
    let current = std::env::current_exe().map_err(|e| format!("could not locate the app: {e}"))?;
    let parent = current
        .parent()
        .ok_or_else(|| "could not locate the app folder".to_string())?;
    let staged = parent.join(format!(".calibre-lite.update-{}", std::process::id()));
    fs::copy(&new_bin, &staged).map_err(|e| {
        format!(
            "could not write the update next to {} — check folder permissions ({e})",
            current.display()
        )
    })?;
    if let Err(e) = fs::rename(&staged, &current) {
        let _ = fs::remove_file(&staged);
        return Err(format!("could not replace the app binary: {e}"));
    }
    let relaunched = Command::new(&current).spawn().is_ok();
    if relaunched {
        schedule_exit_after_relaunch();
        Ok("Update installed — restarting Calibre Lite…".to_string())
    } else {
        Ok("Update installed. Reopen Calibre Lite to use the new version.".to_string())
    }
}
