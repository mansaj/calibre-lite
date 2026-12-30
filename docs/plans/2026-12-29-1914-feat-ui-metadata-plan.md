---
title: Studio UI and Metadata Workspace - Plan
type: feat
date: 2026-12-29
topic: ui-metadata-studio
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-plan-bootstrap
execution: code
---

# Studio UI and Metadata Workspace - Plan

## Goal Capsule

- **Objective:** v0.4.0 makes Calibre Lite look and feel like a deliberate desktop tool, and makes metadata work the way calibre users expect: a real edit workspace, per-field opt-in suggestions from the sources, and more of the fields readers actually care about.
- **Means:** A token-based visual system (ui-ux-pro-max: Swiss/Minimal + warm editorial palette) applied to a restructured app shell; a new `MetadataDialog` that owns both editing and suggestions; an extended `BookMeta` (tags[], series index, year, publisher, language, ISBN) with sidecar migration; a bulk review queue for multi-book fetch.
- **Product authority:** Presentation and metadata only; no viewer/editor, conversion changes, server, or new sources.
- **Execution profile:** One branch, one commit per unit; release as 0.4.0 with all platform assets.
- **Who finishes:** `ce-work` executes; the user merges and tags.

## Product Contract

### Summary

The current app is functional but visually flat and structurally cramped: five identical text buttons in the header, three stacked toolbars above the grid, a permanently reserved 300px details column, text-only dialogs without focus/Escape handling, and metadata editing limited to four fields with all-or-nothing fetch. This plan rebuilds the visual layer and the metadata flow together.

### Problem Frame

UI/UX audit against `ui-ux-pro-max` (design-system run for "desktop utility productivity app file library management", Minimalism & Swiss Style, density 6, variance 3, motion 2) plus a read of `src/App.svelte`, `src/style.css`, and every `src/lib/components/*.svelte`:

1. Header is a dump of equal-weight text buttons — "Calibre Lite", search, Import books, Import folder, Find duplicates, Settings (`App.svelte:541-552`); no primary action, no grouping, no icons (pre-delivery rule: SVG icons, one primary CTA per screen).
2. Three stacked control rows before content: `SelectionToolbar` (always shows "Select all"), `SortFilterBar` (native select + unlabeled chips row), then the grid on top of a permanent details column that shows a hint when nothing is selected (`App.svelte:582-630`).
3. Visual system is six raw CSS variables (`style.css:1-16`: purple accent `#5954a8`, `#16141f` dark), 0.35–1.25rem ad-hoc spacing, `system-ui` only, no type scale, no elevation tokens, no transitions, no `focus-visible` ring anywhere, danger color hardcoded (`#b3261e`).
4. Dialogs are hand-rolled `<div class="overlay" role="dialog">` everywhere (EditDialog, FetchDialog, BulkEditDialog, ConfirmRemoveDialog, SettingsSheet, DuplicatesDialog, KindleSettingsSheet, CalibreImportDialog): no `aria-modal`, no focus move/trap, no focus return, Escape only clears selection and is explicitly ignored while a dialog is open (`App.svelte:306-313`), errors are raw `String(e)`.
5. Cards put three text buttons inside every card (`BookCard.svelte:66-75`), fixed 200px cover band, 1-line title truncation, tiny 0.75rem badges, no hover state, selection is a 2px outline only.
6. Notices/errors are undismissable top banners that shift layout; no success toast, no auto-dismiss timing, no persistent-error convention.
7. First-run setup, empty state and settings are plain dashed boxes with inconsistent copy ("Import books" vs "Import folder" vs "Send via USB"); settings live in two separate sheets (KindleSettingsSheet and SettingsSheet) with different styles.
8. Keyboard surface is only Esc/Enter: no `/` search focus, no Cmd/Ctrl+A visible-select, no edit shortcut, no shortcut for add/fetch; no skip link, no focus-on-route; selected cards use `role="option"` inside `role="listbox"` but have no `aria-activedescendant` management.
9. Metadata is the weakest flow: `EditDialog` edits only title/author/series/single tag (`EditDialog.svelte`); there is one `tag` string, no series index, year, publisher, language or ISBN; `FetchDialog` applies candidate title+author as a single block plus one cover checkbox; there is no current-vs-suggested view, no per-field choice, no review of saved edits, no bulk fetch, and the auto-fetch rule only knows "Unknown author".

### Key Decisions

- **Design system:** Swiss/Minimal with a warm editorial identity from `ui-ux-pro-max` — paper background `#F5F5F0`, surface `#FFFFFF`, ink `#0F172A`, muted `#475569`, border `#E3E1D9`, primary/teal `#0E7490` (on-primary `#FFFFFF`), accent/amber `#B45309` for highlights, danger `#DC2626`; dark: bg `#14161B`, surface `#1C2026`, ink `#F3F1EB`, muted `#A8A29E`, border `#2E333B`, primary `#2DD4BF` with on-primary `#042F2E`. Headings in bundled **Lora**, UI/body in bundled **Raleway** (`font-display: swap`; latin subset woff2, ~120 KB total). No external CDN. Governs R1.
- **One dialog primitive.** Every modal uses a shared `Dialog.svelte` with focus move/trap, Escape close, focus return, `aria-modal`, labelled heading, and consistent footer actions. Governs R2, R6.
- **One toolbar that changes with context.** When nothing is selected the row shows Sort + Filters + result count; when books are selected the same row becomes the selection bar ("N selected · Edit metadata · Fetch metadata · Remove · Clear"). The permanent details column goes away; the details drawer appears only when exactly one book is selected and closes with a button/Esc. Governs R2, R4, R5.
- **Icons and touch feedback over text blocks.** `lucide-svelte` (tree-shaken) for header actions, card quick actions, drawer actions; icon-only buttons get `aria-label`; hover/active/focus states use tokens with 120–180 ms transitions and reduced-motion respect. Governs R3, R6.
- **Metadata model extends in place.** `BookMeta` gains `tags: Vec<String>`, `series_index: Option<f32>`, `year: Option<i32>`, `publisher`, `language`, `isbn`; the legacy `tag` field is read for migration and never written again; the SQLite index is declared a cache (drop/recreate on schema mismatch); sidecars stay authoritative. Governs R9.
- **Per-field opt-in suggestions.** The Metadata workspace shows one row per field: checkbox, field name, current value, suggested value. Default: checked only where the field is empty and the candidate has a value; never pre-checked over an existing value. Cover is its own row with thumbnail + checkbox. Applying sends one patch with only checked fields. Governs R10–R12.
- **Bulk fetch is a review queue, not bulk overwrite.** With 2+ books selected, Fetch metadata walks the selection one book at a time in the same workspace ("Book 3 of 12"), offering the same per-field checkboxes plus "Apply & next" and "Skip". Governs R13.
- **Auto-fetch fills empty fields only.** Existing metadata is never overwritten. Governs R14.

### Requirements

**Visual system and shell**

- R1. `style.css` is rebuilt on named tokens (`--bg`, `--surface`, `--ink`, `--ink-muted`, `--border`, `--primary`, `--on-primary`, `--accent`, `--danger`, `--success`, `--radius-*`, `--space-1..8`, `--shadow-*`, `--duration`, `--ease`), with light/dark pairs, verified 4.5:1 text contrast in both themes, bundled Lora/Raleway `@font-face`, a 6-step type scale, and `prefers-reduced-motion` handling.
- R2. App shell: one 56px app bar (display-serif wordmark, search field with `/` hint, primary **Add books** split button — Files…, Folder…, From Calibre… — and an overflow menu with Find duplicates and Settings), then a single contextual toolbar row, then the grid. The grid stays within a centered max width (1280px) with 24px gutters; layout works from 900×600 (min window) to ultrawide.
- R3. Book cards: 2:3 cover frame with reserved aspect (no layout shift), placeholder with initials on a tinted surface, hover/focus reveals up to three icon quick actions (Edit, Fetch metadata, Send to Kindle) plus a checkbox; title clamps to two lines with `title` tooltip, author one line, badges for formats and series; selected state shows a check badge and accent ring; card is keyboard-focusable with Space toggling selection and Enter opening.
- R4. Contextual toolbar: empty selection → Sort select, Format/Tag filter chips (chips wrap, "+n" overflow disclosure), result count ("128 books"); selection active → context bar with "N selected", Edit metadata, Fetch metadata (enabled ≥1), Send to Kindle (enabled only =1), Remove, Clear. Esc clears selection or closes the open dialog/sheet first.
- R5. Details drawer: 320px right-side panel that overlays under 1100px width; shows enlarged cover, title, author, metadata rows (series + index, tags as chips, year, publisher, language, ISBN), formats list with sizes, and grouped actions (Open, Edit metadata, Fetch metadata; Send to Kindle, Send via USB, Convert for Kindle; Remove in a danger group). Close button and Escape close it; it never reserves space when empty.
- R6. Dialog/toast/error system: `Dialog.svelte` used by every modal (Edit/Bulk/Remove/Fetch/Settings/Calibre import/Duplicates); success notices are aria-live toasts that auto-dismiss after 4 s and can be dismissed; errors are persistent dismissible alerts (`role="alert"`) with cause + next step; no raw error enum dumps in the UI.
- R7. First-run and empty states: setup screen with product intro and two large path cards (Import from Calibre, Start a new library) using icons and short copy; empty library state with primary/secondary actions and shortcut hints; loading uses skeleton cards instead of a bare text line.
- R8. Keyboard and accessibility: `/` focuses search, Esc closes dialog/clears selection, Cmd/Ctrl+A selects visible books, Cmd/Ctrl+E opens metadata for the single selected book, Delete/Backspace (with selection focus) opens remove confirmation, Cmd/Ctrl+O opens Add books, `?` opens a shortcut cheat-sheet dialog; visible 2px focus ring on every control; skip link to the grid; dialogs and toasts per R6; all icon buttons have accessible names; selected-state also conveyed by an icon, not colour alone.

**Metadata model and flow**

- R9. Model: `BookMeta` = title, author, series, series_index (`Option<f32>`), tags (`Vec<String>`), year (`Option<i32>`), publisher, language, isbn, cover. Legacy sidecars with `tag` load as a one-element `tags` list; legacy `tag` is not written back. Index schema change is handled by recreating the cache from sidecars/files (`Index::rebuild` on mismatch). `MetaPatch` gains `series_index` (double option), `tags: Option<Vec<String>>`, `year: Option<Option<i32>>`, `publisher`, `language`, `isbn` (double options) — clearing a text field uses null, unchanged uses absent. Extraction (EPUB OPF, DOCX core.xml, PDF Info, calibre metadata.opf) fills all available new fields; calibre import keeps all `dc:subject` as tags, series index, publisher, language, date→year, ISBN identifier.
- R10. Metadata workspace — editing: a single `MetadataDialog` (860px) with a two-pane body: left cover (preview, "Fetch cover"/Replace cover state, current filename), right field form grouped in sections — Identity (Title, Author), Series (Series, Series index), Discovery (Tags chip editor with add/remove, Year, Publisher, Language, ISBN). Visible labels, inline validation on blur, Save disabled only while saving, Cancel with unsaved-changes guard, errors keep entered values and focus an error summary; Save sends one patch with changed fields only.
- R11. Metadata workspace — suggestions: inside the same dialog, a "Fetch metadata" action loads candidates; each candidate renders as a selectable source tab (Open Library / Google Books, year, cover thumbnail) and a comparison table: checkbox | field | current | suggested. Only fields with a suggested value appear. Default checks: checked where the current value is empty, unchecked where a value exists; "Select all"/"Clear" per table; the cover row carries its own checkbox and thumbnail. "Apply selected (N fields)" applies only the checked fields and the cover when checked. Fetch errors show inline with Retry; cover download failures still apply the checked text fields and say "cover skipped".
- R12. Bulk fetch review: with multiple books selected, "Fetch metadata" opens the same workspace in queue mode: header "Metadata review · 3 of 12", current book title, per-field suggestions, buttons "Apply & next", "Skip", "Stop"; progress dot per book; failures stay in the queue with a Retry.
- R13. Fetch candidate payload: `Candidate` gains `tags: Vec<String>`, `publisher: Option<String>`, `language: Option<String>`, `isbn: Option<String>` (plus existing title/author/year/cover URL/preview) parsed from Open Library (`subject`, `publisher`, `language`, `isbn`) and Google Books (`categories`, `publisher`, `language`, `industryIdentifiers`), deduped and capped (5 tags, first ISBN-13 else ISBN-10).
- R14. Auto-fetch on import: uses the same per-field rule (empty fields only), never overwrites existing values, still driven by the Settings toggle (off by default) and limited to books with author "Unknown author" or missing title from file name.

### Key Flows

- F1. Quick metadata edit: double-click card → MetadataDialog opens with fields focused on Title → edit title + add tag chip → Save → dialog closes, card updates, toast "Saved".
- F2. Per-field fetch: select a book → Fetch metadata → candidate table shows Author differs and Publisher empty → only Publisher is pre-checked; user ticks Author, leaves Title unchecked → Apply selected → title unchanged, author + publisher + checked cover applied.
- F3. Bulk fetch: select 5 books → Fetch metadata → review book 1 of 5 → Apply & next → book 2 has no candidates → "No suggestions found" + Skip → … → finish summary toast "Applied to 4 books, skipped 1".
- F4. Selection actions: click card → context bar shows 1 selected, drawer opens; Cmd/Ctrl-click second → bar shows 2 selected, drawer closes, Send to Kindle disabled; Remove → Dialog confirm → books go to trash, toast with undo hint.
- F5. Keyboard: `/` search, type "dune", Cmd/Ctrl+A selects all visible, Esc clears, Cmd/Ctrl+O opens Add books.

### Acceptance Examples

- AE1 (R1, R2, R3). Fresh app: 56px app bar with wordmark, search, **Add books** split button and overflow; empty state shows skeleton→content without layout shift; covers hold a 2:3 frame; buttons have visible focus rings; light and dark tokens both pass 4.5:1 on inspected text.
- AE2 (R4, R5). Selecting one book shows the details drawer (covers, metadata rows, grouped actions) and the context bar; selecting two hides the drawer and disables Send to Kindle; Esc closes the drawer, then clears selection.
- AE3 (R6, R8). Opening any dialog moves focus inside; Tab stays inside; Escape closes and returns focus to the opener; a failed save stays open with the typed values and an error summary; toasts dismiss after ~4 s while an error banner stays until dismissed.
- AE4 (R9). A v0.3.3 library with `tag: "Fiction"` opens with `tags: ["Fiction"]`; index rebuild succeeds after schema bump; saving a book clears `series_index` with null while an untouched publisher stays.
- AE5 (R10, R11). Suggestion table shows only changed/empty fields; default checks only empty ones; unchecking all text but checking cover applies only the cover; cover failure applies checked text and reports skipped.
- AE6 (R12, R14). Bulk queue walks the selection with Apply & next/Skip; auto-fetch on import fills only empty year/publisher/tags from the top candidate and leaves a user-edited title untouched.

### Scope Boundaries

Outside this product's identity: multi-author arrays, custom columns, ratings, comments/synopsis editing, collections/shelves, viewer/editor, conversion changes, content server, plugins.

Deferred for later (candidates after 0.4): grid virtualization for 2k+ books, cover thumbnails instead of full-size data URLs, trash manager UI, cover-from-file upload, saved searches, export/catalog, reading queue, library health report, multi-author support, per-field source priority.

### Dependencies / Assumptions

- New npm dependency: `lucide-svelte` (icons) — tree-shaken, no runtime network.
- Two bundled WOFF2 fonts (Lora 600/700, Raleway 400/500/600, latin subsets) added under `src/assets/fonts/`; total < 200 KB, keeps installers under the 25 MB gate.
- The SQLite index is a cache: on book-column mismatch it is dropped and rebuilt from sidecars. Existing sidecars remain readable.
- Open Library and Google Books provide the new fields in their current search/volumes response shapes; fixtures record real samples.

### Sources / Research

`ui-ux-pro-max` runs (v2.15.0):
- Design system: **Minimalism & Swiss Style** (light+dark), calm editorial palette (paper `#F5F5F0`, surface `#FFFFFF`, ink `#0F172A`, muted `#475569`, teal primary, amber accent), **Lora + Raleway** typography, subtle 200–250 ms motion. Landing-page pattern output from the tool was discarded (not applicable to a desktop tool); the style/color/typography/motion rules were kept.
- UX rules applied: `form-labels`, `keep-input-on-error`, `error-summary`/`focus-management`, `modal dialog focus` (trap + Esc + return), `focus-states`, `empty-states`, `confirmation messages`, `toast-dismiss` (3–5 s) vs `persistent-errors`, `loading indicators` (skeleton for >1 s), `dialog-focus`, `overflow-menu`, `nav-label-icon`, `heading-line-balance`, `chip-collection-reflow`, `content-jumping`.
- Pre-delivery checklist (pro-rules + quick-reference §1–§3) used for R1–R8.

Ranked enhancements considered beyond this plan: (1) cover thumbnails/asset URLs for large libraries (perf), (2) multi-author + author sort name, (3) collections/shelves, (4) cover-from-file + cover picker, (5) grid virtualization, (6) trash manager with restore, (7) saved searches, (8) export/catalog and library stats, (9) series auto-numbering, (10) per-source field priority for auto-fetch.

## Planning Contract

### Key Technical Decisions

- KTD1. Tokens live in `:root` and `@media (prefers-color-scheme: dark)` in `src/style.css`; component styles reference tokens only. Fonts self-hosted via `@font-face` in `src/assets/fonts/` referenced from CSS; `font-display: swap`.
- KTD2. `Dialog.svelte` renders a portal-less overlay with `role="dialog" aria-modal="true" aria-labelledby`, captures previously focused element, focuses first focusable (or `[data-autofocus]`) on mount, traps Tab/Shift+Tab, closes on Escape (unless `dismissible={false}` while a destructive action is in flight), and restores focus on destroy. All existing dialogs are refactored onto it.
- KTD3. `toast.ts` store + `ToastHost.svelte`: `pushToast({kind, message})`; success/info auto-dismiss 4 s, copy button; `pushError` stays until dismissed; rendered `aria-live="polite"` (toasts) / `role="alert"` (errors) at the app root.
- KTD4. App shell state: `selected` Set and `drawerOpen` derived (`selected.size === 1 && !dialogOpen`); `ContextBar.svelte` replaces `SelectionToolbar` + `SortFilterBar`'s selection branch; sort/filter chips get accessible `aria-pressed` and an overflow "+n" disclosure.
- KTD5. `BookMeta` adds the fields above; custom `#[serde(default)]` + alias `tag` handling in a `deserialize` helper (or a `LegacyTag` field on `Sidecar` that `load` folds into `tags`), and `write_sidecar` omits `tag`. `MetaPatch` keeps `double_option` helpers for every nullable field; `tags: Option<Vec<String>>` replaces the list when present (trimmed, deduped, empty strings dropped; empty vec clears).
- KTD6. `Index::open` checks `PRAGMA table_info(books)` for the new columns; on mismatch it drops `formats` and `books` and recreates them, then `Library::open` treats an empty index over a non-empty root as needing `rebuild_index` (already the `set_library` path; `Service::open` also triggers a rebuild when the index version differs).
- KTD7. Metadata extraction/parsing: add `publisher`, `language`, `year`, `isbn`, `tags` to `metadata.rs` OPF/DOCX/PDF readers and `calibre.rs` OPF parse; helpers live in `metadata.rs` so calibre import reuses them.
- KTD8. `metadata_fetch.rs`: `Candidate` extended; parsers take up to 5 subjects/tags, first publisher, first language, ISBN-13 else ISBN-10; preview/cover logic unchanged.
- KTD9. `MetadataDialog.svelte` owns both modes: `edit` (form) and `suggest` (comparison table + cover row) plus optional `queue` props (`index`, `total`, `onapplynext`, `onskip`). Applying a suggestion builds a `MetaPatch` with only checked fields; cover goes through `apply_candidate(id, candidate, replace_cover)` only when the cover row is checked, otherwise plain `update_book`.
- KTD10. Keyboard shortcuts live in one table in `App.svelte` (`onKeydown`), ignore events while typing in inputs except Escape, and feed the `?` cheat-sheet dialog.

### High-Level Technical Design

```mermaid
graph TD
  SHELL["App shell: AppBar + ContextBar + Grid"] --> DIALOG["Dialog.svelte (focus trap, Esc, return focus)"]
  SHELL --> DRAWER["DetailsDrawer"]
  SHELL --> TOAST["ToastHost (aria-live)"]
  SHELL --> META["MetadataDialog"]
  META --> EDIT["Edit mode: fields form -> update_book"]
  META --> SUG["Suggest mode: per-field table + cover row -> apply_candidate / update_book"]
  META --> QUEUE["Queue mode: selection walk"]
  SUG --> API["api.applyCandidate / updateBook"]
  API --> SERVICE["Service"] --> LIB["Library (BookMeta extended)"]
  LIB --> FS["metadata.json sidecar (tags[], year, publisher, language, isbn, series_index)"]
  LIB --> IDX["index.sqlite (cache, schema-checked)"]
  FETCH["metadata_fetch (Candidate extended)"] --> SUG
```

### Assumptions

- Existing tests that target old component names (EditDialog, FetchDialog, SelectionToolbar, SortFilterBar, details-hint, banner text) will be updated with the new components; behaviour commitments are kept where still applicable.
- A 860px-wide dialog fits the 900×600 minimum window with margins.

## Implementation Units

### U1. Design tokens, fonts, base styles

- **Goal:** Every colour, space, radius, shadow, and motion value comes from tokens in both themes; bundled fonts load.
- **Requirements:** R1
- **Files:** `src/style.css`, `src/assets/fonts/*.woff2`, `src-tauri/tauri.conf.json` (nothing for assets; Vite bundles fonts), `src/lib/tokens.md` (short reference)
- **Approach:** Per KTD1. Rewrite `style.css` top section as tokens (light + dark), add type scale, spacing scale 4/8, radii, shadows, focus ring, transitions, prefers-reduced-motion, and base element styles (button, input, select, chip, headings). Remove hard-coded colours in component styles as they are touched by later units.
- **Test Scenarios:** Token snapshot test in Vitest asserting `--bg`/`--ink`/`--primary` light values and dark override presence in the CSS text; `npm run build` includes font assets.
- **Verification:** `npm run build`, visual spot check light/dark.
- **Dependencies:** none.

### U2. Dialog, Toast, Icon primitives

- **Goal:** Shared accessible dialog, toast/alert system, and icon component.
- **Requirements:** R6, R8
- **Files:** `src/lib/components/Dialog.svelte`, `Dialog.test.ts`, `src/lib/toast.ts`, `src/lib/components/ToastHost.svelte`, `ToastHost.test.ts`, `src/lib/components/Icon.svelte`, `src/lib/icons.ts`
- **Approach:** Per KTD2, KTD3. `Icon` wraps `lucide-svelte` icons used (`Library`, `Search`, `Plus`, `Settings`, `Copy`, `X`, `Trash2`, `Pencil`, `CloudDownload`, `Send`, `Usb`, `FileConversion`, `Check`, `ChevronDown`, `Filter`, `ArrowUpDown`, `BookOpen`). Dialog props: `title`, `size`, `dismissible`, `onclose`, snippet children/footer. Toast host mounted once in App.
- **Test Scenarios:** Dialog moves focus to first focusable, keeps Tab inside, Escape calls onclose, restores focus to opener after destroy; `dismissible=false` blocks Escape. Toast auto-dismisses success after fake timers 4 s; error persists until dismiss button.
- **Verification:** `npm run test`
- **Dependencies:** U1.

### U3. App shell and contextual toolbar

- **Goal:** App bar with Add books split button + overflow, single contextual toolbar, responsive layout.
- **Requirements:** R2, R4
- **Files:** `src/App.svelte`, `src/lib/components/AppBar.svelte`, `ContextBar.svelte`, `AddBooksMenu.svelte`, `src/lib/components/ContextBar.test.ts`, `src/App.test.ts`
- **Approach:** Per KTD4. AppBar holds wordmark, SearchBar (`/` hint badge), Add books split button (Files…, Folder…, From Calibre…) and overflow menu (Find duplicates, Settings). ContextBar replaces SelectionToolbar + SortFilterBar: if selection>0 show "N selected" + actions; else Sort select + chips + count. Header import buttons and old sort/filter bar removed. `AddBooksMenu` closes on outside click/Escape.
- **Test Scenarios:** Add books menu opens and calls pickFiles/pickDirectory/calibre flow; overflow opens Settings and Find duplicates. Empty selection shows sort + format/tag chips + "N books"; selecting two switches the same bar to "2 selected" with Edit/Fetch/Remove/Clear and Send enabled only for one. Esc clears selection.
- **Verification:** `npm run test`
- **Dependencies:** U1, U2.

### U4. Book grid, cards, and selection visuals

- **Goal:** Cards that carry the library and stay out of the way until hovered or selected.
- **Requirements:** R3, R8
- **Files:** `src/lib/components/BookCard.svelte`, `BookCard.test.ts`, `src/lib/components/BookGrid.svelte`, `BookGrid.test.ts`, `src/App.svelte`
- **Approach:** 2:3 cover frame (`aspect-ratio: 2/3`), tinted placeholder with initials, image `loading="lazy"`, hover/focus quick-action icon row (Edit, Fetch, Send) + selection checkbox; selected check badge + ring. Keyboard: Space toggles selection (only when focus is on the card), Enter opens. Skeleton cards component for loading. `BookGrid` maps cards and renders skeleton grid while loading.
- **Test Scenarios:** Card shows 2-line clamp markup, checkbox toggles selection without opening; icon buttons have aria-labels and stopPropagation; Enter on focused card opens book; selected card has aria-selected and check badge; grid renders 6 skeletons when loading.
- **Verification:** `npm run test`
- **Dependencies:** U1, U2, U3.

### U5. Details drawer and selection actions

- **Goal:** Contextual right drawer and grouped actions replacing the permanent column.
- **Requirements:** R5
- **Files:** `src/lib/components/DetailsDrawer.svelte`, `DetailsDrawer.test.ts`, `src/App.svelte`
- **Approach:** Per KTD4. Render only when `selectedBooks.length === 1`; props book, libraryPath, callbacks. Sections: cover, title/author, metadata dl (series + series index, tags chips, year, publisher, language, ISBN, added date), formats list, action groups with icons (Open, Edit metadata, Fetch metadata | Send to Kindle, Send via USB, Convert for Kindle | Remove danger). Close button calls clearSelection.
- **Test Scenarios:** Selecting one shows drawer with metadata rows and all actions enabled per format; two selected hides drawer; close button clears selection; no metadata values render "—"; tags render as chips.
- **Verification:** `npm run test`
- **Dependencies:** U3, U4, U9 (fields) — may land before U9 with existing fields and extend after.

### U6. Dialog refactors and Settings consolidation

- **Goal:** Every modal uses Dialog; settings live in one sheet; notices become toasts/alerts.
- **Requirements:** R6, R7
- **Files:** `EditDialog` (removed into MetadataDialog later), `BulkEditDialog.svelte`, `ConfirmRemoveDialog.svelte`, `SettingsSheet.svelte`, `KindleSettingsSheet.svelte`, `DuplicatesDialog.svelte`, `CalibreImportDialog.svelte`, `src/App.svelte`, tests
- **Approach:** Wrap each in `Dialog`; consolidate auto-fetch, watch folder and Kindle settings into `SettingsSheet` with sections (General, Kindle) or tabs; keep `KindleSettingsSheet` as the embedded section; `App` replaces `error`/`notice` banners with toast/error APIs, extracting a `describeError(e)` helper mapping common CoreError strings to plain language.
- **Test Scenarios:** Bulk edit, remove confirm, duplicates, calibre import dialogs still pass their existing behavioural tests via Dialog; Settings shows General + Kindle sections and saves both; a failed action produces a dismissible alert and keeps the dialog open; success shows a toast.
- **Verification:** `npm run test`
- **Dependencies:** U2.

### U7. First-run, empty states, loading

- **Goal:** Intentional first contact.
- **Requirements:** R7
- **Files:** `src/App.svelte` (setup section), `EmptyState.svelte`, `BookGrid` skeletons, tests
- **Approach:** Setup screen: wordmark + one-line pitch, two path cards with icons (Import from Calibre — "Bring your calibre library over"; Start a new library — "Pick a folder for a fresh library"), foot hint. Empty state: icon, heading, copy, primary Import books + secondary Import folder, shortcut hint. Loading renders AppBar + skeleton grid.
- **Test Scenarios:** Setup renders both cards and each starts its flow; empty state actions call pickers; loading shows skeletons and no "Opening your library…" paragraph.
- **Verification:** `npm run test`
- **Dependencies:** U3, U4.

### U8. Keyboard shortcuts and a11y pass

- **Goal:** Shortcut table, focus management, cheat sheet.
- **Requirements:** R8
- **Files:** `src/App.svelte`, `src/lib/shortcuts.ts`, `ShortcutSheet.svelte`, `App.test.ts`
- **Approach:** Per KTD10. Handler ignores shortcuts while target is input/textarea/select except Escape; `/` focuses search; Esc closes topmost dialog/drawer then clears selection; Cmd/Ctrl+A select visible; Cmd/Ctrl+E open metadata when one selected; Cmd/Ctrl+O import files; `?` cheat sheet. Skip link "Skip to library".
- **Test Scenarios:** `/` focuses search; Cmd/Ctrl+A with a filter selects only visible; Cmd/Ctrl+E with two selected does nothing; Esc closes open Dialog first and does not clear selection; `?` opens sheet listing shortcuts.
- **Verification:** `npm run test`
- **Dependencies:** U2, U3, U4, U5.

### U9. Metadata model, migration, patch, extraction

- **Goal:** Extended `BookMeta` with safe migration and all readers filling the new fields.
- **Requirements:** R9, R13
- **Files:** `crates/core/src/types.rs`, `crates/core/src/library.rs`, `crates/core/src/index.rs`, `crates/core/src/metadata.rs`, `crates/core/src/calibre.rs`, `crates/core/src/metadata_fetch.rs`, tests
- **Approach:** Per KTD5–KTD8. Add fields; sidecar legacy `tag` folded into `tags` on read; `MetaPatch` new fields with double options; `tags` trimmed/deduped; index schema check and rebuild; EPUB/DOCX/PDF/calibre OPF extraction extended; Candidate extended; `find_duplicates`/`book_key` unchanged (title+author). Update `library_test`/`features_test`/`service_test` fixtures that assert old shapes.
- **Test Scenarios:** Load a sidecar JSON with only `tag` → `tags: ["Fiction"]`, saved sidecar has `tags` and no `tag`. Save/patch clears `series_index` with null and keeps absent fields. Index file created by v0.3.3 schema is recreated and rebuilt from sidecars. EPUB OPF with publisher/language/date/subject×2/ISBN fills all fields; calibre metadata.opf imports all subjects. Candidate parse from OL/GB fixtures yields tags/publisher/language/isbn; caps respected.
- **Verification:** `cargo test --workspace`
- **Dependencies:** none (backend).

### U10. Metadata workspace dialog

- **Goal:** One dialog for editing and per-field suggestions (single-book).
- **Requirements:** R10, R11
- **Files:** `src/lib/components/MetadataDialog.svelte`, `MetadataDialog.test.ts`, `src/lib/components/TagInput.svelte`, `src/lib/api.ts`, `src/App.svelte`, tests
- **Approach:** Per KTD9. Props: book, initial mode (`edit` | `suggest`), callbacks `onsave(patch)`, `onapply(candidate, selectedFields, replaceCover)`, `onfetch(book)`. Two-pane layout: cover column + form (Identity, Series+index, Discovery chips/Year/Publisher/Language/ISBN); suggestions pane replaces form right side (or sits beside) with candidate tabs, table rows with checkboxes, defaults per Key Decision, cover row, Apply selected. Unsaved-changes guard on Cancel; error summary focus.
- **Test Scenarios:** Edit: saving sends only changed fields; clearing series index sends null; adding/removing tags edits chips; invalid year shows inline error and blocks save; failed save keeps values and focuses error summary. Suggest: candidate tabs switch table; only fields with suggestions render; defaults check empty fields only; Apply sends patch with checked fields only and calls apply_candidate with replace flag from cover row; fetch error shows Retry.
- **Verification:** `npm run test`
- **Dependencies:** U2, U5, U9.

### U11. Bulk fetch review queue and auto-fetch rule

- **Goal:** Review suggestions across a multi-book selection; auto-fetch fills empties only.
- **Requirements:** R12, R14
- **Files:** `MetadataDialog.svelte` (queue props), `src/App.svelte`, `src-tauri/src/service.rs` (auto-fetch), `src-tauri/tests/service_test.rs`
- **Approach:** Queue mode drives MetadataDialog with `queue={{index,total,onapplynext,onskip,onstop}}`; App loops selected ids, fetches per book, stores results, advances. Auto-fetch selects top candidate and builds a patch of only currently-empty fields (plus cover when cover is empty).
- **Test Scenarios:** Queue walks 3 books: Apply & next applies patches for book 1 and advances; Skip moves on without calling API; book with no candidates shows message and Skip; finish toast counts applied/skipped. Auto-fetch leaves a non-empty title/author untouched while filling empty year/publisher; no candidate leaves book unchanged.
- **Verification:** `npm run test`; `cargo test -p calibre-lite service`
- **Dependencies:** U10, U9.

### U12. Version 0.4.0, docs, release

- **Goal:** Ship 0.4.0 with all platform assets.
- **Requirements:** R1–R14 (release packaging)
- **Files:** `Cargo.toml`, `src-tauri/tauri.conf.json`, `package.json`, `CHANGELOG.md`, `README.md`
- **Approach:** Bump version; CHANGELOG entry; README feature list + smoke checklist steps (design tokens, dialogs, metadata workspace, per-field suggestions, bulk queue, shortcuts); merge to `main`, tag `v0.4.0`, build Linux `.deb`/`.rpm`/tarball locally, pull macOS `.dmg` and Windows `.msi`/exe from CI artifacts, attach all; reinstall the Linux user copy.
- **Test Scenarios:** All gates at 0.4.0; release page lists six assets; installers under 25 MB.
- **Verification:** Local gates + green CI run; release asset list checked.
- **Dependencies:** U1–U11.

## Verification Contract

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- `npm test`, `npm run build`.
- Manual smoke: light + dark screenshots of library grid, selection bar + drawer, MetadataDialog edit and suggestions, Settings, first-run; keyboard-only pass (`/`, Tab traps, Esc, Cmd/Ctrl+A/E/O, `?`); contrast spot check of token pairs; import a v0.3.3 library sidecar to confirm migration; bulk fetch queue over 3 books.
- All tests offline (fetch fixtures, no network).

## Definition of Done

- R1–R14 are true; AE1–AE6 pass as automated tests and manual smoke.
- Existing behaviour preserved: import (files/folder/drag-drop/calibre), send email/USB, convert, duplicates, watch folder, auto-fetch, remove-to-trash, upgrade from a 0.3.3 library.
- No new runtime dependencies beyond `lucide-svelte`; fonts bundled; bundle sizes remain under the 25 MB gate.
- 0.4.0 tagged and released with Linux, macOS and Windows assets; Linux user copy reinstalled.
