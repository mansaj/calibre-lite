# 0.11.0 — In-app update check and install

Request: "there should be a feature to detect and update via a button in app? I shouldn't have to download dmg and replace every time?"

Design:
- core `update.rs`: GitHub Releases latest API parse, semver compare, platform asset pick (macos dmg arm64/x64, windows setup.exe/msi, linux tar.gz/deb), download with prefix allowlist (`https://github.com/mansaj/calibre-lite/releases/download/`), 80 MB cap, SHA-256 verification of GitHub asset digest when present.
- Tauri commands: `app_version`, `check_for_update`, `install_update`, `open_update_page` (validated release URL).
- `src-tauri/src/updater.rs`: verifies download then installs per OS:
  - macOS: hdiutil mount read-only, `ditto` new bundle to sibling staging, rename old to backup, rename staging into place, restore backup on failure, `xattr -cr`, `open -n`, exit old app.
  - Linux: tar extract, atomic rename over current binary, respawn.
  - Windows: setup `/S` or msiexec `/qn`, respawn.
- Settings General adds Updates section with version, Check button, availability card, release notes, Install button and Release page button. Hint states library/settings persist.
- Existing settings data lives under the identifier `com.mansaj.calibre-lite` in the per-user app-data/config folder, outside the app bundle, so replacing the app (manual dmg or in-app updater) preserves it.
