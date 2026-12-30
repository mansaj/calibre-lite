---
title: Metadata, Cover Studio and UI Parity - Plan
type: feat
date: 2026-12-29
topic: metadata-cover-parity
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-plan-bootstrap
execution: code
---

# Metadata, Cover Studio and UI Parity - Plan (v0.7.0)

## Goal Capsule

- **Objective:** Close the remaining gap to calibre for metadata fetching, metadata editing and cover fetching, and fix the review of the live app: dialogs currently clip their footers off the window, the edit form is a long single column with no cover controls, the fetch dialog hides the results list and cover picker below the fold with broken columns, Google Books is quota-dead without a key, and the main library screen wastes space on competing Add buttons and clipped filter chips.
- **Means:** Dialog shell scroll fix; calibre-layout Edit dialog (cover panel + field column + comments, tabs Edit metadata / Fetch metadata, star rating, clear controls); two-pane Fetch dialog (ranked results list left, cover strip + readable diff right, sticky footer, spinner, retryable compact source errors); Cover Studio (CoverDialog with provider covers, file picker, remove cover; `fetch_covers`, `apply_cover_file`, `remove_cover` commands); Internet Archive metadata/cover source plus optional Google Books API key; tag-subject cleanup; main library UI polish; startup index rebuild fix.
- **Product authority:** Metadata, cover and library-surface UX only; no reader/viewer or conversion changes.
- **Execution profile:** One branch `feat/v0.7`, unit commits, 0.7.0 release with all six platform assets.

## Product Contract

### Context and live review findings

Calibre's metadata editor (`gui2/metadata/single.py`) is a three-pane dialog: cover on the left with a Change cover button group (browse file / download cover / remove), the metadata fields in the middle in calibre's order — rating with a clear button, tags with edit/clear, identifiers with paste-ISBN/clear, timestamp, pubdate with clear, publisher with clear, languages — plus Download metadata / Configure buttons, and comments on the right. Its cover picker downloads every provider cover and shows a grid of candidates. Our v0.6 dialog was a single tall column whose footer and fields were clipped outside the 906×508 app window, had no cover preview/controls, no star rating and no clear buttons.

The live Fetch metadata dialog had a visible blank band where the results list should be, a 3-column diff whose Field column wrapped `Auth/ors` and whose Current column crushed tag chips to one letter per line, a giant raw Open Library subject string as "suggested tags", the cover picker and remaining rows below the clipped footer, no spinner while loading, and a raw `www.googleapis.com is rate limiting...` error because Google Books' anonymous daily quota is exhausted (verified: `GET /books/v1/volumes` returns HTTP 429 Quota exceeded for consumer project_number:624717413613).

The live main window (906×508) showed: large dead gap in the app bar and toolbar, a clipped filter chip, an unlabeled pulse icon, two equally bright primary Add/Import actions in the empty state, a top-heavy empty state, cards so tall that the 6th book is clipped with no visible scroll cue, and a bare "Select all" text control. Startup after the v0.6 schema change opened the demo library empty because the index cache was rebuilt by the schema check but never repopulated from sidecars.

### Key Decisions

- **Dialog shell is fixed at the primitive.** `.dialog-body` becomes a shrinking flex child (`flex: 1 1 auto; min-height: 0`), `.sheet` max-height becomes `calc(100vh - 32px)` with 16 px overlay padding, and `.sheet` sizes are `sm 420 / md 560 / lg 780 / xl 940`. Every dialog then keeps its header and footer on-screen with a scrolling body. Governs R2.
- **Edit dialog mirrors calibre's three-pane layout.** Tabs are **Edit metadata** / **Fetch metadata** (same dialog, replacing "Edit fields"/"Suggestions"). Edit pane is a responsive grid: left cover panel (thumbnail, Change cover…, Remove cover), middle fields column (scrolls) with calibre order and clear buttons — Title, Authors, Series + series index, Rating (5-star widget with half-star numeric display and Clear), Tags chips + Clear, Publisher + Clear, Pubdate + Clear, Language, Identifiers (ISBN + other ids), and right Comments column. At <820 px the comments panel moves below the fields inside the middle scroll region. Dialog `size="xl"`. Governs R9.
- **Cover Studio backend.** New core `Library::remove_cover(id)`: delete the `cover.*` file, clear `meta.cover`, write sidecar, upsert index, return the book. New service methods: `apply_cover_file(id, path)` (read file ≤20 MB, delegate to existing `Library::apply_cover` validation), `remove_cover(id)`, `fetch_covers(id)` (reuses `metadata_fetch::fetch_outcome` to collect cover candidates for the book's metadata, returning `covers` + `errors`). Commands `apply_cover_file`, `remove_cover`, `fetch_covers`; API wrappers; `dialog.pickImageFile()` Tauri open with image filters. Governs R7.
- **CoverDialog matches calibre's cover picker.** A modal listing the current cover plus every provider cover in a grid of 120×180 previews with source label and W×H, single-select, loading spinner, provider error notices, buttons: **Choose file…**, **Remove cover** (when a cover exists), **Cancel**, **Use cover** (disabled until a new cover is selected). Choosing applies immediately (cover changes are separate from field edits), then reports back to update the book in the list; the Edit dialog's cover panel shows the same actions plus "Download covers…" opening this dialog. Governs R8.
- **Fetch dialog is two-pane and scroll-contained.** Left pane (260 px): ranked results list, each row with title, author, year, source badges, and a compact cover/summary indicator pair; results pane scrolls. Right pane: compact source alerts (warning icon + Retry), cover strip (current + candidates, 72×108 tiles, horizontal scroll, selected ring), then the diff table in a scroll area. Field column 92 px nowrap; Current 24%; Suggested flexible; Source 92 px; values render as chips for tags, clamped 4 lines for comments, monospace-free text otherwise. Footer only **Close** and **Apply selected (N)** in suggest mode (top tabs switch modes); Stop/Skip/Apply & next in queue mode; Cancel/Save in edit mode. Loading shows an animated spinner with "Searching enabled metadata sources…". Governs R10, R11, R12.
- **Internet Archive is the third metadata source and first-class cover source.** Endpoint (probed live): `https://archive.org/advancedsearch.php?q=<query>&fl[]=identifier&fl[]=title&fl[]=creator&fl[]=publisher&fl[]=date&fl[]=language&fl[]=subject&fl[]=isbn&fl[]=description&rows=20&page=1&output=json`; cover service `https://archive.org/services/img/<identifier>` (probed: 200 JPEG 180×284 for dune0000fran). Query: ISBN → `isbn:(<isbn>)`; else `title:(tok …) AND creator:(tok …)`. Parse title/creator/publisher/date/language/subject/isbn/description (plain text strip_html); identifiers `internetarchive=<id>`; one cover candidate per item. Enabled by default, Settings toggle. Governs R4.
- **Google Books key + fail-fast quota handling.** `AppSettings.google_api_key: Option<String>` (serde default); `set_google_api_key` command persists it; `google_books_url` appends `&key=<key>` when set. Settings shows a password input that never renders a saved value (placeholder "API key saved — enter a new key to replace" when a key exists) plus a Clear button. On `429` from `googleapis.com` without Retry-After, fail immediately (do not sleep through 3 retry rounds) with "Google Books quota/rate limit reached — add a Google Books API key in Settings or try again later." Open Library/Internet Archive 429/503 still retry with backoff. Governs R5.
- **Subjects become clean tags.** New `util::clean_subjects`: split BISAC/slash strings on " / " taking the trailing segment, drop tokens > 40 chars, collapse whitespace, case-insensitive dedupe, cap at 15. Open Library and Internet Archive parsers use it; `clean_tags` stays for explicit tags. Governs R6.
- **Startup index rebuild.** `Library::open` rebuilds from sidecars when the index has zero books and the library root contains book dirs with `metadata.json`; fixes the post-migration empty library. Governs R1.
- **Main library polish in place.** App bar search grows (`flex:1`) and the right cluster is `margin-left:auto`; the header Add books button is hidden while the library is empty (empty state owns the single primary Import books action); empty state is vertically centered via a flex body and drops its dashed box; context bar groups All-formats chip, format toggles with pressed styling, tag/series chips with overflow fade and stable scrollbar, the count lives next to filters, Select all becomes a checklist button that flips to Clear selection, sort direction shows `A–Z`/`Z–A` with an explicit label and 32 px hit targets; grid gets `padding-bottom: 24px`, `scrollbar-gutter: stable`, custom scrollbar styling, card grid minmax(148px,1fr), and the footer "Showing X of Y" only appears when filtered or batched. Activity icon gets `title`/aria-label "Activity" and a 36 px hit target. Governs R3.
- **No schema changes beyond the new optional settings field.** Existing sidecars/index stay compatible.

### Requirements

- R1. Opening a library whose index is empty but which contains book folders with `metadata.json` rebuilds the index at open (core and service startup), so upgrades and schema resets never show an empty library. Tests cover open-after-wipe and normal reopen.
- R2. Every dialog fits the window: header and footer always visible, body scrolls, max-height `calc(100vh - 32px)`, overlay padding 16 px; new xl size. Dialog tests / screenshots at 906×508 show Edit and Fetch dialogs with visible Cancel/Save/Apply.
- R3. Main library polish as described in Key Decisions: no header Add button when empty, centered empty state with one primary action, growing search, grouped non-overflowing toolbar with clear All chip and pressed filters, explicit sort direction, Select all/Clear selection toggle, 24 px bottom padding and visible scrollbar, footer status only when subset, labeled Activity button. Existing App tests still pass (labels/roles kept where tests rely on them).
- R4. Internet Archive source: query builder, parser, validation, ranking participation, covers, identifiers `internetarchive`, default enabled; `MetadataSources.internet_archive` default true; Settings toggle; when disabled no IA request; all-sources-disabled error unchanged; tests with recorded IA fixture.
- R5. Google API key: persisted setting, appended to Google URL URL-encoded, Settings masked field + clear; Google 429 without Retry-After fails fast with the friendly quota message; OL/IA retries unchanged; tests for URL with/without key, fail-fast call count, friendly message.
- R6. OL/IA subject cleanup: slash splitting, length cap, case-insensitive dedupe, max 15; tests.
- R7. Cover commands: Library::remove_cover deletes cover file + clears meta.cover + persists; Service::apply_cover_file validates via core (bad path/missing/non-image error, valid writes cover); fetch_covers returns cover options + errors using enabled sources; commands + api; service/core tests.
- R8. CoverDialog: current + provider grid, loading state, provider errors, choose file, remove cover, use selected with disabled state, immediate apply + updated book callback; tests.
- R9. Edit dialog: calibre three-pane layout, tabs Edit metadata / Fetch metadata, star rating + clear, clear buttons for tags/identifiers/pubdate/publisher, cover panel with Change cover… (CoverDialog) and Remove cover, comments panel, all existing edit tests pass plus new cover/rating/clear tests; no clipped footer at 906×508.
- R10. Fetch dialog: two-pane with results list (title/author/year/source badges/cover+summary indicators), right pane with compact source alerts + Retry, cover strip, scrollable diff; readable columns (no mid-word field/current wrapping), tag chips, comments clamped; loading spinner; footer Close + Apply selected (N) only; availability with 1 result and with errors.
- R11. Result rows are visibly rendered in the built app (live screenshot verification); selecting a result swaps diff and covers; tests cover multi-result selection with covers per result.
- R12. Diff/cover behavior preserved and tested: defaults checked for differing fields, merge tags/identifiers/comments, keep-current vs chosen cover URL, apply patch+cover, error handling.
- R13. App wiring: CoverDialog/cover callbacks update book state and toast ("Cover updated." / "Cover removed."), new commands mocked in tests, image picker mocked; App tests updated.
- R14. Docs, version 0.7.0 in all three places, CHANGELOG/README/smoke checklist, CI green, six release assets, Linux copy reinstalled, demo config cleared, live app verified.

### Key Flows

- F1. Edit metadata: double-click edit / Ctrl+E → dialog with cover left, fields middle, comments right; click star 4 → rating 4; Clear rating; Change cover → CoverDialog shows provider covers + Choose file + Remove cover; Use cover updates preview; Save persists fields; dialog footer visible at 906×508.
- F2. Fetch metadata: tab Fetch metadata → spinner → results list + cover strip + diff; dismiss/retry source alert; choose result 2; untick Publisher; Merge Tags; pick cover 2; Apply selected → toast updated.
- F3. Cover-only: Edit → Change cover → CoverDialog → fetch_covers via enabled providers; Choose file picks image; Remove cover clears cover; list/grid updates.
- F4. Sources: Settings → Metadata sources has Google Books, Open Library, Internet Archive; enter Google API key; key saved masked; fetch uses IA + OL while Google fails fast with friendly message.

### Acceptance Examples

- AE1. Delete `.calibre-lite/index.sqlite` in a library with sidecars → open → books listed (R1).
- AE2. At 906×508, Edit dialog footer Save is fully visible; Fetch dialog footer Apply visible; body scrolls to cover picker (R2, R9, R10).
- AE3. Google returns 429 without Retry-After: 1 request, immediate friendly alert, IA/OL results available (R5).
- AE4. IA fixture parses title/creator/publisher/date/language/subjects/isbn/description/cover; merged result can include IA fields and cover option labelled Internet Archive (R4).
- AE5. CoverDialog fetch returns 2 covers; Choose file path `/tmp/c.jpg` calls applyCoverFile; Remove calls removeCover and book preview falls back to placeholder (R7, R8).
- AE6. Fetch dialog displays `Authors` on one line, tags as chips, comments clamped, both result rows visible (R10, R11).

### Scope Boundaries

Out: multi-author array/multi-language schema migration (authors remain joined display string; language single), custom metadata columns, configurable per-source ignore-field grids, Amazon/Edelweiss, batch cover changes across selection, reading-pane/format conversion changes.

### Dependencies / Assumptions

- Live endpoints verified 2026-12-29: IA advancedsearch JSON (155 docs for Dune/Herbert) and services/img JPEG; Google Books responds 429 day-quota without key; Open Library search + covers as before.
- No new crates. Existing `ureq` follows redirects (IA cover 302 → 200 JPEG).
- Tauri dialog image picker uses existing plugin-dialog; CSP remains self/data.

### Sources / Research

- calibre `gui2/metadata/single.py` (three-pane splitter, Change cover group, field order with clear buttons, comments group, tabs Basic/Custom metadata, Download cover via CoverFetch), `gui2/metadata/diff.py` (calibre field order, merge actions, cover gallery), `ebooks/metadata/sources/{base,google,openlibrary,identify,worker}.py`.
- Live probes: Google Books `books/v1/volumes` 429 quota body; IA `advancedsearch.php` JSON and `services/img`; Open Library search/work JSON.
- Live UI captures: `v06-lib2.png`, `edit-dialog.png`, `fetch-dialog.png`, `fetch-dialog2.png`.

## Planning Contract

### Key Technical Decisions

- KTD1. `Dialog.svelte` sizes gain `xs?` no — `sm|md|lg|xl`; CSS `.sheet { max-height: calc(100vh - 32px) }`, `.overlay { padding: 16px; align-items:center }`, `.dialog-body { flex: 1 1 auto; min-height: 0; }` and `.dialog-head/.dialog-foot { flex: none; }`.
- KTD2. `MetadataSources` adds `internet_archive: bool` default true. `AppSettings` adds `google_api_key: Option<String>` default None; Service get_settings/save_settings serialize it; `set_google_api_key(Option<String>)` trims empty to None; command + api wrapper. `google_books_url` appends `&key=` + percent_encode when Some nonempty. FetchPolicy fail-fast: in `get_with_retry`, if host ends `googleapis.com` and error starts `RATE_LIMITED:429:` return Err(friendly) without sleeping; other rate limits keep retry logic. `friendly_error(host, error)`: googleapis 429 → "Google Books quota/rate limit reached — add a Google Books API key in Settings or try again later"; else rate limited → "{label} is rate limiting requests; try again in a moment".
- KTD3. `parse_internet_archive(body) -> Vec<SourceResult>` over `response.docs`: fields per docs; creator may be string or array (`first_string` handles both? implement `string_list` supporting string); description strip_html; subjects clean_subjects; date date_string; language canonical_lang; ISBN array/string; identifiers internetarchive=identifier; cover_candidates `(https://archive.org/services/img/{id}, "Internet Archive")`; source `internetarchive`, label "Internet Archive"; has_cover true; has_summary comments nonempty. `internet_archive_url(meta)` query per Key Decisions with `fl[]` params; `internet_archive_query`. Validate results same token/ISBN rules; ranking has_cover reliable only for openlibrary? Treat IA cover reliable too: cover_score applies if source is openlibrary or internetarchive.
- KTD4. `util::clean_subjects(items: &[String]) -> Vec<String>`: split " / " last segment; trim; skip len>40; collapse whitespace; lowercase dedupe keeping first case; cap 15. Use in OL (subject) and IA (subject). Keep `clean_tags` for Google categories.
- KTD5. `Library::remove_cover(&mut self,id) -> Result<Book>` uses book_dir, safe filename check, removes existing cover.* (meta.cover plus any `cover.` prefixed safe files?), sets meta.cover=None, writes sidecar, upserts index. `Service::apply_cover_file` checks path is file, ≤20 MB, reads bytes, `lib.apply_cover`; `remove_cover`; `fetch_covers(id)` loads meta, calls metadata_fetch::fetch_outcome(meta, http, policy, throttle, settings.sources), returns `{covers, errors}`. Commands in lib.rs `apply_cover_file(id, path)`, `remove_cover(id)`, `fetch_covers(id)`; api functions.
- KTD6. `dialog.ts` add `pickImageFile()` calling `open({ multiple: false, filters: [{ name: "Images", extensions: ["jpg","jpeg","png","webp","gif"] }] })`; returns string|null. Tests mock.
- KTD7. New `RatingStars.svelte`: props value (number|null), onchange(v:number|null); renders 5 star buttons (Icon name "star" — add filled star icon to icons.ts from lucide-svelte `Star`; existing Icon supports stroke only; filled via CSS class `.star.filled` / `fill: currentColor`), each click sets 1..5, clicking the same value clears? Add explicit Clear button in MetadataDialog; stars keyboard accessible aria-label "Set rating to N stars" aria-pressed; half values display via numeric input beside stars.
- KTD8. `CoverDialog.svelte` props {book, currentCoverUrl, onuseurl(url)->Promise, onusefile(path)->Promise, onremove()->Promise, onclose}. State cascading: loading/error/covers[CoverOption]/selectedIndex/selectedFile; onMount api.fetchCovers(book.id); radio grid; actions footer. Emits via provided callbacks; on success parent updates book and closes; errors shown inline; loading spinner.
- KTD9. `MetadataDialog.svelte` restructure: mode tabs labels "Edit metadata"/"Fetch metadata" (tests use updated labels; old tests querying "Edit fields"/"Suggestions" updated). Edit mode grid `.edit-layout`: `.edit-cover` (thumbnail from api.coverThumbUrl; buttons Change cover… → CoverDialog; Remove cover; Download covers… same CoverDialog), `.edit-fields` scrollable form with calibre order and clear icon/text buttons, `.edit-comments` textarea. New props `oncoverchange?: (book: Book) => void`; on cover action success call it. Rating state string + RatingStars + Clear. Clear buttons for tags (tags=[]), identifiers (otherIdentifiers=""), pubdate (""), publisher (""). Fetch mode markup per Key Decisions; no footer Back to edit; loading spinner `.spinner`; source alerts compact with Retry calling loadOutcome; results list; cover strip; diff table columns with `.diff-value`; tag chips rendering via helper `splitListText`? Render current/suggested tags as `.diff-tags` spans from string split(", ") (except comments/identifiers). Add CSS.
- KTD10. Backend tests: metadata_fetch_test add IA fixture, clean_subjects, IA URL/parser/merge/cover, Google key URL + fail-fast behavior; library_test open rebuild + remove_cover; service_test apply_cover_file/fetch_covers/remove_cover/set_google_api_key; frontend tests update/add per units.
- KTD11. Main UI changes: AppBar props `showAdd`; search `.searchbar { flex: 1; max-width: none; }`; right actions margin-left auto; `ContextBar.svelte` add All formats chip and labels; `App.svelte` pass showAdd, empty-state flex centering, footer status conditional; `BookGrid` styling. Keep test ids/labels stable or update tests.

### High-Level Technical Design

```mermaid
graph TD
  MAIN["Main library UI: AppBar/ContextBar/BookGrid/EmptyState"] --> DIALOG["Dialog shell (scroll-contained, xl)"]
  DIALOG --> EDIT["Edit metadata pane: cover panel | fields | comments"]
  DIALOG --> FETCH["Fetch pane: results list | alerts + cover strip + diff"]
  EDIT --> COVER["CoverDialog: fetch_covers / choose file / remove cover"]
  COVER --> CMD["Commands: fetch_covers, apply_cover_file, remove_cover"]
  FETCH --> SRC["Sources: Open Library + Internet Archive + Google Books (key)"]
  SRC --> CORE["core metadata_fetch: tokens/validate/rank/merge/covers"]
  CORE --> CMD
  LIB["Library::open rebuild when index empty"] --> MAIN
```

### Implementation Units

### U1. Dialog shell + startup index rebuild + main library polish
- Goal: dialogs never clip; upgraded libraries repopulate; main window fixes from live review.
- Requirements: R1, R2, R3
- Files: `crates/core/src/library.rs`, `src/style.css`, `src/lib/components/Dialog.svelte`, `AppBar.svelte`, `ContextBar.svelte`, `EmptyState.svelte`, `BookGrid.svelte`, `src/App.svelte`, tests `library_test.rs`, `src/App.test.ts`.
- Approach: KTD1, KTD11, startup rebuild via Library::open has_book_dirs check (already drafted). Update markup for All chip, labels, conditional footer, showAdd. Keep existing selectors (Select all button text changes; update tests). CSS tokens for layout fixes.
- Test scenarios: library open after deleting index shows books; Dialog tests unaffected; App tests updated for All formats, clear selection, empty state primary; no Add books button in header when empty; footer Showing text only when filtered/batched.
- Verification: cargo test core; npm test; live screenshot check later.
- Dependencies: none.

### U2. Metadata sources: Internet Archive, Google key, subject cleanup, friendly errors
- Goal: reliable rich metadata/cover source and Google key path without slow quota retries.
- Requirements: R4, R5, R6
- Files: `crates/core/src/{types.rs,util.rs,metadata_fetch.rs,settings.rs}`, `src-tauri/src/{service.rs,lib.rs}`, tests `metadata_fetch_test.rs`, `service_test.rs`, frontend `filter.ts`, `api.ts`, `SettingsSheet.svelte`, `SettingsSheet.test.ts`.
- Approach: KTD2, KTD3, KTD4; IA URL & parser; source toggle; google key URL; fail-fast; clean_subjects; Settings UI third switch + Google key password input & Clear; tests fixtures; update all MetadataSources literals/tests for internet_archive field.
- Test scenarios: IA query/URL/parse/merge/covers; subject cleanup; Google URL key; quota fail-fast call count & message; OL retry still works; IA disabled → no IA request; settings toggle persists; Google key save/clear masked placeholder.
- Verification: cargo test workspace; npm test.
- Dependencies: U1 not required.

### U3. Cover Studio backend
- Goal: cover-only fetch, file upload, remove cover.
- Requirements: R7
- Files: `crates/core/src/library.rs`, `src-tauri/src/service.rs`, `src-tauri/src/lib.rs`, `src/lib/api.ts`, tests `library_test.rs`, `service_test.rs`.
- Approach: KTD5; service tests with temp image bytes (valid PNG via image crate? service_test can use small real PNG bytes hardcoded from fixture cover.png? test can read tests/fixtures/sample.epub cover? simplest write minimal valid PNG base64 const decoded by manual hex or use `calibre_lite_core::covers`? service_test can call apply_cover_file on a file created from existing test fixture `sample.png`? there is cover extraction? Use a tiny valid 1x1 PNG byte array constant (67 bytes standard base64 decoded at test runtime by simple base64? src-tauri Cargo may not have base64; can include raw `include_bytes!("../../tests/fixtures/cover.png")` if exists; check fixtures. Tests can copy fixture `cover.png` from core tests? Alternatively valid GIF `GIF89a` 1x1 bytes 35 bytes literal. core apply_cover only checks image_ext magic & bytes not empty → GIF89a header bytes enough! `util::image_ext` just magic sniff, so use b"GIF89a..." minimal 6 bytes. Good.
- Test scenarios: apply file writes cover; missing path fails; non-image fails; remove cover deletes file & clears meta; fetch_covers returns options/errors.
- Verification: cargo test workspace.
- Dependencies: U2 for FetchOutcome? compose independent.

### U4. Fetch dialog redesign
- Goal: calibre-style two-pane fetch UI, readable diff, visible results/cover picker, spinner, compact errors.
- Requirements: R10, R11, R12
- Files: `src/lib/components/MetadataDialog.svelte`, `src/style.css`, `MetadataDialog.download.test.ts`, `MetadataDialog.test.ts`, new/updated App tests.
- Approach: KTD9 fetch parts; use existing helpers; add spinner; results list left; diff right; cover strip; footer; tests for multi-result swap & cover per result, spinner state, retry reloads, chips/clamped markup classes.
- Test scenarios: loading spinner visible before resolve; results list rows visible; selecting second result swaps; tags rendered as chips; comments clamped class; footer only Close/Apply; existing merge/default/cover tests continue.
- Verification: npm test; npm run build; live screenshot.
- Dependencies: U1 dialog shell, U2 optional.

### U5. Edit dialog calibre layout + CoverDialog + RatingStars
- Goal: parity metadata editor with cover controls.
- Requirements: R8, R9
- Files: `RatingStars.svelte` (+test), `CoverDialog.svelte` (+test), `MetadataDialog.svelte`, `MetadataDialog*.test.ts`, `icons.ts` (star icon), `dialog.ts` (pickImageFile), `src/lib/api.ts` (already U3), `DetailsDrawer`? not needed, `App.svelte` callback.
- Approach: KTD6, KTD7, KTD8, KTD9 edit; CoverDialog tests mock api.fetchCovers/applyCoverUrl/applyCoverFile/removeCover & pickImageFile; MetadataDialog tests cover panel opening dialog, star/clear controls, edit saves, footer visible not testable CSS but layout classes present.
- Test scenarios: CoverDialog loading/grid/choose/use/file/remove/error; RatingStars click + clear; Edit dialog renders cover panel and clear buttons; clear tags/publication etc produces correct patch; existing edit tests updated labels; cover callback called after CoverDialog apply.
- Verification: npm test.
- Dependencies: U1, U3.

### U6. App wiring + docs/version 0.7.0 + release
- Goal: wire callbacks/toasts, update docs/version, ship 0.7.0.
- Requirements: R13, R14
- Files: `src/App.svelte`, `src/App.test.ts`, `CHANGELOG.md`, `README.md`, `Cargo.toml`, `Cargo.lock`, `package.json`, `package-lock.json`, `src-tauri/tauri.conf.json`.
- Approach: oncoverchange updates book & toast; update app tests mocks for new api/dialog; CHANGELOG 0.7.0 entry describing UI/dialog parity, cover studio, IA source, Google key, fixes; README features/limits/smoke checklist 39–46; bump versions; build local deb/rpm/tar, check-size, install; merge main tag v0.7.0; CI; attach 6 assets; live smoke screenshots; clear demo config.
- Test scenarios: App tests cover updated book after cover change; docs checks; installers <25MB; CI green.
- Verification: full local gates + CI + live screenshot.
- Dependencies: U1–U5.

## Verification Contract

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- `npm test` (existing 114+ plus new tests), `npm run build`.
- Live smoke on lenovo: rebuild/install, seed config with demo library, launch; screenshot main window, Edit dialog, Fetch dialog at 906×508 verifying footers visible, results list visible, cover strip visible; test CoverDialog; test Internet Archive results (Google fails fast with friendly message); check empty state/header; ensure demo config cleared after.
- Release: six assets (deb, rpm, tar, dmg, msi, exe), Linux copy reinstalled, sizes under 25 MB.

## Definition of Done

- R1–R14 pass; AE1–AE6 covered by automated tests or live smoke; no dialog clips in built app; metadata/cover flows match calibre's layouts and controls described above; upgrade from 0.6 library keeps books; docs updated; 0.7.0 released with six assets.
