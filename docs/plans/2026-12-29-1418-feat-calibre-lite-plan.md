---
title: Calibre Lite - Plan
type: feat
date: 2026-12-29
topic: calibre-lite
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-brainstorm
execution: code
---

# Calibre Lite - Plan

## Goal Capsule

- **Objective:** A small desktop app on macOS, Windows and Linux that turns a folder of e-books into a tidy, searchable library and sends any book to a Kindle in one action — installs in seconds, with no bundled browser engine and no plugin framework.
- **Means:** Rust core with a Tauri (system webview) shell (KTD1).
- **Product authority:** This plan defines the product. A built-in reader/editor, a conversion engine and a plugin system are outside its scope and named here only to be excluded.
- **Execution profile:** Greenfield repository. One long-lived branch, one commit per implementation unit, merged once all units pass.
- **Who finishes:** `ce-work` executes the units; the user merges.

## Product Contract

### Summary

Calibre Lite is a three-OS desktop library manager reduced to its two jobs: keep a clean library of books, and send a book to your Kindle. Everything else calibre does is out of v1.

### Problem Frame

calibre has accumulated twenty years of surface: a bundled Qt runtime including Chromium, a conversion matrix for dead formats, an editor, a viewer, a device-driver zoo, plugins, news recipes, a content server. Someone who wants "put my EPUBs somewhere tidy and push one to my Kindle" pays for all of it in install size, UI complexity and mental model. Meanwhile modern Kindles accept EPUB directly, and every OS now ships a usable reader, so much of why calibre existed has dissolved.

### Key Decisions

- **No built-in reader or editor.** Books open in the OS default reader application; this removes the biggest dependency (a bundled browser engine) and the two largest secondary surfaces. Governs R4, R11.
- **No general conversion engine in v1.** Send-to-Kindle accepts EPUB, PDF, DOCX and TXT directly, so conversion is not on the critical path. Governs R9.
- **The library is plain files plus a rebuildable index.** Every book stays an ordinary file in an ordinary folder; deleting the index loses nothing. Governs R5.
- **"Native on all three OSes" means a small native binary per OS, not a bundled runtime.** UI uses the OS's own webview where needed; there is no Chromium or Qt shipped with the app. Governs R10.
- **Send to Kindle goes through the user's own mail account.** The app stores the user's @kindle.com address and SMTP settings and sends the file as an attachment; no Amazon API or account linking. Governs R7, R8.
- **One entry can carry multiple formats of the same book.** EPUB and PDF of one title share a single entry, cover and metadata. Governs R6.

### Requirements

**Import and metadata**

- R1. The app imports books from a chosen folder or drag-and-drop, copies the file into its library folder, and records title, author, cover and format read from the file itself.
- R2. A single "Fetch metadata" action on a book queries an open bibliographic source and shows the top match for the user to accept; import itself makes no network request.
- R3. The user can edit title, author, series and a free-form tag on any book. There are no custom columns and no bulk editor.

**Library**

- R4. The library is a searchable list or grid by title and author with covers; double-clicking a book opens its file in the OS default reader application.
- R5. The library folder is a plain directory of book files; the app's index can be rebuilt from that folder without loss of the user's data.
- R6. One library entry represents one book and may carry more than one file format for that book (for example EPUB and PDF) under one title, author and cover.

**Send to Kindle**

- R7. Selecting a book and choosing "Send to Kindle" emails the book file to the user's configured Kindle address from the user's own SMTP account.
- R8. The first send asks for the @kindle.com address and SMTP settings, remembers them across restarts, and shows the success or failure of every send in the app.
- R9. Send to Kindle accepts EPUB, PDF, DOCX and TXT files and refuses any other format before sending, telling the user what Kindle accepts.

**Native packaging**

- R10. Native builds for macOS, Windows and Linux, each under 25 MB installed with no bundled Chromium or Qt runtime, and with the same feature set on all three.
- R11. First launch creates or selects a library folder and shows an empty library with a single import prompt; there is no setup wizard beyond the optional Kindle settings.

### Key Flows

- F1. First run and import
  - **Trigger:** The user opens the app for the first time.
  - **Steps:** App creates or selects a library folder → user drops files in → app reads embedded metadata and covers → library list appears.
  - **Outcome:** Books are visible with title, author and cover, and their files live in the library folder.
- F2. First send to Kindle
  - **Trigger:** The user clicks Send to Kindle on a book with no Kindle address or SMTP settings stored yet.
  - **Steps:** Settings sheet opens → user enters @kindle.com address and SMTP host, user and password → app validates the SMTP connection → app sends the book as an attachment → app reports the result.
  - **Outcome:** The book arrives in the user's Kindle Personal Documents library, and the settings are saved for later sends.

### Acceptance Examples

- AE1. Covers R1, R4. **Given** an empty library, **when** the user drops three EPUB files into the app, **then** three entries appear with embedded titles, authors and covers, and double-clicking one opens it in the OS default reader application.
- AE2. Covers R9. **Given** a MOBI file is in the library, **when** the user clicks Send to Kindle, **then** the app does not send it and states that Kindle accepts EPUB, PDF, DOCX and TXT.
- AE3. Covers R8. **Given** the stored SMTP password is wrong, **when** the user sends a book, **then** the app shows the error and leaves the book marked unsent.

### Scope Boundaries

Outside this product's identity, in v1 and later: built-in reader and editor, general format conversion, plugin system, news recipes and catalog, content server, device drivers, full-text search, virtual libraries, custom columns, bulk metadata editing, and DRM removal.

Deferred for later, revisit only on request: on-demand conversion (for example DOCX or HTML to EPUB), USB copy to a connected Kindle, duplicate detection, and cloud sync.

### Dependencies / Assumptions

- Kindle Personal Documents still accepts EPUB, PDF, DOCX and TXT by email to an @kindle.com address, and MOBI is no longer accepted; confirm against Amazon's current documentation before shipping.
- The user's mail provider permits SMTP with app passwords.
- No prior repository exists; every file path in this plan is a planned new file.

### Sources / Research

- calibre (github.com/kovidgoyal/calibre, GPL-3, Python + Qt with bundled Chromium) — the product being stripped; codebase measured 2026-12-29: ~35 MB Python, ~6 MB C, ~1 MB C++.
- Amazon Send to Kindle supported formats (EPUB, PDF, DOCX, TXT; MOBI dropped) — verify at build time.
- ce-brainstorm, EveryInc/compound-engineering-plugin v3.43.0.

## Planning Contract

Product Contract preservation: clarified R6 (user confirmed multi-format per entry); Outstanding Questions and their two planning forks are resolved below.

### Key Technical Decisions

- KTD1. Rust (stable) + Tauri v2 shell, Svelte 5 front end. Rust has the packaging story this product needs (Tauri bundles macOS/Windows/Linux installers using the OS webview, with a Rust core crate that unit-tests without a GUI), plus mature crates for every requirement: `rusqlite` (bundled SQLite), `zip`/`quick-xml` (EPUB/DOCX), `lopdf` (PDF info), `lettre` (SMTP), `keyring` (OS keychain), `notify` (watch, optional). Blood is pre-alpha with no GUI/webview framework, unaudited TLS, and no SMTP/keychain crate ecosystem — wrong fit for a shipping three-OS consumer app today. Confirmed with the user: Rust for v1, Blood held off. Governs R10, R11.
- KTD2. Library layout: each book is a directory `<library>/<book-slug>/` holding its format files plus an app-owned `metadata.json` sidecar (title, author, series, tag, cover file name). The SQLite index at `<library>/.calibre-lite/index.sqlite` is a cache rebuilt from those sidecars and files, so edits survive a rebuild and no user data exists only in the index. Governs R5, R6.
- KTD3. Multi-format attach rule: on import, if the extracted title and author match an existing book (case-folded, punctuation-stripped), add the file to that book directory as another format; otherwise create a new book. Users can merge later only by editing book fields to match and re-importing — no merge UI in v1. Governs R1, R6.
- KTD4. Metadata sources: EPUB from the OPF package (`dc:title`, `dc:creator`, manifest cover); PDF from the Info dictionary (title/author only — no cover render in v1; pdfium is deferred to protect the 25 MB budget); DOCX from `docProps/core.xml`; TXT derives title from the filename. When a cover cannot be produced, show a generated placeholder. "Fetch metadata" queries Open Library's search API first and Google Books as fallback, returning up to three candidates; nothing is applied without acceptance. Governs R1, R2.
- KTD5. Kindle send: `lettre` over SMTP with rustls. Before any network connection, check the extension against the allowlist (epub, pdf, docx, txt) and the file size against the configured mail-attachment limit (`max_attachment_bytes` in app settings, default 25 MiB); refuse with a readable reason. SMTP password goes to the OS keychain via `keyring`; address, host, port and username go in the app-config SQLite database. Every error is mapped to a user-readable message and never includes credentials. Governs R7, R8, R9.
- KTD6. Storage boundaries: library data (books, sidecars, index, covers) lives in the library folder; app settings (library path, Kindle address, SMTP host/port/user) live in the OS app-config directory; secrets live in the OS keychain. Deleting the app config re-triggers first-run setup without touching the library. Governs R8, R11.
- KTD7. Front end: Svelte 5 + Vite, no component library; all filesystem, metadata and mail behavior lives in `crates/core` and is reached only through Tauri commands. Keep one small set of Tauri plugins: dialog, opener, store.
- KTD8. Testing: `crates/core` unit and integration tests are the proof of behavior; all network behavior (metadata fetch, SMTP) is exercised through injected transports and recorded fixtures so `cargo test` runs offline. Front-end components are covered by Vitest with mocked Tauri `invoke`.
- KTD9. Packaging: `cargo tauri build` in a GitHub Actions matrix (ubuntu-24.04, windows-latest, macos-14) producing `.deb`/`.rpm`, `.msi`/NSIS `.exe`, and `.app`/`.dmg`; artifacts uploaded per OS. Linux AppImage is deliberately not shipped — Tauri's AppImage bundler copies WebKitGTK into the image (measured 106 MB), violating the size budget and the no-bundled-engine rule; `.deb`/`.rpm` depend on the system WebKitGTK. Builds are unsigned in v1: macOS users right-click → Open; notarization and Windows signing are follow-up work. A size check fails CI above 25 MB per installer. Governs R10.

### High-Level Technical Design

```mermaid
graph LR
  UI["Svelte UI (src/)"] -->|Tauri invoke| CMDS["Tauri commands (src-tauri/)"]
  CMDS --> CORE["crates/core"]
  CORE --> LIB["Library store (files + metadata.json + index.sqlite)"]
  CORE --> META["Metadata readers (epub / pdf / docx / txt)"]
  CORE --> FETCH["Metadata fetch (Open Library → Google Books)"]
  CORE --> KINDLE["Kindle send (lettre SMTP)"]
  KINDLE --> KC["OS keychain (SMTP password)"]
  UI -->|opens via OS| READER["OS default reader app"]
```

Planned repository shape:

```text
crates/core/            library, index, metadata, fetch, kindle, settings
  src/{lib.rs,library.rs,index.rs,metadata.rs,metadata_fetch.rs,kindle.rs,settings.rs}
  tests/
src-tauri/              Tauri shell, commands, tauri.conf.json
src/                    Svelte front end (App.svelte, lib/components/, lib/api.ts)
tests/fixtures/         small epub / pdf / docx / txt sample files
.github/workflows/      build.yml (3-OS matrix)
scripts/check-size.sh   installer size budget gate
docs/plans/             this plan
```

### Assumptions

- The Kindle email attachment limit is 50 MB and Gmail rejects attachments over 25 MB; the configured limit defaults to 25 MB and is a setting, not a constant baked into logic.
- Open Library search and Google Books volumes are usable without API keys for low-volume personal use.
- PDF covers are placeholders in v1 (no pdfium binary); revisit if the installer budget allows it.

## Implementation Units

### U1. Workspace scaffold and Tauri shell

- **Goal:** `cargo tauri dev` opens an empty window on the dev OS; the core crate builds and tests without Tauri.
- **Requirements:** R10, R11
- **Files:** `Cargo.toml`, `crates/core/Cargo.toml`, `crates/core/src/lib.rs`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`, `package.json`, `vite.config.ts`, `src/App.svelte`, `src/main.ts`
- **Approach:** Cargo workspace with `crates/core` (no Tauri dependency) and `src-tauri`. Tauri v2 with dialog, opener and store plugins. Svelte 5 + Vite + TypeScript. Define the core domain types here: `Book`, `BookId`, `FormatFile`, `BookMeta`, `CoreError`.
- **Test Scenarios:**
  - A `Book` with two `FormatFile`s round-trips through serde JSON.
  - `CoreError` formats a missing-file error with the offending path.
  - Front-end smoke test: `App.svelte` renders the empty-state prompt when the mock `list_books` returns `[]`.
- **Verification:** `cargo test --workspace`, `npm run test`, `cargo tauri build --debug`.
- **Dependencies:** none.

### U2. Library store, sidecar metadata, and index rebuild

- **Goal:** Importing files copies them into the library, groups same-book formats under one entry, persists app-side edits in `metadata.json`, and rebuilds the SQLite cache from the folder.
- **Requirements:** R1, R5, R6
- **Files:** `crates/core/src/library.rs`, `crates/core/src/index.rs`, `crates/core/src/settings.rs`, `crates/core/tests/library_test.rs`
- **Approach:** Per KTD2/KTD3. Library operations: `create_library`, `import_files`, `list_books`, `update_book`, `rebuild_index`. Import flow: extract metadata (U3) → derive slug → find matching book by normalized title+author → move file into that book directory (or a fresh one) → write/refresh `metadata.json` → upsert index row. Index schema: `books(id, title, author, series, tag, added_at, cover)` and `formats(book_id, ext, filename, bytes)`. Rebuild scans book directories, reads sidecars, re-extracts missing metadata.
- **Test Scenarios:**
  - Import an EPUB into an empty library creates one book directory with the file, a `metadata.json` and one index row.
  - Import a PDF whose embedded title/author matches the first EPUB adds a second format to the same book (one book, two formats).
  - Import a file with the same title but a different author creates a second book.
  - Edit title/series/tag → delete `index.sqlite` → rebuild → edits and both formats are still present (read from `metadata.json` and files).
  - Corrupt/zero-byte file import returns an error and leaves no partial book directory.
  - Rebuilding an empty library produces zero books, no error.
- **Verification:** `cargo test -p calibre-lite-core library`.
- **Dependencies:** U1.

### U3. Embedded metadata and cover extraction

- **Goal:** Read title, author and cover from EPUB, PDF, DOCX and TXT; never panic on malformed files.
- **Requirements:** R1, R9
- **Files:** `crates/core/src/metadata.rs`, `crates/core/tests/metadata_test.rs`, `tests/fixtures/` (tiny epub, pdf, docx, txt)
- **Approach:** Per KTD4. EPUB via `zip` + `quick-xml` OPF parse; PDF via `lopdf` Info dict and optional `pdfium-render` page-1 render; DOCX via `zip` + `docProps/core.xml`; TXT from filename. Missing fields fall back to filename-derived title and "Unknown author"; missing cover returns `None` so the UI uses a placeholder.
- **Test Scenarios:**
  - Fixture EPUB returns its title, author and cover bytes.
  - Fixture PDF returns title/author from the Info dictionary and `None` for the cover.
  - Fixture DOCX returns title; fixture TXT derives a title from its filename.
  - A random-bytes `.epub` returns a typed error, not a panic.
  - A DRM-encrypted EPUB (no readable OPF entries) still imports as filename title with `None` cover.
  - An image cover extracted from an EPUB is written into the book directory and named by `metadata.json`.
- **Verification:** `cargo test -p calibre-lite-core metadata`.
- **Dependencies:** U1.

### U4. Library UI: grid, search, import, open

- **Goal:** The app shows the library, imports via button or drag-and-drop, filters by title/author, and opens a book in the OS reader.
- **Requirements:** R1, R4, R11
- **Files:** `src/App.svelte`, `src/lib/api.ts`, `src/lib/components/BookGrid.svelte`, `src/lib/components/BookCard.svelte`, `src/lib/components/SearchBar.svelte`, `src/lib/components/EmptyState.svelte`, `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`
- **Approach:** Tauri commands `list_books`, `import_files`, `open_book`. Front end keeps a books array in a Svelte store; search is a case-insensitive substring filter over title and author. Double-click calls `open_book`, which hands the primary file path to the opener plugin. Drag-and-drop uses Tauri's file-drop event.
- **Test Scenarios:**
  - BookCard renders one badge per format when a book has EPUB and PDF.
  - Search filter matches case-insensitively and ignores accents on `é`/`e`.
  - Empty library shows the import prompt and no grid.
  - `open_book` on a deleted file returns a readable error.
  - Import of two files refreshes the grid with two cards.
- **Verification:** `npm run test`, `cargo test -p calibre-lite-tauri`, manual smoke on dev OS.
- **Dependencies:** U2, U3.

### U5. Metadata edit and fetch

- **Goal:** Edit title/author/series/tag on a book, and fetch candidate metadata from Open Library (Google Books fallback).
- **Requirements:** R2, R3
- **Files:** `crates/core/src/metadata_fetch.rs`, `crates/core/tests/metadata_fetch_test.rs`, `src-tauri/src/commands.rs`, `src/lib/components/EditDialog.svelte`, `src/lib/components/FetchDialog.svelte`
- **Approach:** Per KTD4. `fetch_metadata(book)` builds a query from title+author, parses Open Library `/search.json` into up to three `Candidate`s and falls back to Google Books `/volumes?q=` when Open Library errors or returns nothing. The dialog lists candidates; applying one writes the chosen fields to `metadata.json` and the index. HTTP is behind a small trait so tests inject a recorded transport.
- **Test Scenarios:**
  - Recorded Open Library JSON yields three candidates with title, author and year.
  - Empty Open Library result triggers the Google Books request and parses its JSON.
  - Network error surfaces as a typed error and leaves the book unchanged.
  - Applying a candidate updates `metadata.json` and the index row.
  - Editing only the tag leaves title/author unchanged.
- **Verification:** `cargo test -p calibre-lite-core metadata_fetch`, `npm run test`.
- **Dependencies:** U2.

### U6. Kindle send backend

- **Goal:** Send an accepted format to the Kindle address through the user's SMTP account, with validation, storage and error mapping.
- **Requirements:** R7, R8, R9
- **Files:** `crates/core/src/kindle.rs`, `crates/core/tests/kindle_test.rs`
- **Approach:** Per KTD5/KTD6. Functions: `validate_settings`, `validate_smtp`, `send_to_kindle`. Order: allowlist check → size check → read settings → fetch password from keychain → build `lettre` message (To: Kindle address, From: SMTP user, attachment = chosen format file) → send over rustls. Map lettre errors to `KindleError` variants (`UnsupportedFormat`, `TooLarge`, `AuthFailed`, `ConnectionFailed`, `SendFailed`) each carrying a user-facing message. A local mock SMTP server in tests receives the message.
- **Test Scenarios:**
  - `.mobi` is refused with `UnsupportedFormat` before any connection attempt.
  - A 30 MB EPUB over the 25 MB limit is refused with `TooLarge`.
  - Settings save to the config DB without the password; password round-trips through the keychain (or an injected in-memory store in tests).
  - Wrong SMTP password maps to `AuthFailed` with a message that contains no password.
  - Mock SMTP receives a message whose attachment bytes equal the source file and whose To address is the Kindle address.
  - Validation fails when the Kindle address does not end in `@kindle.com`.
- **Verification:** `cargo test -p calibre-lite-core kindle`.
- **Dependencies:** U2.

### U7. Send UI and settings sheet

- **Goal:** A Send to Kindle button per book, a first-use settings sheet, connection test, and visible per-send result.
- **Requirements:** R7, R8, R11
- **Files:** `src/lib/components/SendButton.svelte`, `src/lib/components/KindleSettingsSheet.svelte`, `src/lib/stores/settings.ts`, `src-tauri/src/commands.rs`
- **Approach:** Clicking Send checks settings via a `get_kindle_settings` command; when incomplete, opens the settings sheet. The sheet validates and stores settings via `save_kindle_settings` and tests with `validate_smtp`. Sending shows Sending → Sent or the error message; the book stays marked unsent on failure.
- **Test Scenarios:**
  - Clicking Send with no stored settings opens the sheet and sends nothing.
  - With settings stored, clicking Send shows Sending then Sent on success.
  - A failed send shows the error text and leaves the button in a retry state.
  - Submitting the sheet with a non-`@kindle.com` address shows inline validation.
  - Implemented with mocked `invoke`; no real SMTP in front-end tests.
- **Verification:** `npm run test`.
- **Dependencies:** U6.

### U8. Three-OS packaging, CI and size budget

- **Goal:** CI produces installers for macOS, Windows and Linux, each under 25 MB, plus a short smoke checklist.
- **Requirements:** R10, R11
- **Files:** `.github/workflows/build.yml`, `src-tauri/tauri.conf.json`, `scripts/check-size.sh`, `README.md`
- **Approach:** Per KTD9. GitHub Actions matrix runs `cargo tauri build`, uploads artifacts, and runs `check-size.sh` asserting each installer under 25 MB. README covers prerequisites, `cargo tauri dev`, build steps, unsigned-macOS first-open note, and the manual smoke checklist (fresh launch → pick folder → import → open → send).
- **Test Scenarios:**
  - Workflow produces a `.dmg` (macOS), `.msi`/`.exe` (Windows), and `.deb` + `.rpm` (Linux) as artifacts.
  - `check-size.sh` fails when given a 26 MB artifact and passes at 10 MB.
  - Sync/Tauri config embeds the app identifier and icons needed by all three bundles.
- **Verification:** CI green; record the three installer sizes in the PR.
- **Dependencies:** U1–U7.

## Verification Contract

- **Rust gates:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- **Front-end gates:** `npm ci`, `npm run test` (Vitest), `npm run build`.
- **Packaging gate:** `cargo tauri build` on the dev OS + CI matrix; `scripts/check-size.sh` passes on all artifacts.
- **Offline rule:** every test runs without network; metadata JSON and SMTP interactions use fixtures and an in-process mock server.
- **Behavioral proof:** AE1–AE3 become manual smoke steps in `README.md` and integration tests where they do not need a GUI (import grouping, format refusal, SMTP failure mapping).

## Definition of Done

- R1–R11 are each demonstrably true; AE1–AE3 pass in the manual smoke run and the automatable parts are covered by tests.
- All unit test scenarios exist and pass; `cargo fmt`, `clippy -D warnings`, `cargo test --workspace`, `npm run test` are clean.
- Installers exist for all three OSes and each is under 25 MB with no bundled Chromium or Qt.
- No abandoned or experimental code remains in the diff; no unused dependencies.
- Deferred and out-of-scope items (conversion, viewer/editor, plugins, device drivers) are untouched.
