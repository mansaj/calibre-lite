# Changelog

## 0.2.0 — 2026-12-29

Library essentials.

- **Selection**: click selects a book, Cmd/Ctrl+click toggles, **Select all** picks the visible
  (filtered) books, Esc/Clear clears; the toolbar shows the selected count and single-book
  actions are disabled while more than one book is selected.
- **Bulk edit**: series and tag for every selected book, each Keep / Set to value / Clear.
  Title and author stay single-book edits.
- **Remove books**: confirmation dialog; folders move to `<library>/.calibre-lite/trash/`
  (recoverable by hand) and the index rebuild never resurrects them.
- **Sort**: Title, Author, Recently added, Series with ascending/descending; books without a
  series sort last in both directions.
- **Filter**: format and tag chips that combine with each other and with search; an empty
  result shows a Clear filters button.
- **Details panel**: metadata, each format with size, the primary file path, and the book
  actions.
- Tests: 71 Rust, 69 Vitest, all offline.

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
