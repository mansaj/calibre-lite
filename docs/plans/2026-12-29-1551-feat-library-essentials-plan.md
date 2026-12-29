---
title: Library Essentials - Plan
type: feat
date: 2026-12-29
topic: library-essentials
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-plan-bootstrap
execution: code
---

# Library Essentials - Plan

## Goal Capsule

- **Objective:** Give Calibre Lite the library-management basics a reader expects — select, sort, filter, inspect, bulk-edit and remove books — without adding a single new integration.
- **Means:** Client-side selection/sort/filter over the existing library list; removal by moving a book folder into a hidden library trash through the existing service/command layer (KTD1–KTD4).
- **Product authority:** Scoped to existing library data; conversion, viewer/editor, server and device work stay outside the product.
- **Execution profile:** One branch, one commit per unit; release as 0.2.0.
- **Who finishes:** `ce-work` executes; the user merges and tags.

## Product Contract

### Summary

Calibre Lite v0.1.0 can import, search, edit one book and send it to Kindle, but it cannot remove a book, act on several books at once, sort or filter the library, or show a book's files. This plan adds those library-essentials actions.

### Problem Frame

Compared with calibre, v0.1.0 already covers the narrowed identity (import, metadata from files, fetch, Send to Kindle) and intentionally drops conversion, viewer, editor, content server, plugins and news. The remaining gap that hurts daily use is not a calibre power feature — it is basic library hygiene: after a mistake import there is no way to delete; the `series` and `tag` fields exist but almost nothing uses them; the grid only sorts one way and searches two fields; and a book's formats or file path are never shown. calibre's own manual groups these under search & sort, tag browser and editing metadata, and they need no new dependency or network call.

### Key Decisions

- **Removal moves the book folder into a hidden library trash, never a permanent in-app delete.** `<library>/.calibre-lite/trash/<id>-<epoch>/` is recoverable by hand and already invisible to index rebuilds. Governs R1.
- **Bulk edit is limited to series and tag, each keep/set/clear.** Title and author stay single-book edits. Governs R4.
- **Selection is first-class library state.** Cmd/Ctrl+click toggles, Select all picks the visible (filtered) books, Clear/Esc clears; single-book actions require exactly one selected book. Governs R2, R3.
- **Sort and filter run client-side over the loaded book list.** No index schema change and no new queries; everything stays in-memory. Governs R5, R6, R7.
- **Details appear in a side panel for the one selected book.** No second window and no new route. Governs R8, R9.

### Requirements

**Removing books**

- R1. Removing one or more selected books asks for confirmation naming the count and explaining that files move to the library's hidden trash; on confirm the book folders move under `.calibre-lite/trash/` and the entries leave the index. The app never permanently deletes files.

**Selection and bulk edit**

- R2. Cmd/Ctrl+click toggles a book's selection; Select all selects the currently visible books; Clear or Esc clears the selection; the toolbar shows the selected count.
- R3. Library actions follow the selection: Remove and Edit act on all selected books; Open, Fetch metadata and Send to Kindle are enabled only when exactly one book is selected.
- R4. The bulk edit dialog edits series and tag for every selected book, each with Keep, Set a value, or Clear; title and author are not bulk-editable.

**Sort and filter**

- R5. A sort control offers Title, Author, Recently added and Series, with an ascending/descending toggle; the default is Title ascending. Books without a series sort last in both directions.
- R6. Filter chips offer one per format present in the library and one per tag present; chosen chips combine with AND; an All/Clear control resets them; search combines with sort and filter.
- R7. When the filters or search leave no books, the grid area shows "No books match the current filters" with a Clear filters button.

**Book details**

- R8. Selecting one book shows a details panel with title, author, series, tag, added date, each format with file name and size, and the primary file's path, plus the actions Open, Edit, Fetch metadata, Send to Kindle and Remove.
- R9. With nothing selected, the details panel shows a short hint to select a book.

### Key Flows

- F1. Remove books: select one or more → Remove → confirm dialog showing the count and the trash location → books leave the grid and their folders move to `.calibre-lite/trash/`.
- F2. Bulk edit: select several → Edit → choose Keep/Set/Clear for series and tag → Save → every selected book updates in place and the grid reflects the change.
- F3. Narrow then act: type a search and/or pick format/tag chips → Select all → Edit or Remove applies to the visible books only.

### Acceptance Examples

- AE1. Covers R1. **Given** a library with two books, **when** the user removes one and confirms, **then** it disappears from the grid and an index rebuild does not bring it back, while its folder exists under `.calibre-lite/trash/`.
- AE2. Covers R4. **Given** three selected books with different series values, **when** the user sets tag `sci-fi` and chooses Clear for series, **then** all three have the tag and no series, other books are untouched, and the change survives an app restart.
- AE3. Covers R6, R7. **Given** a library with EPUB and PDF books, **when** the user picks the PDF chip and searches `ada`, **then** only PDF books matching "ada" are shown; a search matching nothing shows the empty-filter message and Clear filters restores the list.
- AE4. Covers R3, R8. **Given** two selected books, **when** selection reaches two, **then** Send to Kindle and Open are disabled and the details panel is hidden; with exactly one selected the details panel lists every format and file size and the actions re-enable.

### Scope Boundaries

Outside this product's identity: built-in reader/editor, format conversion, plugin system, news recipes/catalog, content server, device drivers, full-text search, virtual libraries, custom columns, DRM removal.

Deferred for later, revisit on request: emptying the trash from the UI; permanent purge; undo toast for delete; duplicate detection and merge; drag-select marquee; keyboard shortcut map beyond Esc.

### Dependencies / Assumptions

- No new crate dependency is needed: selection, sort and filter are client-side; deletion is a directory move on the same filesystem.
- `MetaPatch` JSON semantics already distinguish "absent" (keep) from `null` (clear), so bulk edit can send the same patch shape as single-book edit.

### Sources / Research

calibre manual sections observed (manual.calibre-ebook.com) and how they map here:

- Covered by Calibre Lite v0.1.0: add books, metadata from files, fetch metadata, email/Send to Kindle, cover grid (basic), search by title/author, opening a book in an external reader.
- This plan (library hygiene): search & sort, tag browser (minimal filter chips), editing metadata (bulk), book details, removing books, tag/series use.
- Candidate follow-ups, in suggested order, none in this plan:
  - **Metadata fetch upgrades** — download the cover from Open Library/Google Books, expose more fields (year, series, tags) with acceptance, fetch for a selection. Small, high value.
  - **Calibre library import** — read `metadata.opf` + `cover.jpg` from an existing calibre folder to migrate a library (title/author/series/tags/cover). Medium, high adoption value.
  - **Send to Kindle over USB** — detect a mounted Kindle volume and copy a Kindle-native file (AZW3/MOBI/AZW/TXT) into `documents/`; offline and no 25 MB mail cap. Medium, cross-platform mount quirks.
  - **Duplicate detection and merge** — match on normalized key or content hash and merge two entries (formats combined). Small-medium.
  - **Watch folders** — auto-import new files in a chosen folder. Small.
  - **EPUB→AZW3 conversion** — spike only; a real converter is calibre's biggest half and conflicts with the no-conversion rule until a device path needs it.
- Deliberately not planned: content server, news recipes, plugins, viewer, editor, full-text search, virtual libraries, custom columns, catalogs, format comparison, DRM.

## Planning Contract

### Key Technical Decisions

- KTD1. Trash layout: move the book directory to `<library>/.calibre-lite/trash/<id>-<unix_secs>/` with `fs::rename` (same filesystem) and remove the index row in one core call. `rebuild_index` already skips everything under `.calibre-lite` and hidden folders, so trashed books never come back.
- KTD2. Core API additions: `Library::delete_book(&mut self, id) -> Result<()>` and `Library::update_many(&mut self, ids: &[String], patch: MetaPatch) -> Result<Vec<Book>>`. Validate every id exists and is a safe component before touching anything; reject an empty id list.
- KTD3. Service and commands: `Service::delete_books(&self, ids: &[String]) -> Result<Vec<Book>>`, `Service::update_books(&self, ids: &[String], patch: MetaPatch) -> Result<Vec<Book>>`, exposed as async Tauri commands `delete_books` and `update_books` running on `spawn_blocking`, returning the refreshed list like `import_files`.
- KTD4. Front end pure helpers in `src/lib/library.ts`: `sortBooks(books, key, direction)`, `availableFacets(books)` (ordered formats, ordered tags), `applyView(books, {query, formats, tags, sort, direction})`. `App.svelte` holds `selected: Set<string>` and passes `selected` into `BookCard`.
- KTD5. Dialogs: `ConfirmRemoveDialog` (count + trash note + Cancel/Remove) and `BulkEditDialog` (series/tag each with Keep | Set | Clear; Set reveals a text input). Both emit existing `MetaPatch` JSON shapes.
- KTD6. Details panel is derived state: rendered only when `selected.size === 1`; uses the selected `Book` plus its computed primary file path from the existing format order (epub, pdf, docx, txt, first) joined with the library folder the front end already knows (`libraryPath`).

### High-Level Technical Design

```mermaid
graph LR
  UI["App.svelte (selected set, view state)"] --> LIB["src/lib/library.ts (sort, facets, filter)"]
  UI --> GRID["BookCard grid"]
  UI --> PANEL["BookDetails + dialogs"]
  UI -->|invoke| CMD["Tauri commands: delete_books, update_books"]
  CMD --> SVC["Service"]
  SVC --> CORE["Library: delete_book, update_many"]
  CORE --> FS["library/<book>/ and .calibre-lite/trash/"]
  CORE --> IDX["index.sqlite"]
```

### Assumptions

- Trash grows until the user removes it by hand; documenting that is enough for 0.2.0.
- The library is small enough to sort/filter in memory (hundreds to a few thousand books).

## Implementation Units

### U1. Core: delete-to-trash and bulk metadata update

- **Goal:** Deleting a book moves its folder into the library trash and drops its index row; bulk edit applies one patch to many books.
- **Requirements:** R1, R4
- **Files:** `crates/core/src/library.rs`, `crates/core/tests/library_test.rs`
- **Approach:** Per KTD1, KTD2. `delete_book` validates id, looks up the book, creates `.calibre-lite/trash/`, renames the book directory to `<id>-<unix_secs>` (suffix if taken), then `index.delete_book(id)`; a failed rename leaves the index row intact. `update_many` validates the id list, fetches each book, applies patch fields with the same trim/non-empty rules as `update_meta`, writes sidecars, upserts, returns updated books.
- **Test Scenarios:**
  - Delete one of two books: the entry leaves `list_books`, the folder is under `.calibre-lite/trash/`, and `rebuild_index` still returns only the other book.
  - Deleting an unknown id or an unsafe id (`../x`) is an error and leaves the library unchanged.
  - Delete on a book already absent returns an error, not a panic.
  - Bulk update sets a tag on three books and clears series on all three; a fourth book is untouched.
  - Bulk update rejects an empty id list and an unknown id without modifying any book.
- **Verification:** `cargo test -p calibre-lite-core library`
- **Dependencies:** none.

### U2. Service and Tauri commands for delete and bulk edit

- **Goal:** The UI can call `delete_books(ids)` and `update_books(ids, patch)` and receive the refreshed library.
- **Requirements:** R1, R4
- **Files:** `src-tauri/src/service.rs`, `src-tauri/src/lib.rs`, `src-tauri/tests/service_test.rs`, `src/lib/api.ts`
- **Approach:** Per KTD3. Service methods delegate to core inside `with_library`, return `list_books` after mutation; register commands in the invoke handler; add the two typed wrappers to `api.ts`.
- **Test Scenarios:**
  - Service `update_books` on two ids applies the patch and returns the full list with both updated.
  - Service `delete_books` removes the id from the returned list and errors on an unknown id.
  - Deleting every book leaves an empty list and no error.
- **Verification:** `cargo test -p calibre-lite`
- **Dependencies:** U1.

### U3. Selection model and toolbar

- **Goal:** The user can select books, see the count and act on the selection.
- **Requirements:** R2, R3
- **Files:** `src/App.svelte`, `src/lib/components/BookCard.svelte`, `src/lib/components/SelectionToolbar.svelte`, `src/App.test.ts`
- **Approach:** Per KTD4. `BookCard` gains `selected` and an `onselect(book, event)` handler; plain click selects a single book; Cmd/Ctrl+click toggles; Esc clears; Select all selects the currently visible (filtered) ids. Toolbar appears when the set is non-empty, shows "N selected", and wires Edit and Remove; single-book actions on cards are disabled when `selected.size > 1`. After deletion or filtering that hides selected books, prune ids no longer present.
- **Test Scenarios:**
  - Clicking a card selects it; Cmd/Ctrl+click on a second selects both; Cmd/Ctrl+click again deselects one; toolbar count matches.
  - Select all selects only filtered-visible books when a search is active; Clear empties the selection; Esc clears.
  - With two selected, the per-card Send to Kindle button is disabled; with one selected it is enabled.
  - Deleting a selected book removes its id from the selection.
- **Verification:** `npm run test`
- **Dependencies:** U2.

### U4. Remove flow with confirmation

- **Goal:** Removing books is explicit, confirmable and lands in the trash.
- **Requirements:** R1
- **Files:** `src/lib/components/ConfirmRemoveDialog.svelte`, `src/lib/components/ConfirmRemoveDialog.test.ts`, `src/App.svelte`, `src/lib/api.ts`
- **Approach:** Per KTD5. Dialog shows "Remove N book(s)?" and "Their files move to .calibre-lite/trash in your library folder." Cancel closes without calling the API; Remove calls `api.deleteBooks(ids)`, replaces the list, prunes selection, shows a notice naming the trash location. Errors keep the selection and show the error banner.
- **Test Scenarios:**
  - Confirming calls `delete_books` with all selected ids and updates the grid.
  - Cancel calls nothing and keeps the selection.
  - An API failure shows the error and keeps the selection.
  - Dialog text states the trash location and the count.
- **Verification:** `npm run test`
- **Dependencies:** U3.

### U5. Bulk edit dialog

- **Goal:** Series and tag can be kept, set or cleared across a multi-book selection.
- **Requirements:** R4
- **Files:** `src/lib/components/BulkEditDialog.svelte`, `src/lib/components/BulkEditDialog.test.ts`, `src/App.svelte`, `src/App.test.ts`
- **Approach:** Per KTD5. Each field has a select: Keep (default) / Set / Clear; Set shows a text input. Save builds a `MetaPatch` containing only non-Keep fields (`{tag: "sci-fi", series: null}`) and calls `api.updateBooks(ids, patch)`; the returned list replaces `books`; the dialog closes; selection can stay. Validation: Set with an empty input is treated as Clear.
- **Test Scenarios:**
  - With both fields left on Keep, Save is disabled and nothing is called.
  - Set tag + Clear series sends `{ "tag": "x", "series": null }` to `update_books`.
  - Single-book selection opens a dialog that edits only series/tag (title/author remain in the single-book Edit dialog).
  - Error from the API shows the message and keeps the dialog open.
- **Verification:** `npm run test`
- **Dependencies:** U2, U3.

### U6. Sort and filter controls

- **Goal:** The library can be sorted by title/author/recently added/series and filtered by format and tag.
- **Requirements:** R5, R6, R7
- **Files:** `src/lib/library.ts`, `src/lib/library.test.ts`, `src/lib/components/SortFilterBar.svelte`, `src/lib/components/SortFilterBar.test.ts`, `src/App.svelte`
- **Approach:** Per KTD4. `sortBooks` compares lowercase strings; "Recently added" uses `added_at` descending default; series comparator places `None` last in both directions. `availableFacets` returns unique formats (fixed order epub, pdf, docx, txt, then others alphabetically) and unique tags sorted. `applyView` filters by query (existing normalize), then formats AND (book has any chosen? define: chosen formats = book has at least one of the chosen formats — or all chosen? simpler: book must have a format in the selected set), tags (book's tag in selected set), then sorts. Empty-result message with Clear filters button rendered in `App.svelte`.
- **Test Scenarios:**
  - Sorting by series puts books with no series last for both asc and desc; Author ascending is case-insensitive.
  - Recently added orders by `added_at` with the newest first by default.
  - Format chip PDF shows only books that have a PDF format; tag chip sci-fi shows only tagged books; both combine with AND.
  - Search + chip + sort compose; clearing chips restores every book.
  - Empty result renders the message and Clear filters restores the grid.
- **Verification:** `npm run test`
- **Dependencies:** U3.

### U7. Book details panel

- **Goal:** Selecting one book shows its metadata, files and actions.
- **Requirements:** R8, R9
- **Files:** `src/lib/components/BookDetails.svelte`, `src/lib/components/BookDetails.test.ts`, `src/App.svelte`
- **Approach:** Per KTD6. Panel lists fields (showing "—" for empty series/tag), each format with `filename` and human-readable size (`9.1 MB` style), the added date (date part), and the primary file path (`libraryPath` + book id + filename in epub/pdf/docx/txt/first order). Buttons call the existing handlers for open/edit/fetch/send; Remove opens the confirm dialog with that book. Hidden when 0 or 2+ selected (shows "Select a book to see its details" hint at 0).
- **Test Scenarios:**
  - A book with EPUB + PDF lists both formats with sizes and shows the path ending in the EPUB filename.
  - Empty series/tag render as an em dash.
  - Clicking Open calls `open_book` with the book id; Send calls the existing send path.
  - With no selection the hint renders; with two selected the panel is hidden.
- **Verification:** `npm run test`
- **Dependencies:** U3.

### U8. Version 0.2.0, docs and release

- **Goal:** Ship the feature set as 0.2.0 with updated docs and a GitHub release.
- **Requirements:** R1–R9 (release packaging)
- **Files:** `Cargo.toml`, `src-tauri/tauri.conf.json`, `package.json`, `CHANGELOG.md`, `README.md`
- **Approach:** Bump version to 0.2.0 in the three manifests; CHANGELOG entry; README feature list, smoke checklist steps for select/sort/filter/remove/bulk-edit/details and the trash location in Known limits. Merge to `main`, tag `v0.2.0`, release with Linux `.deb`/`.rpm` built locally and CI green.
- **Test Scenarios:**
  - `cargo test --workspace`, `npm test`, `npm run build`, `cargo clippy -D warnings`, `cargo fmt --check` all pass at the bumped version.
  - `npm run tauri build --bundles deb,rpm` produces installers under 25 MB per the size gate.
- **Verification:** Full local gates + CI run on the merge commit; release assets attached.
- **Dependencies:** U1–U7.

## Verification Contract

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- `npm test`, `npm run build`.
- Manual smoke (README checklist additions): select two books → Send disabled; remove one → trash folder contains it; bulk set tag / clear series → persists after restart; sort by Series puts series-less last; filter PDF chip + search; details panel shows path.
- All tests stay offline; no new network or credential surface.

## Definition of Done

- R1–R9 are true; AE1–AE4 pass as automated tests plus the manual smoke steps.
- New tests exist for each unit's scenarios; existing 63 Rust + 37 Vitest tests still pass.
- No abandoned code or unused dependencies; trash behaviour documented in README.
- 0.2.0 tagged and released; CI green on `main`.
