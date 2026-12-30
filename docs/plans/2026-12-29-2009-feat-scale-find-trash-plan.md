---
title: Library at Scale - Search, Sort, Covers and Trash - Plan
type: feat
date: 2026-12-29
topic: scale-find-trash
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-plan-bootstrap
execution: code
---

# Library at Scale - Search, Sort, Covers and Trash - Plan

## Goal Capsule

- **Objective:** v0.5.0 makes Calibre Lite usable on a real calibre-sized library (hundreds to thousands of books): covers load as small cached thumbnails and the grid renders in batches; search covers every metadata field with field operators and health filters; sort and facets understand series indexes, years and series; accidental removals can be seen and restored from a Trash view and the trash can be emptied deliberately.
- **Means:** A thumbnail pipeline in the Rust core (`image` crate, 480px JPEG cache under `.calibre-lite/thumbs/`), a progressive grid, a query language in the front end (`tag:`, `series:`, `author:`, `year:`, `format:`, `is:`), upgraded sort/facet helpers, and a trash listing/restore/empty API with manifests.
- **Product authority:** Library browsing, search, performance and data safety; no new content types, no conversion changes, no new metadata sources.
- **Execution profile:** One branch, one commit per unit; release as 0.5.0 with all six platform assets.
- **Who finishes:** `ce-work` executes; the user merges and tags.

## Product Contract

### Summary

v0.4.0 made the app look right and gave metadata a real workspace. What still breaks down as the library grows: every card embeds the full-size cover as a base64 `data:` URL and all cards render at once; search only looks at title and author; there is no way to sort by year or by a book's position in a series; series cannot be filtered like tags; and Remove silently moves folders to `.calibre-lite/trash/` with no way to see or restore them from the app. This plan closes those gaps.

### Problem Frame

Grounded in the v0.4.0 tree (`4b5b03b`):

1. `Service::cover_data_url` reads the entire cover file and returns it as a `data:` URL; the grid renders every book in one `{#each visibleBooks}` loop with no batching and no thumbnail step. A 500-book library ships hundreds of megapixels of image data from Rust to the webview on launch, and the DOM contains every card. This was flagged as a known limit in the v0.4.0 release notes.
2. `src/lib/library.ts` `applyView` matches `normalize(query)` against title and author only. Tags, series, year, publisher, language, ISBN and format are unsearchable. There is no way to ask for "books missing a cover" or "books with an unknown author" — the exact set a user wants to fix after an import.
3. `sortBooks` supports title, author, added and series; series sorting compares series names only, ignoring `series_index`, and there is no year sort. `availableFacets` exposes only formats and tags — no series facet — so a 40-book series cannot be isolated.
4. `Library::delete_book` and `merge_books` move folders into `.calibre-lite/trash/<id>-<unixsecs>` and there is no listing, restore or empty operation in core, service or UI. The remove toast mentions trash but users must open a hidden folder by hand to recover a book; merged-away duplicates pile up forever.
5. The ContextBar filter strip and `ViewOptions` have no place for series filters, and `ShortcutSheet` has no hint about what search accepts.

### Key Decisions

- **Thumbnails, not full covers, in the UI.** Add `image` (0.25, default-features off, features `jpeg`, `png`, `gif`, `webp`) to the core crate. `cover_thumb_url(id)` returns a cached JPEG data URL whose longest edge is 480px (quality ~80), stored under `.calibre-lite/thumbs/<id>-<source_len>-<source_mtime>.jpg`. Any cover change changes the fingerprint; stale `id-*` files are pruned when a new thumb is written. If decoding fails or the source exceeds safe limits, fall back to the original bytes as a `data:` URL when the mime is a known image; otherwise `None`. Replaces `cover_data_url` (command, api wrapper, App usage, tests). Governs R1–R3.
- **Progressive grid.** `BookGrid` mounts a batch of 60 cards, watches a sentinel with `IntersectionObserver` (plus a visible "Show more books" button for keyboard/jsdom), and resets the batch when the view identity (query + filters + sort) changes. No windowing math, no layout shift. Shows "Showing X of Y". Governs R4.
- **Search is a small query language, parsed in one module.** New `src/lib/search.ts`: double-quote aware tokenizer, `field:value` operators, plain terms match across title, author, series, tags, publisher, language, ISBN and year, all tokens ANDed. Supported fields: `title`, `author`, `series`, `tag`/`tags`, `publisher`, `language`, `isbn`, `year`, `format`/`ext`, and `is:` with `no-cover`, `no-year`, `unknown-author`, `no-tags`, `no-series`, `no-isbn`. Unknown prefixes stay plain text; empty values are ignored. Matching uses the existing `normalize`. Governs R5–R7.
- **Sort and facets grow with the data.** `SortKey` adds `year`; `sortBooks` compares year (missing last in both directions) and, for `series`, compares series name then `series_index` (missing last in both directions). `availableFacets` adds `series`; `ViewOptions` adds `series: string[]` (OR within series, AND with other groups/search); `ContextBar` renders a Series chip group in the scroll strip and a "Year" sort option. Governs R8–R9.
- **Trash is a first-class, auditable view.** New trash manifest `.calibre-lite/trash/<entry>.json` written by remove and merge: `{ book_id, trashed_at, reason }`. `Library::list_trash` reads manifests and falls back to legacy folder names (`<id>-<stamp>[-n]`) plus `metadata.json`; entries include `entry`, `book_id`, `title`, `author`, `formats`, `bytes`, `trashed_at`, `reason`. `restore_trash(entry)` moves the folder back to the library (original id when free, otherwise `<id>-r<n>`), rebuilds its index row, returns the new book and removes the manifest; `empty_trash()` deletes only direct children of the trash directory plus manifests and returns the count. Every entry name is validated as a single path component and resolved inside the trash dir. Governs R10–R12.
- **Trash UI is explicit.** Overflow menu gains **Trash…**; `TrashDialog` lists entries newest first with title, author, formats, size and trashed date, a Restore button per row, and a danger **Empty trash…** that opens a confirmation naming the entry count and that deletion is permanent. Governs R13.

### Requirements

**Covers and grid performance**

- R1. `cover_thumb_url(id)` returns `Option<String>`: a `data:image/jpeg;base64,...` URL for the generated 480px-max-edge thumbnail; `None` when the book has no cover or the file cannot be used. Existing cover-less placeholders stay unchanged.
- R2. Thumbnail cache lives in `.calibre-lite/thumbs/`, keyed by `<id>-<len>-<mtime>.jpg`; a second call for the same cover does not re-encode; writing a new thumb removes older `<id>-*` files; `apply_cover` (fetch/import) produces a new fingerprint automatically. Corrupt/oversized sources (any side > 6000 px or > 36 MP) fall back to the original data URL when the original mime is JPEG/PNG/GIF/WebP and the file is ≤ 6 MB, else `None`.
- R3. `cover_data_url` is replaced by `cover_thumb_url` in the Tauri command list, `src/lib/api.ts`, `App.svelte` cover loading and cover refresh after applying a cover; Rust service tests updated and extended.
- R4. `BookGrid` renders at most 60 cards initially; an intersection sentinel and a "Show more books" button load the next 60; a status line reads "Showing X of Y"; the batch resets when the view key (query, formats, tags, series, sort, direction) changes. Selection and keyboard behavior unchanged.

**Search, sort and facets**

- R5. `src/lib/search.ts` exports `matchesQuery(book: Book, query: string): boolean` and `searchTips(): { syntax: string; example: string; note: string }[]`; query parsing is quote-aware (`author:"Ada Author"`), field names and `is:` values are case-insensitive, plain terms are matched with `normalize` against title, author, series, each tag, publisher, language, ISBN digits/string and year text.
- R6. Field operators: `title:`, `author:`, `series:`, `tag:`/`tags:` (any tag), `publisher:`, `language:`, `isbn:`, `year:YYYY`, `format:`/`ext:` (any format), and `is:` predicates `no-cover` (no `meta.cover`), `no-year`, `unknown-author` (author empty or "Unknown author"), `no-tags`, `no-series`, `no-isbn`. Multiple tokens are ANDed. An unrecognised `foo:bar` token is treated as plain text; a recognised field with an empty value is ignored.
- R7. `applyView` uses `matchesQuery` for the query and keeps existing format/tag filters combined with AND; the search placeholder becomes "Search title, author, tags, series, ISBN…" and `ShortcutSheet` gains a short "Search tips" section listing examples (`tag:fiction`, `series:dune`, `is:no-cover`, `year:1965`, `format:epub`).
- R8. `SortKey` adds `year`. `sortBooks`: year sorts ascending/descending with missing years always last; series sorts by series name then `series_index`, missing series last in both directions, and missing index last within a series in both directions.
- R9. `availableFacets` adds `series` (sorted, case-insensitive); `ViewOptions` adds `series: string[]` filtering (match if the book's series is in the selected set); `ContextBar` renders the Series chip group inside the existing scroll strip after Tags and includes series in "Clear filters"; the Sort select offers Title, Author, Recently added, Series, Year. Existing tests updated; new tests for every operator, sort and facet.

**Trash**

- R10. Core trash API: `TrashEntry` type; `Library::list_trash() -> Vec<TrashEntry>` (newest first; tolerates missing/corrupt manifests, skips stray non-directories and manifest files, ignores files not in the index? no — includes all entries); `Library::restore_trash(entry) -> Book` (validates entry, reconstructs folder with sidecar/formats/cover, upserts index row, removes manifest); `Library::empty_trash() -> usize` (removes direct child directories and manifests, returns removed count; never follows symlinks out of the trash dir).
- R11. `delete_book` and the merge path write `<entry>.json` manifests with `trashed_at` (Unix seconds) and `reason` (`removed` / `merged`); folder naming stays `<id>-<stamp>[-n]`; legacy trash folders from v0.4.x are listable and restorable via folder-name parsing.
- R12. Tauri commands `list_trash`, `restore_trash`, `empty_trash` added to `lib.rs` and `src/lib/api.ts` (restore returns the book; App refreshes the whole list via `listBooks` or the command returns the updated `Vec<Book>` — use `Vec<Book>` to match delete_books). Service methods wrap core calls and never block the main thread (spawn_blocking in commands).

**Trash UI and polish**

- R13. Overflow menu has **Trash…** opening `TrashDialog` (Dialog primitive): loading state, error state, empty state ("Trash is empty"), rows with title, author, format badges, size and trashed date, Restore button per row, and **Empty trash…** which swaps to a confirmation step ("Permanently delete N items? This cannot be undone.") before calling `empty_trash`. Restoring refreshes the library grid and removes the row; a toast reports restored/emptied counts.
- R14. Remove success toast says the book moved to Trash (e.g. "Removed 1 book to Trash."), and the no-results state shows the active query with a single "Clear search and filters" button that clears query, formats, tags and series.

### Key Flows

- F1. Large library: open a 500-book library → first 60 cards appear quickly using small thumbnails; scrolling to the bottom loads 60 more; "Showing 120 of 500" updates; changing the search resets to one batch.
- F2. Field search: type `tag:"science fiction" series:dune is:no-isbn` → only matching books; plain `herbert` matches author; `year:1965` matches Dune; `is:no-cover` shows cover-less books for a fetch pass.
- F3. Series browsing: click the Series chip "Saga" → only Saga books; sort by Series → Saga #1, #2, … with series-less books last; sort by Year → newest first, missing years last.
- F4. Safe removal: select a book → Remove → confirm → toast "Removed 1 book to Trash." → overflow Trash… lists it with title/author → Restore → book is back in the grid with its formats and cover.
- F5. Empty trash: Trash… → Empty trash… → confirmation names N items → confirm → trash is empty, toast reports permanent deletion; files are gone from `.calibre-lite/trash/`.

### Acceptance Examples

- AE1 (R1–R3). Book with a 1200×1800 PNG cover: first `cover_thumb_url` returns a JPEG data URL that decodes to ≤ 480px on the longest edge and writes one file in `.calibre-lite/thumbs/`; second call returns without re-encoding; after `apply_cover` with a different image the cache file for that id is replaced (new fingerprint); a text file renamed `.jpg` falls back to original bytes or `None` without error.
- AE2 (R4). 150 visible books: 60 cards in the DOM, status "Showing 60 of 150"; click Show more → 120 → 150; typing in search resets to ≤ 60.
- AE3 (R5–R7). `tag:fiction` matches by tag regardless of case; `author:"ada author"` matches a two-word author; `is:no-cover` returns only books with no cover; `foo:bar` searches literally; `applyView` combines `tag:` with chip filters.
- AE4 (R8–R9). Sort Year desc places 2023 before 2011 and year-less books last; sort Series asc orders Saga #1 before Saga #2 and missing index after numbered entries; series facet lists unique series and filter narrows the grid; Clear filters resets series too.
- AE5 (R10–R12). Delete a book → `.calibre-lite/trash/<id>-<stamp>/` plus `<entry>.json` exist, `list_trash` includes it with reason `removed`; restore recreates `<id>/` and index row, removes manifest; if `<id>` already exists restore uses `<id>-r2`; legacy folder without manifest lists from metadata.json; `empty_trash` deletes only trash children and manifests.
- AE6 (R13–R14). Trash dialog shows entry, restore removes the row and adds the book back; Empty trash requires confirmation; remove toast mentions Trash; empty search results show the query and clear button resets every filter group.

### Scope Boundaries

Outside this plan: collections/shelves, multi-author arrays, cover-from-file upload, export/catalog, saved searches, batch Send to Kindle, MOBI conversion improvements, custom columns, reading stats.

Deferred for later (after 0.5): collections/shelves with membership; multi-author + author sort name; cover picker from local file; saved searches on top of the new query language; export catalog CSV/JSON; metadata health dashboard with bulk fetch over `is:` filters; true list/grid virtualization if libraries exceed ~5k; background thumbnail warm-up on import.

### Dependencies / Assumptions

- New Rust dependency: `image = { version = "0.25", default-features = false, features = ["jpeg", "png", "gif", "webp"] }` in `crates/core`. Thumbnail output is JPEG; the `jpeg` encoder is included in the `image` crate. Installer size must stay under the 25 MB gate (`LIMIT_MB=25 bash scripts/check-size.sh`); deb/rpm were 8.06/8.07 MiB in 0.4.0.
- `.calibre-lite/thumbs/` and `.calibre-lite/trash/` are internal cache/trash directories; tests use `tempfile`; no migration needed for existing libraries beyond reading legacy trash folders.
- `IntersectionObserver` is unavailable in jsdom; the grid keeps a visible Show more button as the fallback and test hook.
- Existing tests that mock `api.coverDataUrl` move to `api.coverThumbUrl`.

### Sources / Research

- v0.4.0 code review: `src/lib/library.ts` (sort/facets/applyView), `src/lib/components/BookGrid.svelte`, `src/App.svelte` (`loadCovers`, `refreshCover`), `src-tauri/src/service.rs` (`cover_data_url`, `delete_books`, `merge_books`), `crates/core/src/library.rs` (`trash_dir`, `delete_book`, `merge_books`).
- calibre behaviours worth matching: search covers metadata fields and supports tag/series queries; series sort respects series index; trash/restore is visible in the UI rather than a hidden folder.

Ranked candidates considered beyond this plan: (1) collections/shelves, (2) multi-author + author sort name, (3) cover-from-file picker, (4) saved searches, (5) export catalog, (6) metadata health dashboard, (7) batch Send to Kindle, (8) MOBI TOC/CSS, (9) custom columns, (10) reading queue.

## Planning Contract

### Key Technical Decisions

- KTD1. Thumbnail module in core (`crates/core/src/covers.rs`) with `thumb_data_url(cover_path: &Path) -> Result<Option<String>>`-style helper and cache path derived from `Library` root; `Library` exposes `cover_thumb_url(id)` that resolves the checked cover path and calls it with `thumbs_dir`. Cache filename uses source file `len` and `modified` Unix seconds; before writing a new thumb for `id`, remove other files whose name starts with `{id}-`. Encode via `image::imageops::thumbnail` (fast integer resize) down to max edge 480 keeping aspect, then `image::codecs::jpeg::JpegEncoder::new_with_quality(..., 80)`.
- KTD2. Decode safety: read dims with `image::image_dimensions` first; if either side > 6000 or `w*h > 36_000_000`, skip decode and return the original data URL when mime is an allowed image and bytes ≤ 6 MiB, else `None`. Any decode/resize error follows the same fallback; never propagate an error for a bad cover file (the UI placeholder stands in).
- KTD3. Replace `Service::cover_data_url` with `Service::cover_thumb_url`; command in `lib.rs` uses `spawn_blocking` like other commands; front end wraps `api.coverThumbUrl(id)` returning `string | null`.
- KTD4. `BookGrid.svelte` owns `visibleCount = $state(60)` and `let sentinel: HTMLDivElement`; `$effect` on a `viewKey: string` prop resets count to batch; a second `$effect` creates an `IntersectionObserver` on the sentinel with `rootMargin: "600px 0px"` (guarded by `typeof IntersectionObserver !== "undefined"`) and disconnects on cleanup; a "Show more books" button also calls loadMore; status line uses `aria-live="polite"`.
- KTD5. `src/lib/search.ts` exports `tokenize(query: string): { field: string | null; value: string }[]` and `matchesQuery`. Tokenizer: walk chars; whitespace separates tokens; quotes keep spaces inside value; a token may be `field:value` where `field` is matched case-insensitively against the supported field set (aliases normalized before use); quotes stripped; unclosed quote runs to end. `is:` values matched against fixed set; unknown value → token matches nothing (keeps predictable health filters) — only unknown *fields* fall back to plain text.
- KTD6. Plain-term matching normalizes each haystack field (title, author, series, tags joined, publisher, language, isbn, year string) and checks `includes(term)`; field operators check the specific field only; `format:` matches any `formats[].ext`; `is:unknown-author` treats empty/"unknown author" (case-insensitive) as true; `is:no-cover` is `!book.meta.cover`.
- KTD7. `library.ts` `sortBooks` adds `year` branch (books without year filtered last like series) and extends series branch: compare series name; if equal compare `series_index` with `Number.POSITIVE_INFINITY` for missing so missing indices sort last irrespective of direction; direction flips only real comparisons, never the with/without partitioning.
- KTD8. Trash manifest path: `trash_dir().join(format!("{entry}.json"))`, entry folder `trash_dir().join(entry)`; manifest struct `{ book_id, trashed_at, reason }` serialized JSON. `list_trash` enumerates `read_dir(trash)` directories only; entry metadata from sidecar (`metadata.json` read via existing load helper or direct read), format list from files with known extensions, bytes summed; `trashed_at` from manifest else parsed suffix else folder mtime; sort descending. Legacy entry folder parse strips trailing `-<digits>` and optional `-<digits>` suffix to recover `book_id`; if parsing fails, `book_id` = entry.
- KTD9. `restore_trash` validates `util::is_safe_component(entry)`, refuses paths that are not directories directly under trash, computes destination id = manifest.book_id (or parsed) and if `root/<id>` exists picks `<id>-r2`, `<id>-r3`, …; `fs::rename(folder, dest)`; load book from destination (reuse `load_book_dir`-style read: sidecar or defaults, formats from files) and upsert index; remove manifest; return `Book`. `empty_trash` validates each child via `is_safe_component`, removes directories with `fs::remove_dir_all` only if not symlink, removes `.json` manifests; returns removed directory count. This is an irreversible operation and the UI must confirm first.
- KTD10. Tauri commands `list_trash`, `restore_trash`, `empty_trash`; `restore_trash`/`empty_trash` return updated `Vec<Book>` / count; App reloads books + covers after restore; `TrashDialog` owns its loading/confirm state and calls api directly; testids `trash-row`, `trash-restore`, `trash-empty`, `trash-confirm`.
- KTD11. `ShortcutSheet` adds a static "Search tips" list from `searchTips()`; `SearchBar` placeholder/aria-label updated; `App.svelte` builds `viewKey = JSON.stringify([query, selectedFormats, selectedTags, selectedSeries, sortKey, sortDir])` and passes it to `BookGrid`.

### High-Level Technical Design

```mermaid
graph TD
  UI["App.svelte"] --> GRID["BookGrid (60-card batches, viewKey reset)"]
  GRID --> THUMB["api.coverThumbUrl(id)"]
  THUMB --> SVC["Service::cover_thumb_url"]
  SVC --> COVERS["covers.rs: decode -> 480px JPEG -> data URL"]
  COVERS --> CACHE[".calibre-lite/thumbs/<id>-<len>-<mtime>.jpg"]
  UI --> VIEW["library.ts applyView / availableFacets / sortBooks"]
  VIEW --> SEARCH["search.ts matchesQuery(query)"]
  VIEW --> FILTERS["format / tag / series chips"]
  UI --> TRASHUI["TrashDialog (list, restore, empty + confirm)"]
  TRASHUI --> TRASHSVC["api listTrash / restoreTrash / emptyTrash"]
  TRASHSVC --> LIB["Library trash API"]
  LIB --> TRASHDIR[".calibre-lite/trash/<entry>/ + <entry>.json"]
```

### Implementation Units

### U1. Search module

- **Goal:** Full-field query language with field operators, quotes and `is:` health filters.
- **Requirements:** R5, R6
- **Files:** `src/lib/search.ts`, `src/lib/search.test.ts`
- **Approach:** Per KTD5, KTD6. `searchTips()` returns the examples used by the shortcut sheet.
- **Test Scenarios:** Plain term matches title/author/tag/series/publisher/isbn/year; `author:"ada author"` with quotes; `tag:fiction` case-insensitive; `format:epub` matches multi-format books; `is:no-cover`, `is:unknown-author`, `is:no-tags`, `is:no-year`, `is:no-series`, `is:no-isbn`; AND of multiple tokens; unknown `foo:bar` falls back to plain text; `is:` unknown value matches nothing; empty query matches all; tokenizer handles unclosed quotes.
- **Verification:** `npm run test`
- **Dependencies:** none.

### U2. Library view helpers

- **Goal:** Year sort, series-index-aware series sort, series facet/filter, and query integration.
- **Requirements:** R7, R8, R9
- **Files:** `src/lib/library.ts`, `src/lib/library.test.ts`
- **Approach:** Per KTD7; extend `ViewOptions.series`, `availableFacets`, `applyView`; existing filter fixtures updated.
- **Test Scenarios:** Year asc/desc with missing years last both ways; series asc orders `Saga #1`, `Saga #2` with `Dune` ordering by name, missing index last within a series; series desc flips names/indices but keeps series-less last; series facet unique/sorted; applyView `series: ["Saga"]` plus search `tag:` combined with chips; clearing behaves through options.
- **Verification:** `npm run test`
- **Dependencies:** U1.

### U3. ContextBar, search placeholder, shortcut tips, App wiring

- **Goal:** Series filter chips, Year sort, search tips, viewKey.
- **Requirements:** R7, R9, KTD11
- **Files:** `src/lib/components/ContextBar.svelte`, `ShortcutSheet.svelte`, `SearchBar.svelte`, `src/App.svelte`, `src/App.test.ts`
- **Approach:** Add `series` facet props/bindings; Series group after Tags in `.filter-scroll`; add Year `<option>`; ShortcutSheet Search tips section; placeholder/aria-label update; App passes `series` to ViewOptions and `viewKey` to BookGrid.
- **Test Scenarios:** Series chip filters grid; Clear filters clears query+formats+tags+series; Year sort option reorders; search placeholder query; shortcut sheet shows search tips examples; App test selecting series chip then clearing restores all books.
- **Verification:** `npm run test`
- **Dependencies:** U2.

### U4. Backend cover thumbnails

- **Goal:** 480px cached JPEG thumbnails with safe fallbacks, replacing full-size cover data URLs.
- **Requirements:** R1, R2, R3
- **Files:** `crates/core/Cargo.toml` (image dep), `crates/core/src/covers.rs`, `crates/core/src/lib.rs`, `crates/core/src/library.rs`, `crates/core/src/types.rs` (if an outcome type is shared), `src-tauri/src/service.rs`, `src-tauri/src/lib.rs`, `src-tauri/tests/service_test.rs`, `src/lib/api.ts`
- **Approach:** Per KTD1–KTD3. Tests generate fixture images with `image` inside the core/service tests; a 1200×1800 PNG cover, a corrupt `cover.jpg` text file, and a 9000×9000 generated or synthetic header case if cheap (or construct a PNG header with huge dimensions without full pixel data) cover the paths.
- **Test Scenarios:** Thumbnail exists, JPEG magic, decodes ≤ 480px max edge; second call does not rewrite the cache file (mtime unchanged); new cover after `apply_cover` yields a different thumb and old cache files for the id are removed; corrupt image returns original data URL when mime recognized else None; book without cover returns None; oversized dims skip decode; command/api wrapper renamed and all Rust service tests compile with `cover_thumb_url`.
- **Verification:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`; `LIMIT_MB=25 bash scripts/check-size.sh` after release build.
- **Dependencies:** none.

### U5. Backend trash API

- **Goal:** List, restore and empty the library trash with manifests and legacy fallback.
- **Requirements:** R10, R11, R12
- **Files:** `crates/core/src/library.rs`, `crates/core/src/types.rs` (`TrashEntry`, manifest structs), `crates/core/tests/library_test.rs`, `crates/core/tests/features_test.rs`, `src-tauri/src/service.rs`, `src-tauri/src/lib.rs`, `src-tauri/tests/service_test.rs`, `src/lib/filter.ts`, `src/lib/api.ts`
- **Approach:** Per KTD8–KTD10. Reuse existing sidecar read helper where possible; add `reason` constants "removed"/"merged"; update `delete_book` and `merge_books` to write manifests and use a shared `move_to_trash(dir, id, reason) -> entry` helper replacing duplicated folder naming.
- **Test Scenarios:** Delete writes manifest + folder; list_trash newest first with title/author/formats/bytes/trashed_at/reason; merge produces a `merged` entry; restore moves folder back, restores index row and formats, removes manifest, returns Book; restore when original id folder exists picks `<id>-r2`; legacy folder without manifest (manually created `id-stamp` + metadata.json) lists and restores; restore rejects `../evil` and nonexistent entries; empty_trash removes direct child dirs + manifests, leaves unrelated files outside trash and returns count; restore/empty return updated books to command layer.
- **Verification:** `cargo test --workspace`, `cargo clippy ... -D warnings`
- **Dependencies:** none (parallel with U4).

### U6. Trash dialog

- **Goal:** See, restore and deliberately empty trash from the app.
- **Requirements:** R13
- **Files:** `src/lib/components/TrashDialog.svelte`, `TrashDialog.test.ts`, `src/lib/components/AppBar.svelte`, `src/App.svelte`, `src/App.test.ts`
- **Approach:** Per KTD10. Overflow menu entry "Trash…" (testid not needed; role menuitem name "Trash…"); `TrashDialog` fetches `api.listTrash()` on mount; Restore button calls `api.restoreTrash(entry)` then removes row and updates App books via callback `onchanged(books)`; Empty trash toggles confirm step with testids; errors shown with role alert and dialog stays open.
- **Test Scenarios:** Opening from overflow shows entries and empty state; restore calls api and row disappears + App grid gains the book; empty trash shows confirmation naming count, cancel keeps entries, confirm calls api.emptyTrash and shows empty state; failure shows alert and keeps dialog open; TrashDialog unit tests for loading/error/confirm.
- **Verification:** `npm run test`
- **Dependencies:** U5.

### U7. Grid thumbnails and progressive rendering

- **Goal:** Fast first paint and throttled DOM on large libraries.
- **Requirements:** R3, R4
- **Files:** `src/lib/components/BookGrid.svelte`, `BookGrid.test.ts`, `src/App.svelte`, `src/App.test.ts`, `src/lib/api.ts`
- **Approach:** Per KTD4, KTD11. `BATCH_SIZE = 60` exported from BookGrid or a helper; sentinel + Show more button; status line "Showing X of Y"; `App.loadCovers` and `refreshCover` call `coverThumbUrl`; mocks updated in App tests.
- **Test Scenarios:** 150 books render 60 cards and "Showing 60 of 150"; clicking Show more adds 60 → 120 → 150; changing query/filter resets to 60; clicking a card in first batch still selects; App test mock `coverThumbUrl` resolves and cards show img.
- **Verification:** `npm run test`
- **Dependencies:** U4, U3 (viewKey prop).

### U8. No-results polish and docs alignment

- **Goal:** Clear-filters button clears every group and shows the active query; README/CHANGELOG/checklist updated.
- **Requirements:** R14; docs for R1–R13
- **Files:** `src/App.svelte`, `src/App.test.ts`, `README.md`, `CHANGELOG.md` (0.5.0 entry), `docs/plans/2026-12-29-2009-feat-scale-find-trash-plan.md`
- **Approach:** `clearFilters` clears query/formats/tags/series; no-results shows `No books match “{query}”` when query present; README features + Search syntax section + smoke checklist items 24–30; CHANGELOG describes thumbs, search, trash; document known limit that thumbnails are generated lazily on first view.
- **Test Scenarios:** No-results with query shows query and button; clicking clears all four control groups and restores full grid; remove toast text updated to "Removed 1 book to Trash.".
- **Verification:** `npm run test`
- **Dependencies:** U3, U6, U7.

### U9. Version 0.5.0, docs, release

- **Goal:** Ship 0.5.0 with all six platform assets.
- **Requirements:** R1–R14 packaging
- **Files:** `Cargo.toml`, `Cargo.lock`, `package.json`, `package-lock.json`, `src-tauri/tauri.conf.json`, `CHANGELOG.md`, `README.md`
- **Approach:** Bump versions; CHANGELOG 0.5.0; merge branch to main; tag `v0.5.0`; build Linux `.deb`/`.rpm`/tarball locally, push and wait for green CI run, pull macOS `.dmg` and Windows `.msi`/`.exe` from CI artifacts and attach all six; reinstall the Linux user copy.
- **Test Scenarios:** All gates at 0.5.0; `check-size.sh` reports each installer under 25 MB; release page lists six assets with plausible sizes.
- **Verification:** Local gates + green CI run.
- **Dependencies:** U1–U8.

## Verification Contract

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (new core tests for covers and trash).
- `npm test` (search, library, BookGrid, TrashDialog, App), `npm run build`.
- `LIMIT_MB=25 bash scripts/check-size.sh` on release bundles.
- Manual smoke on lenovo: seeded 6-book demo library; verify thumbnails render (covers smaller payload, placeholder for missing), 150+ synthetic books show 60-card batches + Show more, search operators (`tag:fiction`, `series:dune`, `is:no-cover`, `author:"ada author"`), series chips + Year sort, remove → Trash dialog → restore, Empty trash confirmation (use a throwaway copy of demo data).
- Release check: six assets on GitHub release; Linux user copy reinstalled; `~/.config/.../settings.sqlite` left as the user had it (demo seeding cleaned up).

## Definition of Done

- R1–R14 true; AE1–AE6 pass as automated tests plus manual smoke.
- Existing v0.4.0 behaviour preserved: import (files/folder/calibre/watch), metadata workspace and per-field suggestions, bulk review queue, duplicates/merge, Kindle send/USB/convert, shortcuts, settings, first-run paths, sidecar compatibility.
- Installers under 25 MB; new Rust dependency limited to `image`; no new front-end dependencies.
- 0.5.0 tagged and released with Linux, macOS and Windows assets; Linux user copy reinstalled.
