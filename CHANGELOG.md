# Changelog

## 0.1.0 — 2026-12-29

First release: a three-OS e-book library manager with one-action Send to Kindle.

- Rust core (`calibre-lite-core`) + Tauri v2 shell (system webview, no bundled Chromium or Qt)
  + Svelte 5 front end.
- Import EPUB/PDF/DOCX/TXT from the file picker, a folder (recursive), or drag-and-drop; title,
  author and cover read from the file itself; EPUB covers stored beside the book.
- One entry per book carrying every format (EPUB + PDF under one title/author/cover), matched by
  normalized title and author.
- Searchable library grid; double-click opens the book in the OS default reader.
- Edit title/author/series/tag (including clearing), and fetch metadata from Open Library with a
  Google Books fallback (up to three candidates, nothing applied without acceptance).
- Send to Kindle over the user's SMTP account: EPUB/PDF/DOCX/TXT only, size and type checked
  before any connection, password kept in the OS keychain, settings in app config.
- Library folder is plain files plus a `metadata.json` sidecar per book; the SQLite index is a
  rebuildable cache (rebuilt on open when missing or empty).
- Tests: 63 Rust tests (core + service), 37 Vitest UI tests, all offline (fixture metadata JSON,
  recording mailer).
- Packaging: `.deb`/`.rpm` (7.7 MB), `.msi`/NSIS (Windows), `.app`/`.dmg` (macOS) via GitHub
  Actions; unsigned builds; size gate fails above 25 MB per installer.

Known limits: PDF covers are placeholders; no format conversion; Linux AppImage not shipped
(it bundles WebKitGTK and exceeds the size budget).
