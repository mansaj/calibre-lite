---
title: Metadata and Covers - Plan
type: feat
date: 2026-12-29
topic: metadata-covers
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-plan-bootstrap
execution: code
---

# Metadata and Covers - Plan

## Goal Capsule

- **Objective:** A Calibre Lite library stops looking bare: fetching metadata also brings a cover, candidates show what they will apply, and books with no embedded metadata can be filled in automatically on import.
- **Means:** Extend the existing fetch pipeline (core `Candidate`, `metadata_fetch`, `Library`) and the fetch dialog with cover URLs, previews, cover download + replacement, and an opt-in auto-fetch setting.
- **Product authority:** Metadata quality only; conversion, viewer/editor, server, device paths and import from calibre stay outside this scope.
- **Execution profile:** One branch, one commit per unit; release as 0.3.0.
- **Who finishes:** `ce-work` executes; the user merges and tags.

## Product Contract

### Summary

Calibre Lite v0.2.0 can edit metadata and fetch title/author from Open Library/Google Books, but a fetched book keeps its old (often missing) cover, the candidate list shows no cover, and books imported as PDF/DOCX/TXT stay with placeholder covers and "Unknown author" unless edited one by one. This plan makes metadata and covers a complete loop.

### Problem Frame

In a library built from files, metadata is the product: a grid of covers with real titles and authors is what separates a library from a folder. Two gaps remain after v0.2.0. First, "Fetch metadata" only replaces title and author: the cover is never downloaded or replaced, even though both sources return cover references, so most imported PDFs/DOCX/TXT keep the placeholder letter. Second, books whose files carry no usable metadata (common for PDFs and TXT) require manual editing or one fetch at a time, although the app already knows exactly which books are missing it ("Unknown author" or filename-derived title). Both gaps are inside the current fetch pipeline and need no new dependency.

### Key Decisions

- **Fetching a candidate also brings its cover.** A candidate carries a cover URL (preview + full size); applying it can download and store the cover. A "Replace cover" checkbox in the dialog (default on) keeps text-only apply possible. Governs R1–R4.
- **Previews are resolved before the dialog opens.** Core fetch downloads a small cover preview and inlines it as a `data:` URL on each candidate, so the dialog needs no remote image loads and the CSP stays closed. Governs R2.
- **Cover storage stays inside the book directory.** New covers overwrite `cover.<ext>` next to the files, the sidecar and index point at it, and a replaced cover of another type is removed. Governs R5.
- **Auto-fetch is opt-in and narrow.** A single Settings toggle; when on, only newly imported books with "Unknown author" are auto-filled with the top candidate, failures never fail the import. Governs R6.
- **No bulk fetch of existing books in this release.** Auto-fetch covers the onboarding case; batch review for a v0.2 selection is deferred until cover previews have proven themselves. Governs R6, scope.

### Requirements

**Candidates with covers**

- R1. Open Library candidates parse `cover_i` into `https://covers.openlibrary.org/b/id/<id>-L.jpg`; Google Books candidates parse `volumeInfo.imageLinks.thumbnail` (upgraded to https). A candidate without a cover reference has `cover_url: None`.
- R2. Each candidate carries `cover_preview`: a small cover (`-M.jpg` for Open Library, the thumbnail for Google Books) downloaded by core fetch and inlined as a `data:` URL; a failed preview leaves `None` and never fails the fetch.
- R3. The fetch dialog shows each candidate's title, author, year, source and cover preview (or a placeholder), and has a "Replace cover" checkbox (default on).

**Applying metadata**

- R4. Applying a candidate updates title and author as today, and when "Replace cover" is on and the candidate has a cover URL, downloads the full-size cover and stores it; if the cover download or validation fails, title/author are still applied and the dialog/report says the cover was skipped with the reason.
- R5. A stored cover is `cover.jpg`, `cover.png`, `cover.gif` or `cover.webp`, chosen from the image bytes (not the URL); replacing a cover of another type removes the old file; the sidecar and index are updated; the grid refreshes that book's cover without a restart. Empty, oversized (>20 MB) or non-image bytes are rejected and leave the previous cover intact.
- R6. A Settings dialog (header gear button) offers "Auto-fetch metadata for books imported without metadata", off by default. When on, importing files runs fetch for each newly imported book whose author is "Unknown author"; if candidates exist, the top candidate is applied (title, author, cover); a missing cover or network failure is reported as a count, never an import error.

### Key Flows

- F1. Fetch metadata with a cover: open a book → Fetch metadata → candidates load with previews → tick/untick Replace cover → Use this → grid shows the new title and cover.
- F2. Cover fails, text succeeds: apply a candidate whose cover URL 404s or returns non-image bytes → book keeps old cover, gets the new title/author, and the dialog states the cover was skipped.
- F3. Auto-fetch on import: toggle on in Settings → drop three PDFs with unknown authors → app fetches for them, applies top candidates + covers, shows "Filled in metadata for 2 of 3 books".

### Acceptance Examples

- AE1. Covers R1, R2, R3. **Given** an Open Library response with `cover_i: 12345`, **then** the candidate has `cover_url` `.../b/id/12345-L.jpg` and a `cover_preview` data URL; a response with no `cover_i` yields `cover_url: None` and no preview, and the dialog renders a placeholder.
- AE2. Covers R4, R5. **Given** a book with a `cover.png` and a candidate with a JPEG cover URL, **when** applied with Replace cover on, **then** `cover.jpg` is written, `cover.png` is gone, the returned book's `meta.cover` is `cover.jpg`, and the grid loads the new image.
- AE3. Covers R4, R5. **Given** a cover URL returning HTML bytes, **when** applied, **then** title and author change, the existing cover file is untouched, and the result reports "cover skipped".
- AE4. Covers R6. **Given** auto-fetch on and three imported PDFs (two unknown authors, one with metadata), **then** fetch runs only for the two, their top candidates apply, one notice reports the count, and turning the network off still imports all three with an error-free import and a zero-filled notice.

### Scope Boundaries

Outside this product's identity: conversion, viewer/editor, content server, plugins, news, full-text search, custom columns, DRM.

Deferred for later, revisit on request: batch fetch with per-book review for a multi-book selection; manual "choose a cover from a file" import; fetching series/tags/year fields (our four fields stay); duplicate detection/merge; calibre library import; watch folders; USB send to Kindle; EPUB→AZW3 conversion spike.

### Dependencies / Assumptions

- Open Library `cover_i` and Google Books `volumeInfo.imageLinks` stay in their current response shapes; verify against live responses before release.
- `HttpClient` gains a binary `get_bytes` method (text `get` stays for JSON), both under the existing 10 s timeout.
- Covers live beside the book files as today (`cover.*`), so rebuild logic and `checked_file_path` need no schema change.

### Sources / Research

Next-feature ranking after v0.2.0 (from the calibre comparison in `docs/plans/2026-12-29-1551-feat-library-essentials-plan.md`):

1. **Metadata & covers fetch (this plan)** — the visible quality gap in a file-based library; small-medium effort, all inside the existing fetch pipeline.
2. **Calibre library import** — read `metadata.opf` (title, author, series, first tag, cover) from an existing calibre folder to migrate a library. Medium effort, strong adoption value.
3. **Duplicate detection and merge** — normalized key or content hash; merge two entries (formats combined). Small-medium.
4. **Watch folders** — auto-import new files from a chosen folder. Small.
5. **Send to Kindle over USB** — mounted-volume copy of Kindle-native formats; medium, platform mount quirks.
6. **EPUB→AZW3 conversion** — spike only; calibre's biggest half and conflicts with the no-conversion rule.

Deliberately not planned: content server, news recipes, plugins, viewer, editor, full-text search, virtual libraries, custom columns, catalogs, format comparison, DRM.

## Planning Contract

### Key Technical Decisions

- KTD1. `Candidate` gains `cover_url: Option<String>` and `cover_preview: Option<String>` (data URL). Serde fields skip when absent so existing JSON fixtures without covers keep parsing.
- KTD2. `metadata_fetch::HttpClient` gains `fn get_bytes(&self, url: &str) -> Result<Vec<u8>, String>`; `UreqClient` implements both methods with the same 10 s timeout. Tests inject a `MockHttp` whose byte responses are keyed by URL.
- KTD3. URL construction lives in `metadata_fetch`: Open Library `cover_i` → `https://covers.openlibrary.org/b/id/{id}-L.jpg` (full) and `...-M.jpg` (preview); Google Books `imageLinks.thumbnail` → force `https://` (preview and full use the same URL; Google's `zoom` is not modified). Previews are fetched one per candidate, capped at 200 KB each, and errors become `None`.
- KTD4. `Library::apply_cover(&mut self, id: &str, bytes: &[u8]) -> Result<Book>`: detect type by magic bytes (JPEG `FF D8`, PNG `89 50 4E 47`, GIF `47 49 46`, WebP `RIFF....WEBP`), reject empty/>20 MB/unknown, write `cover.<ext>`, remove any previous `meta.cover` with a different name, update `metadata.json` and the index row, return the book.
- KTD5. Service method `apply_candidate(id, candidate, replace_cover) -> Result<ApplyOutcome>` where `ApplyOutcome { book, cover_applied: bool, cover_error: Option<String> }`: update title/author first, then when `replace_cover` and `cover_url` exist, download via `get_bytes` and `apply_cover`; cover failures do not roll back the text update. Exposed as Tauri command `apply_candidate`.
- KTD6. Auto-fetch setting lives in `AppSettings` as `auto_fetch_metadata: bool` (serde default false). Service gains `auto_fetch_metadata()`, `set_auto_fetch_metadata(bool)`, and a shared `auto_fetch_imported(books: Vec<Book>) -> Vec<Book>` used by `import_files`, `import_folder` and `import_paths`: for books with `author == "Unknown author"`, fetch candidates and apply the top one with cover; any error is counted and skipped. Commands `get_settings` / `set_auto_fetch_metadata` back the Settings dialog.
- KTD7. Front end: `FetchDialog` renders the preview `<img>` (or placeholder) from `candidate.cover_preview`, adds the Replace cover checkbox (default checked), and calls `api.applyCandidate(id, candidate, replaceCover)`. On success App replaces the book in `books` and refreshes `covers[book.id]` via `api.coverDataUrl`. A new `SettingsSheet.svelte` opened from a header gear button holds the single toggle.
- KTD8. No new crates; base64 already present in `src-tauri`; image type detection is a small helper in core.

### High-Level Technical Design

```mermaid
graph LR
  DIALOG["FetchDialog (previews, Replace cover)"] -->|apply_candidate| CMD["Tauri command apply_candidate"]
  CMD --> SVC["Service"]
  SVC -->|update_meta| LIB["Library"]
  SVC -->|get_bytes cover_url| HTTP["HttpClient (ureq)"]
  SVC -->|apply_cover| LIB
  LIB --> FS["book dir: cover.<ext>, metadata.json, index.sqlite"]
  SET["SettingsSheet (auto-fetch toggle)"] -->|set_auto_fetch_metadata| SVC2["Service settings"]
  SVC -->|import + auto_fetch_imported| FETCH["metadata_fetch::fetch_candidates"]
  FETCH --> HTTP
```

### Assumptions

- Preview downloads (up to 3 small images per fetch) add acceptable latency (each capped by the 10 s timeout and 200 KB).
- Auto-fetch applies the top candidate without review only for books whose author is "Unknown author"; a wrong match is fixable with the existing Fetch metadata / Edit dialogs.

## Implementation Units

### U1. Core: candidate cover fields, cover URLs and previews

- **Goal:** Fetch returns candidates that carry a full cover URL and an inlined preview.
- **Requirements:** R1, R2
- **Files:** `crates/core/src/types.rs`, `crates/core/src/metadata_fetch.rs`, `crates/core/tests/metadata_fetch_test.rs`
- **Approach:** Per KTD1–KTD3. Parse `cover_i` (Open Library) and `imageLinks.thumbnail`/`smallThumbnail` (Google Books). After parsing a candidate list, download each preview with `get_bytes` (cap 200 KB) and set `cover_preview = Some("data:image/jpeg;base64,...")` (or png by magic bytes); failures leave `None`.
- **Test Scenarios:**
  - Open Library fixture with `cover_i` yields `cover_url` `.../b/id/12345-L.jpg`; without it `cover_url` is `None`.
  - Google Books fixture with `http://books.google.com/...thumbnail?id=x` yields an `https://` `cover_url`.
  - Mock byte client returns a tiny PNG for the preview URL → `cover_preview` starts with `data:image/png;base64,`.
  - Preview request fails or exceeds 200 KB → `cover_preview` is `None`, candidates still returned.
  - Existing fixture JSON without cover fields still parses.
- **Verification:** `cargo test -p calibre-lite-core metadata_fetch`
- **Dependencies:** none.

### U2. Core: apply_cover replaces the stored cover safely

- **Goal:** Downloaded cover bytes become the book's `cover.<ext>`, removing a differently typed old cover and rejecting bad bytes.
- **Requirements:** R5
- **Files:** `crates/core/src/library.rs`, `crates/core/src/util.rs`, `crates/core/tests/library_test.rs`
- **Approach:** Per KTD4. Magic-byte type detection helper in `util::image_ext(bytes)`. `apply_cover` validates size (1 byte..20 MB) and type, writes the new file, removes the previous cover when its filename differs, rewrites sidecar and index row.
- **Test Scenarios:**
  - PNG bytes on a book with `cover.png` replace it and return `meta.cover == Some("cover.png")`.
  - JPEG bytes on a book with `cover.png` write `cover.jpg`, remove `cover.png`, and the returned book points at `cover.jpg`.
  - HTML/random bytes are rejected with a metadata error and leave the existing cover file and `meta.cover` untouched.
  - Empty bytes and a 21 MB buffer are rejected.
  - Unknown/unsafe book id is rejected.
- **Verification:** `cargo test -p calibre-lite-core library`
- **Dependencies:** none.

### U3. Service and commands: apply_candidate, settings and auto-fetch

- **Goal:** One command applies text + cover and reports the outcome; settings store the auto-fetch toggle; imports auto-fill unknown-author books when enabled.
- **Requirements:** R4, R6
- **Files:** `src-tauri/src/service.rs`, `src-tauri/src/lib.rs`, `crates/core/src/types.rs` (AppSettings field), `src-tauri/tests/service_test.rs`, `src/lib/api.ts`
- **Approach:** Per KTD5, KTD6. Service keeps a test-injectable `HttpClient`; `apply_candidate` runs update meta then cover. `auto_fetch_imported` loops over books with `author == "Unknown author"`, calls `fetch_candidates`, applies the top candidate (via same helper) and counts successes; it never returns Err for network/cover failures. `import_files`/`import_folder` call it when the setting is on and return the refreshed list. Commands: `apply_candidate`, `get_settings` (returns `{auto_fetch_metadata}`), `set_auto_fetch_metadata`.
- **Test Scenarios:**
  - `apply_candidate` with a candidate whose cover URL returns PNG bytes updates title/author and cover, returns `cover_applied: true`.
  - Candidate with failing cover download still updates title/author, returns `cover_applied: false` and a `cover_error` string.
  - `replace_cover: false` updates text only and never requests the cover URL.
  - `set_auto_fetch_metadata(true)` persists across a fresh `Service` on the same config store; default is false.
  - Import with auto-fetch on: two unknown-author fixtures get top candidates applied; a book with real metadata is skipped; with the HTTP client failing, import still returns books and the auto-fetch count is 0.
- **Verification:** `cargo test -p calibre-lite`
- **Dependencies:** U1, U2.

### U4. UI: fetch dialog previews and Replace cover

- **Goal:** Candidates show their covers and applying uses the checkbox.
- **Requirements:** R3, R4
- **Files:** `src/lib/filter.ts` (Candidate type), `src/lib/components/FetchDialog.svelte`, `src/lib/components/FetchDialog.test.ts`, `src/App.svelte`, `src/lib/api.ts`, `src/App.test.ts`
- **Approach:** Per KTD7. Dialog shows a 40×60 preview img when `candidate.cover_preview` exists, else a placeholder block; a "Replace cover" checkbox defaults checked; apply calls `api.applyCandidate(book.id, candidate, replaceCover)`. App updates the book from `outcome.book`, refreshes the cover cache entry, closes the dialog, and shows a notice (or the dialog/user banner reports "cover skipped" when `cover_error` is set).
- **Test Scenarios:**
  - Candidates with previews render an img with the data URL; candidates without render a placeholder.
  - The checkbox is checked by default; unchecking passes `false` to `apply_candidate`.
  - A `cover_error` response keeps the dialog/notice showing "cover skipped" text while the book updates.
  - After apply, `coverDataUrl` is called for that book and the card shows the new image.
- **Verification:** `npm run test`
- **Dependencies:** U3.

### U5. UI: Settings sheet with the auto-fetch toggle

- **Goal:** The auto-fetch setting is reachable in the app.
- **Requirements:** R6
- **Files:** `src/lib/components/SettingsSheet.svelte`, `src/lib/components/SettingsSheet.test.ts`, `src/App.svelte`, `src/lib/api.ts`, `src/App.test.ts`
- **Approach:** Header gear button ("Settings") opens the sheet. On open it calls `api.getSettings`; the checkbox toggles and saves through `api.setAutoFetchMetadata(bool)`; Save/Cancel or immediate-save with a Saved note; errors shown inline.
- **Test Scenarios:**
  - Opening sends `get_settings` and reflects the current value.
  - Toggling and saving calls `set_auto_fetch_metadata(true)`.
  - A save failure shows the error and keeps the sheet open.
- **Verification:** `npm run test`
- **Dependencies:** U3.

### U6. Version 0.3.0, docs and release

- **Goal:** Ship the feature set as 0.3.0 with a full asset set on the release.
- **Requirements:** R1–R6 (release packaging)
- **Files:** `Cargo.toml`, `src-tauri/tauri.conf.json`, `package.json`, `CHANGELOG.md`, `README.md`
- **Approach:** Bump versions; CHANGELOG entry; README feature list, smoke checklist steps for previews/cover replace/auto-fetch, Known limits unchanged. Merge to `main`, tag `v0.3.0`, let CI build Linux/Windows/macOS, download all three artifacts and attach `.deb`, `.rpm`, tarball, macOS `.dmg`, Windows `.msi`/`.exe` to the release, reinstall the Linux user copy via `scripts/install-linux-user.sh`.
- **Test Scenarios:**
  - All gates pass at 0.3.0; release page lists Linux (deb, rpm, tarball), macOS dmg, Windows msi + exe.
- **Verification:** Local gates + green CI run; release asset list checked.
- **Dependencies:** U1–U5.

## Verification Contract

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- `npm test`, `npm run build`.
- All tests offline: candidate JSON and cover bytes come from fixtures through a mock `HttpClient`; no test touches Open Library, Google Books or the network.
- Manual smoke additions (README): fetch with preview + Replace cover on; apply a candidate with a dead cover URL → text applied, cover skipped; toggle auto-fetch, drop two unknown-author PDFs → notice count; restart → toggle persists.

## Definition of Done

- R1–R6 are true; AE1–AE4 pass as automated tests and the manual smoke steps.
- Cover files of the correct type appear in the book directory and old covers of a different type are gone; rebuild still finds the new cover.
- New unit scenarios exist; the existing 71 Rust + 69 Vitest tests still pass.
- 0.3.0 tagged and released with Linux, macOS and Windows assets; Linux user copy on lenovo reinstalled.
