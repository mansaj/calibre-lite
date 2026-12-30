---
title: Calibre-grade Metadata Download - Plan
type: feat
date: 2026-12-29
topic: calibre-metadata-download
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-plan-bootstrap
execution: code
---

# Calibre-grade Metadata Download - Plan

## Goal Capsule

- **Objective:** v0.6.0 turns metadata fetch into a calibre-style download: query every enabled source the way calibre does, rank results with calibre's criteria, merge the same book across sources field by field, offer every source's cover ranked by resolution (plus the current cover), and present a full calibre-order diff (title, authors, series, tags, rating, publisher, pubdate, identifiers, languages, comments, cover) where each field is opt-in and tags/identifiers/comments can be merged.
- **Means:** New metadata fields in the model (`comments`, `rating`, `pubdate`, `identifiers`), calibre token/query builders and source parsers in `metadata_fetch`, calibre ranking + merge pipeline producing merged candidates with per-field source labels, a cover-candidate pipeline (`56`-style validation, JPEG previews, resolution ranking), a rewritten `MetadataDialog` with result list + per-field diff + cover picker + merge actions, and source toggles in Settings.
- **Sources included:** Google Books (v1 API) and Open Library (search + cover endpoints), both selectable. Calibre's Amazon and Edelweiss sources require a browser/anti-bot worker and marketplace scraping; they are documented as excluded rather than faked.
- **Product authority:** Metadata download fidelity only; no new library features outside metadata fields/UI.
- **Execution profile:** One branch, one commit per unit; release 0.6.0 with all six platform assets.

## Product Contract

### Summary

v0.5.0 has a per-field suggestions table, but the fetching behind it is not how calibre works. A single Open Library-first pipeline returns one candidate list; there is no result ranking, no cross-source merge, no alternate results, no field-level source attribution, no cover picker (only the top candidate's one cover URL), no rating/comments/pubdate/identifiers fields, no series suggestions, and no way to disable a source. This plan rebuilds the metadata download pipeline and its dialog around calibre's actual behaviour, studied from the calibre source (`ebooks/metadata/sources/{base,identify,worker,covers,openlibrary,google,amazon,edelweiss,search_engines}.py`, `gui2/metadata/{diff,single_download}.py`).

### How calibre does it (research summary)

1. **Query building** (`base.py`): ISBN first (`isbn:<isbn>`); otherwise cleaned title tokens (strip parenthetical year/edition markers, punctuation → spaces, drop joiners `a/and/the/&`) AND first-author name tokens (`last, first` reordered; tokens > 2 chars, skip `von/van`), submitted to each source's search.
2. **Result filtering** (`google.py`): candidates must contain the query ISBN when one was supplied; otherwise candidate title+author tokens must cover every query token. Prevents "similar title, different book" matches.
3. **Within-source ranking** (`base.py` `InternalMetadataCompareKeyGen`): same identifier, cached cover URL, all source fields filled, UI language match, normalised exact title (lowercase, drop leading article, trailing parenthetical), longer comments (in 10% log bands), then source relevance order.
4. **Sources & fields**: Google Books contributes title, authors, tags, pubdate, comments, publisher, ISBN, google id, languages, cover; Open Library contributes title, authors, cover (and its search results carry publisher, subjects, languages, ISBNs, ratings, publish dates; we use its search API as a metadata source and its cover endpoints as cover sources); Amazon (rating, series, comments, tags, cover, etc.) and Edelweiss are excluded (browser/anti-bot).
5. **Cross-source merge** (`identify.py` `merge`): group ISBN-bearing results by ISBN, ISBN-less results by normalised title+author; merge fields with calibre rules — shortest title (least cruft), longest authors, shortest publisher, fewest tags (`fewer_tags=True`, cap 20), longest series + matching series_index, average rating rounded, shortest language code, longest comments, earliest pubdate, union identifiers, union sources, average relevance.
6. **Covers** (`covers.py`, `single_download.py`): ask every cover source, validate image dimensions ≥ 50×50, normalise to JPEG, rank by resolution (width×height), and present a picker containing the **Current cover** plus one entry per downloaded source cover with its pixel dimensions; the chosen cover is applied.
7. **Diff & apply UI** (`g_diff.py`, `worker.py`): fixed field order — **Title, Authors, Series, Tags, Rating, Publisher, Pubdate, Identifiers, Languages, Comments, Cover**; downloaded value is what gets applied by default, with per-field revert/opt-out; Tags, Identifiers and Comments additionally offer **Merge** with the existing value; fields equal to existing are not shown as changes; the results list shows each result's Title, Published, Has cover, Has summary and sources before you pick one.

### Key Decisions

- **Two real sources, both configurable.** Google Books v1 (`googleapis.com/books/v1/volumes`) and Open Library search (`openlibrary.org/search.json`) + Open Library covers (`covers.openlibrary.org`), each with a Settings toggle (`metadata_sources.google_books`, `metadata_sources.open_library`, default on). Google is queried before Open Library for field coverage, but both are always queried when enabled (no more OL-empty fallback) so results can merge across sources and covers come from both. Governs R1–R3.
- **Calibre data model fields added in place.** `BookMeta` gains `comments: Option<String>` (plain text), `rating: Option<f32>` (0–5), `pubdate: Option<String>` (YYYY, YYYY-MM or YYYY-MM-DD), `identifiers: BTreeMap<String,String>` (keys such as `isbn`, `google`, `openlibrary`), while `isbn` stays the first ISBN identifier and `year` stays synced from pubdate when present. Multi-author results are joined as calibre displays them: `"A & B"` in `author`. Sidecars stay backward compatible (new fields default empty) and the index cache is rebuilt on schema change. Governs R4.
- **Fetch outcome is structured like calibre's results page.** `fetch_metadata(id) -> FetchOutcome { candidates: Vec<Candidate>, covers: Vec<CoverOption>, errors: Vec<SourceFailure> }`:
  - `Candidate` keeps title/author/year/series/series_index/tags/rating/publisher/pubdate/language/isbn/identifiers/comments/cover_url/cover_preview and adds `sources: Vec<String>`, `field_sources: BTreeMap<String,String>`, `has_cover: bool`, `has_summary: bool`, `relevance: u32`.
  - `CoverOption { source, label, url, width, height, preview }` where `preview` is a small JPEG `data:` URL generated with the existing image pipeline; options are validated (≥50×50, decodable), deduped by URL, and sorted by `width*height` descending. The current cover is rendered by the dialog from the book's cached thumbnail, not sent by the backend.
  - `SourceFailure { source, message }` lets the dialog say "Open Library: rate limiting" while still showing Google results.
  - The UI picks a result, the diff compares that candidate against the book, and the cover picker offers "Keep current cover" plus each cover option. Governs R5–R8.
- **Per-field opt-in defaults follow calibre.** Every field where the candidate has a non-empty value that differs from the book is listed and **checked by default** (calibre applies the downloaded value unless you revert it); unchanged fields are hidden; empty suggested values are hidden. Each row shows Current, Suggested and the field's source label. Tags, Identifiers and Comments rows have a **Merge** toggle: Tags = current ∪ suggested (deduped), Identifiers = current ∪ suggested (suggested wins per key), Comments = suggested + `\n\n` + current. `Apply selected (N fields)` sends one `MetaPatch` containing only checked/merged fields; the chosen cover goes through `apply_cover_url`. Governs R9–R12.
- **Result list looks like calibre's download results.** Above the diff, the dialog lists all `candidates` (ranked): title, author, published, source badges, and ✓/– indicators for **Has cover** and **Has summary**; selecting a row swaps the diff and cover preview. If only one candidate exists the list still renders as a single selected row. Source failures show as dismissible inline alerts. Governs R13.
- **Querying mimics calibre tokens and validation.** New helpers `title_tokens`, `author_tokens`, `cleanup_title`, `normalise_query` in `metadata_fetch.rs`; Google query `intitle:<tokens> inauthor:<tokens>` (or `isbn:`) with `maxResults=20`; Open Library query `q=title:... author:...` or `q=isbn:...`; returned results are filtered by ISBN membership or query-token coverage before ranking. Ranking and merge implement the calibre rules above (fewer tags, shortest title/publisher, longest authors/series/comments, earliest pubdate, averaged rating, union identifiers, average source rank). Governs R1–R3.
- **Cover previews use the existing thumbnail code.** `covers.rs` gains `image_data_url(bytes, max_edge) -> Option<(data_url, width, height)>` shared with the thumbnail pipeline; cover downloads are capped at 20 MB and 8 concurrent-ish sequential per source, with a source failure recorded instead of aborting the whole fetch. Governs R6.
- **Auto-fetch uses the merged top result and best cover.** `runAutoFetch` reads `FetchOutcome`; eligible unknown-author books get empty fields filled across title (only if blank), author, series + index, tags, rating, publisher, pubdate/year, language, isbn/identifiers, comments and best cover; existing values are never overwritten; errors remain per-book in Activity. Governs R14.
- **Settings gains Metadata sources.** General tab gets two toggles (Google Books, Open Library); turning both off makes fetch fail with a clear message. `set_metadata_sources` command persists them. Governs R15.

### Requirements

**Fetch pipeline**

- R1. Sources: Google Books and Open Library are queried per enabled source; Google failure does not suppress Open Library and vice versa; `errors` records per-source failures with readable messages; if all enabled sources fail, `candidates` is empty and the dialog shows both errors.
- R2. Query building matches calibre: ISBN (when `meta.isbn` or identifiers.isbn exists) drives `isbn:` queries; otherwise cleaned title tokens + first-author tokens are used; title tokens strip edition/year parentheticals and joiners (`a/and/the/&`), author tokens reorder `last, first`, skip short names and `von/van`; URL encoding is safe. Unit tests pin the token functions and URLs.
- R3. Result validation and ranking: Google results whose `industryIdentifiers` do not include the query ISBN are dropped when an ISBN was queried; otherwise candidates must cover all query tokens; Open Library results are filtered the same way; within each source, results are sorted by calibre's key (same identifier → has cover → all fields → language → normalised exact title → comments length band → source rank). Merged candidates across sources are sorted by best average source relevance then completeness.
- R4. Model support: `BookMeta`/`MetaPatch`/sidecars/index schema add `comments`, `rating` (0–5, validated), `pubdate` (validated YYYY[-MM[-DD]], synced to `year`), `identifiers` map (merged with `isbn`); extraction (EPUB/DOCX/PDF/calibre OPF) fills what exists (calibre `calibre:rating` 0–10 → 0–5; `dc:description` → plain-text comments; `dc:identifier` schemes → identifiers; `dc:date` → pubdate + year); old sidecars and libraries upgrade transparently; index cache schema check includes the new columns.
- R5. Cross-source merge: candidates describing the same book (same ISBN, else normalised title + compatible first author) are merged into one result: shortest title, longest authors, shortest publisher, fewest tags (cap 20), longest series + matching index, average rating rounded to 0.5, earliest pubdate, union identifiers, longest comments, union sources and per-field sources, `has_cover`/`has_summary` flags. Distinct books remain separate candidates (up to 10 per fetch, ranked).
- R6. Covers: every candidate cover URL and per-source cover lookups (Open Library by cover id, cover edition and ISBN; Google `zoom=0` first) become `CoverOption`s with decoded width/height, preview `data:` URL (max edge 240 JPEG), ≥50×50 validation, URL dedupe and resolution-desc sort; failures are skipped, not fatal. `apply_cover_url` continues to apply the chosen URL.
- R7. `fetch_metadata` returns `FetchOutcome`; `Candidate` extended as above; backend tests cover Google API parsing (subtitle, multiple authors joined, description HTML stripped, categories with `/`, language, ISBN-13 preference, rating, google id), Open Library parsing (authors, publishers, publish dates, subjects capped 20, language code canonicalisation, ISBN-13 preference, ratings, work/edition ids), query/validation, ranking, merge, and cover options with fixture HTTP.

**Diff UI and apply**

- R8. MetadataDialog Suggestions mode lists ranked results (title, author, published, source badges, Has cover/Has summary indicators, selected row highlighted); selecting a row swaps the diff and cover section; source failures appear as inline alerts while other results remain usable.
- R9. Diff rows use calibre's field order and labels: Title, Authors, Series, Tags, Rating, Publisher, Pubdate, Identifiers, Languages, Comments. Series shows `Saga [2]`; Authors shows joined authors; Rating shows `4/5`; Pubdate shows `YYYY-MM-DD` (or YYYY/YYYY-MM); Identifiers shows `key: value` sorted; Languages shows the language code. Only differing, non-empty suggested fields appear; each row has a checkbox (default checked), current value, suggested value, and the field's source badge; unchanged fields are not listed.
- R10. Merge actions: Tags, Identifiers and Comments rows have a "Merge" button that toggles merged mode; merged preview/apply follows Key Decisions; toggling off restores the suggested value. Merge state resets when the result changes.
- R11. Applying builds one `MetaPatch` from checked/merged rows only, plus `apply_cover_url` when a cover option other than "Keep current" is selected; failure of one part still reports the other (cover skip message unchanged); toast reports "Metadata and cover updated." / "Metadata updated."; dialog keeps values and shows error on failure.
- R12. Cover picker in Suggestions mode shows "Keep current cover" (current thumbnail or placeholder) and one tile per `CoverOption` with preview, source name and `W×H`; one is selected (default: first option when any exist, else keep current). The chosen cover is applied with the fields.
- R13. Edit mode gains the new fields: Rating (0–5, blank clears, invalid shows inline error), Published (YYYY[-MM[-DD]], blank clears), Comments (textarea, blank clears), Identifiers (comma list `key:value`, parsed/validated). Save sends only changed fields; validation errors keep values. DetailsDrawer shows Rating, Published and Comments (first ~240 chars) when present.
- R14. Auto-fetch (`runAutoFetch`, `emptyFieldPatch`) consumes `FetchOutcome`, uses `candidates[0]` and the best cover option when the book has none, fills empty fields across all new metadata fields, never overwrites existing values, and Activity continues to show per-book progress/errors.
- R15. Settings General tab has "Metadata sources" toggles (Google Books, Open Library); `set_metadata_sources` persists; fetch respects them; with none enabled fetch returns a clear "enable a metadata source" error.
- R16. Search and UI compatibility: search haystacks include comments/pubdate/identifiers; existing fields still filter/sort; all v0.5 tests pass (updated where outcome shape changed); release docs updated.

### Key Flows

- F1. Single book fetch: open Fetch metadata → both sources queried (paced) → results list shows e.g. 3 results; pick the second; diff shows Title/Author/Series/Tags/Rating/Publisher/Pubdate/Identifiers/Languages/Comments rows with sources; untick Publisher; Merge Tags; pick the Open Library cover; Apply → patch with checked/merged fields + cover.
- F2. Merge across sources: Google returns one result with summary/publisher/rating; Open Library returns same ISBN with tags/series/pages → one merged result with sources ["Google Books","Open Library"], per-field source labels, `has_cover`/`has_summary` true.
- F3. Source down: Open Library returns 429 → dialog shows "Open Library: …rate limiting" while Google results and covers are usable; Apply works.
- F4. Auto-fetch: import unknown-author book with both sources on → runner gets merged candidate, fills author/series/year/tags/comments/publisher, picks best cover, Activity shows progress.
- F5. Edit new fields: set Rating 4.5, Published 2020-05-01, Comments text, Identifiers `isbn:…, google:…` → Save persists and drawer shows them; clearing works.

### Acceptance Examples

- AE1 (R2, R3). `title_tokens("The Sample Book: A Novel (2020 Edition)")` → `["Sample","Book","Novel"]`-style tokens without joiners; ISBN query for `9783161484100` rejects a Google result with a different ISBN and accepts one containing it; within-source ranking prefers exact cleaned title then longer comments.
- AE2 (R5). Two fixtures with the same ISBN merge: shorter title wins, longer comments win, earliest pubdate wins, identifiers union, sources list both, field_sources map each winning field to its source.
- AE3 (R6). Cover pipeline returns options sorted by pixel area, deduped URLs, rejects a 32×32 image, previews decode as JPEG ≤240px; Google dummy-image MD5 is rejected.
- AE4 (R8–R12). Dialog shows results list with Has cover/Has summary; selecting a result swaps rows; defaults checked; Merge Tags yields union; unticking Publisher removes it from the patch; cover selection radio applies chosen cover; skipped cover still applies text.
- AE5 (R13). Edit validation rejects rating 7 and pubdate `20-1`; clearing fields sends null; saving identifiers merges into the map and syncs ISBN.
- AE6 (R14, R15). Auto-fetch fills empty rich fields and best cover, leaves existing title/author-alone untouched; disabling both sources makes fetch show the enable-a-source error.

### Scope Boundaries

Out: Amazon/Edelweiss scraping (browser/anti-bot), multi-author array storage (authors joined as calibre's display string), per-source ignore-field grids, cover search engines (Google Images), user rating on fetched-only fields beyond 0–5, saved-cover galleries.

Deferred: multi-author sort name; per-source field ignore lists; server-side cover resizing for stored covers; Goodreads; batch multi-result selection across a queue of books (queue stays one-book-at-a-time review with the new diff UI).

### Dependencies / Assumptions

- Uses existing `image` + `ureq`; added the small `md-5` crate to reject Google's dummy placeholder covers by hash (as calibre does).
- Google Books v1 API JSON shape (`items[].volumeInfo`), Open Library `/search.json` docs shape; fixtures capture both; network tests stay offline with scripted HTTP.
- CSP still blocks remote images, so all previews remain `data:` URLs.
- Amazon/Edelweiss are explicitly not implemented because calibre now requires a Camoucat/browser worker for them.

### Sources / Research

- calibre `ebooks/metadata/sources/base.py` (token builders, ranking key), `google.py` (fields, filtering, cover zoom 0/1, dummy-image MD5), `openlibrary.py` (ISBN cover endpoint), `identify.py` (`merge` field rules, ISBN grouping), `worker.py` (`merge_result` nulling equal fields), `covers.py` (50×50 validation, JPEG normalisation, timeouts), `gui2/metadata/diff.py` (field order, merge tags/identifiers/comments, CoverView), `gui2/metadata/single_download.py` (results columns Has cover/Has summary, current cover + per-source cover picker).

## Planning Contract

### Key Technical Decisions

- KTD1. Add model fields to `crates/core/src/types.rs` (`comments`, `rating`, `pubdate`, `identifiers: BTreeMap<String,String>`), `MetaPatch` double-option fields + `identifiers: Option<BTreeMap<String,String>>`; `Library::update_meta` validation: rating finite 0..=5; pubdate matches `^\d{4}(-\d{2}(-\d{2})?)?$`; when pubdate is set, `year` is parsed and stored (and MetaPatch year still accepted); identifiers keys/values trimmed lowercase keys; `isbn` synced from identifiers["isbn"] when identifiers present and isbn absent; when isbn patched, identifiers["isbn"] updated. Index `books` columns comments/rating/pubdate/identifiers (JSON) with schema check on `comments`.
- KTD2. Extraction updates: metadata.rs OPF parser gains `description` (dc:description plain text), `rating` (meta name `calibre:rating`, value /2 clamped 0..5), `identifiers` (dc:identifier values: isbn, plus `amazon:`, `google:`, `goodreads:`, `olid:` schemes), `pubdate` (dc:date); calibre.rs parses calibre:series, series_index, publisher, languages, date, subjects, identifier, description, rating; PDF/DOCX fill comments/pubdate/year where available. Helpers `strip_html`.
- KTD3. `metadata_fetch.rs` rewritten around `SourceResult` and the new `FetchOutcome`, keeping `FetchPolicy` pacing/retries. `title_tokens`, `author_tokens`, `cleanup_title`, `google_query`, `open_library_query`, `filter_source_results`, `rank_source_results`, `merge_results`, `source_results` are pure and unit-tested. `fetch_candidates_with_policy`/`fetch_candidates` remain as thin wrappers returning merged candidates for existing callers/tests, while `fetch_outcome` returns candidates+covers+errors.
- KTD4. Google parser: `to_metadata` equivalent over `items[].volumeInfo`: title + optional `: subtitle`; authors joined with ` & `; publisher; publishedDate → pubdate + year; description HTML stripped; categories split on `/` and deduped (max 20); language; industryIdentifiers (ISBN-13 preferred, all preserved in identifiers? store isbn + identifiers.google=volume id); averageRating; imageLinks thumbnail/medium/large → cover_url (prefer larger, upgrade http→https, append `&zoom=0` for google content later); canonical volume id for identifiers.google.
- KTD5. Open Library parser over `docs`: title (+subtitle), author_name joined ` & `, publisher[] first, publish_date[]/first_publish_year → pubdate (earliest date when parseable else year), language[] mapped via `canonical_lang` small table (eng→en, fre/fra→fr, ger/deu→de, spa→es, ita→it, por→pt, rus→ru, jpn→ja, chi/zho→zh, dut/nld→nl, swe→sv, pol→pl, lat→la, und→skip) first non-und, subjects (tag strings split on `/` and dedupe, max 20), isbn[] prefer ISBN-13, ratings_average/ratings_count → rating, cover_i → cover_url `-L.jpg` + cover ids, key `/works/OL..W` → identifiers.openlibrary, cover_edition_key `/books/OL..M` → identifiers.openlibrary_edition + OLID cover URL.
- KTD6. Validation: `validate_result(query_isbn, query_tokens, result)`; Google mismatch ISBN dropped; token coverage compares lowercased alphanumeric tokens len ≥3 ignoring stopwords (calibre check_tokens). Ranking key tuple `(same_identifier, has_cover, all_fields, language_mismatch, title_mismatch, comments_band_desc, source_rank)` (all lower is better; comments band compared descending).
- KTD7. Merge: group by ISBN when both have ISBN else by `(cleanup_title(title), first_author_token)`; `merge_group` implementing KTD5? merge rules with helper choose functions: shortest non-empty title/publisher/tags(by len, fewer_tags)/language; longest authors/series/comments; series_index from result whose series equals merged series; earliest pubdate among parseable (string compare works for ISO; year-only treated as Jan 1); average rating rounded to nearest 0.5; union identifiers (insert order: results order, first wins per key except fill missing); sources + field_sources union; has_cover/has_summary; cover_url first non-empty (prefer Google? use first ranked result's cover_url); relevance = min source rank/average relevance; sort merged by `(best_source_rank, -fields_filled)` and cap at 10. `source_results` still attach per-source failures.
- KTD8. Cover pipeline: after merged candidates, collect cover URLs: each candidate's cover_url; Open Library pattern by cover ids/isbn/olid for the Open Library-sourced results (only those present in source result raw); Google zoom=0 variant for Google-sourced results (plus original fallback); dedupe; for each up to 8 candidates fetch bytes with `client.get_bytes` (cap 20MB), reject Google dummy MD5s (`0de4383ebad0adad5eeb8975cd796657`, `a64fa89d7ebc97075c1d363fc5fea71f`), decode with `covers::image_data_url(bytes, 240)` which returns `(preview, width, height)` and validates ≥50×50; build `CoverOption{source,label,url,width,height,preview}`; sort by width*height desc; cap 5. `covers::image_data_url` reuses existing image_mime/decoding; thumbnail generator uses same helper.
- KTD9. Settings: `AppSettings.metadata_sources: MetadataSources { google_books: bool, open_library: bool }` default true/true (serde default), `Service::set_metadata_sources`, command `set_metadata_sources`; fetch uses only enabled; both disabled → `CoreError::Metadata("enable a metadata source in Settings")`.
- KTD10. Frontend types/api: `BookMeta` new fields optional; `Candidate` extended (series, series_index, rating, pubdate, identifiers, comments, sources, field_sources, has_cover, has_summary, relevance); `FetchOutcome`, `CoverOption`, `SourceFailure`; `api.fetchMetadata` returns FetchOutcome. Auto-fetch adapts.
- KTD11. `metadata.ts` rewritten: `FIELD_ORDER`, `suggestionRows(book, candidate)` (only changed non-empty; checked default true; source label from field_sources; mergeable flags for tags/identifiers/comments), `patchFromRows(rows, checked, merged, candidate)`; helpers `parseIdentifiers`, `formatIdentifiers`, `formatSeries`, `formatRating`, `formatPubdate`; `mergedValue` for merge. Unit tests cover every field & merge rule.
- KTD12. `MetadataDialog.svelte` suggestions mode: results list (buttons) + inline `outcome.errors` alerts + diff table + cover picker + footer Apply selected; `onapply` now receives `(patch, coverUrl)` where coverUrl is selected option URL or null (Keep current); edit mode new fields. State keyed by result index; merge/checked maps reset when switching result; cover default = first option if any, else current.

### High-Level Technical Design

```mermaid
graph TD
  META["BookMeta/identifiers/isbn + settings sources"] --> Q["Query builders: ISBN or calibre tokens"]
  Q --> G["Google Books API"]
  Q --> OL["Open Library search"]
  G --> F["Validate + rank within source"]
  OL --> F
  F --> MERGE["Merge same book across sources (calibre rules)"]
  MERGE --> C["Candidates + sources + field_sources"]
  F --> COV["Cover candidates: URLs -> bytes -> validate/JPEG preview -> rank by area"]
  C --> OUT["FetchOutcome {candidates, covers, errors}"]
  COV --> OUT
  OUT --> DIALOG["MetadataDialog: results list + calibre field diff + cover picker + merge"]
  DIALOG --> PATCH["MetaPatch (checked/merged fields) + apply_cover_url"]
  OUT --> AUTO["Auto-fetch runner: candidates[0] + covers[0], empty fields only"]
```

### Implementation Units

### U1. Model fields + migration + extraction

- **Goal:** comments, rating, pubdate, identifiers end-to-end with backward-compatible sidecars/index.
- **Requirements:** R4, R13
- **Files:** `crates/core/src/types.rs`, `crates/core/src/library.rs`, `crates/core/src/index.rs`, `crates/core/src/metadata.rs`, `crates/core/src/calibre.rs`, core tests (`library_test`, `metadata_test`, `features_test`, `covers_test` compile), frontend `filter.ts` types.
- **Approach:** Per KTD1, KTD2; validation errors as `InvalidLibrary` with clear messages; extraction strips HTML descriptions.
- **Test Scenarios:** patch set/clear comments, rating (4.5 ok, 7 rejected), pubdate (`2020-05-01` syncs year 2020; `20-1` rejected), identifiers map + isbn sync; sidecar round-trip keeps new fields; old sidecar without them loads; index schema creates new columns and old schema rebuilds; calibre OPF rating 8 → 4.0, description → comments, identifiers → isbn/google; EPUB description/date extraction.
- **Verification:** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`
- **Dependencies:** none.

### U2. Metadata fetch core rewrite (sources, tokens, validation, ranking, merge)

- **Goal:** Calibre-style pipeline with structured outcome.
- **Requirements:** R1–R3, R5, R7
- **Files:** `crates/core/src/metadata_fetch.rs`, `crates/core/src/types.rs` (`Candidate`, `CoverOption`, `SourceFailure`, `FetchOutcome`), `crates/core/src/lib.rs` exports, `crates/core/tests/metadata_fetch_test.rs` (fixtures for Google v1 + OL docs with new fields).
- **Approach:** Per KTD3–KTD7. Keep `FetchPolicy` pacing/retries and wrappers for existing call sites; new `fetch_outcome(meta, client, policy, throttle, sources, preview_thumb)` where cover preview uses covers helper (inject? covers::image_data_url directly).
- **Test Scenarios:** title/author token builders; Google query & OL query by ISBN vs title+author; validation rejects mismatched ISBN and missing-token results; ranking order (exact title, comments length, cover); Google parse all fields incl. subtitle/authors/categories/description/rating/ISBN13/google id; OL parse incl. language canonicalisation, subjects caps, earliest publish date, OLID/work ids, ratings; merge same ISBN across sources with field rules and field_sources; distinct ISBNs stay separate; per-source errors recorded while the other source succeeds; both disabled → error; wrapper returns merged candidates.
- **Verification:** `cargo test --workspace`
- **Dependencies:** U1.

### U3. Cover candidate pipeline

- **Goal:** Validate, preview and rank covers from every source.
- **Requirements:** R6, R7
- **Files:** `crates/core/src/covers.rs` (`image_data_url(bytes, max_edge) -> Option<(String,u32,u32)>`, reuse in thumb generation), `crates/core/src/metadata_fetch.rs` cover collection, tests.
- **Approach:** Per KTD8; cover fetch failures recorded as SourceFailure? (label "Covers") but skipped; dummy MD5s rejected; preview max edge 240; cap 5 options; tests with generated PNG/JPEG bytes and a scripted HttpClient returning per-URL bytes.
- **Test Scenarios:** options sorted by area; duplicate URLs deduped; <50×50 rejected; corrupt bytes rejected; Google dummy MD5 rejected; OL cover ids/ISBN variants included; previews decode to JPEG ≤240.
- **Verification:** `cargo test --workspace`
- **Dependencies:** U2.

### U4. Service/commands/settings/auto-fetch backend

- **Goal:** Wire FetchOutcome, source settings and richer auto-fetch data to the Tauri layer.
- **Requirements:** R1, R7, R14, R15
- **Files:** `crates/core/src/types.rs` (MetadataSources, AppSettings), `crates/core/src/settings.rs` defaults, `src-tauri/src/service.rs`, `src-tauri/src/lib.rs`, `src-tauri/tests/service_test.rs`, `src/lib/filter.ts`, `src/lib/api.ts`.
- **Approach:** Per KTD9/KTD10; `Service::fetch_metadata` returns `FetchOutcome`, reads settings; `set_metadata_sources`; commands updated; remove old Candidate-only code; service tests with MockHttp supporting multiple sources/bytes.
- **Test Scenarios:** fetch returns merged candidates + covers + errors; disabling OL removes OL results/covers; both disabled error; set_metadata_sources persists and round-trips; existing cover apply/trash/import tests still pass; cover options generated for fixture covers.
- **Verification:** `cargo test --workspace`, `npm run build`
- **Dependencies:** U2, U3.

### U5. Frontend metadata helpers + auto-fetch rewrite

- **Goal:** Calibre field diff helpers, merge actions and FetchOutcome-aware auto-fetch.
- **Requirements:** R9–R11, R14
- **Files:** `src/lib/metadata.ts`, `src/lib/metadata.test.ts`, `src/lib/autofetch.ts`, `src/lib/autofetch.test.ts`, `src/lib/filter.ts`.
- **Approach:** Per KTD10/KTD11; `emptyFieldPatch` covers all new fields; `bestCoverUrl(book, outcome)`; tests every field, merge variants, default checked rules, series formatting, identifiers parsing.
- **Test Scenarios:** rows order & labels; unchanged/empty fields hidden; default checked true; merge tags union/dedupe; merge identifiers suggestion wins; merge comments order; patch only checked rows; identifiers string parse/format; auto-fetch with FetchOutcome fills rich fields and respects existing; cover pick best option when none.
- **Verification:** `npm run test`
- **Dependencies:** U1 types (can parallel with U4 using types).

### U6. MetadataDialog rewrite + DetailsDrawer/Edit fields

- **Goal:** Calibre-style results list + field diff + cover picker + merge controls + new edit fields.
- **Requirements:** R8–R13
- **Files:** `src/lib/components/MetadataDialog.svelte`, `MetadataDialog.test.ts`, `TagInput` unchanged, `DetailsDrawer.svelte`, `src/App.svelte`, `App.test.ts` (fetch tests updated).
- **Approach:** Per KTD12. Suggestions mode fetches `api.fetchMetadata(book.id)` → FetchOutcome; results list; diff rows; merge toggles; cover picker; inline error list; footer Apply selected (N). Edit form adds Rating/Published/Comments/Identifiers fields with validation; DetailsDrawer shows new metadata.
- **Test Scenarios:** results list rows + selection swaps diff; source error alert with results usable; default-checked rows; uncheck excludes from updateBook; Merge Tags/Identifiers/Comments produce merged patches; cover picker defaults to first option, Keep current applies null, chosen option URL passed to applyCoverUrl; both text+cover applies both; fail cover still applies text; edit new fields validation/save; drawer renders rating/pubdate/comments.
- **Verification:** `npm run test`
- **Dependencies:** U4, U5.

### U7. Settings metadata sources + App auto-fetch wiring

- **Goal:** Source toggles UI and app fetch/auto-fetch integration.
- **Requirements:** R14, R15
- **Files:** `src/lib/components/SettingsSheet.svelte`, `SettingsSheet.test.ts` (new), `src/App.svelte`, `App.test.ts`.
- **Approach:** General tab "Metadata sources" section with two switches calling `api.setMetadataSources` after `api.getSettings`; App uses FetchOutcome in auto-fetch runner; tests mock fetchMetadata returning `{candidates, covers: [], errors: []}`.
- **Test Scenarios:** both toggles render current values; toggling calls setMetadataSources with preserved other value; settings read error shown; App auto-fetch uses outcome candidates/covers and shows filled summary.
- **Verification:** `npm run test`
- **Dependencies:** U4, U6.

### U8. Docs, version 0.6.0, release

- **Goal:** Ship 0.6.0 with all six platform assets.
- **Requirements:** R1–R16 packaging
- **Files:** `Cargo.toml`, `Cargo.lock`, `package.json`, `package-lock.json`, `src-tauri/tauri.conf.json`, `CHANGELOG.md`, `README.md`.
- **Approach:** Bump to 0.6.0; CHANGELOG describes calibre-style pipeline and field diff; README metadata workspace/search/limits (Amazon/Edelweiss excluded); smoke checklist items; merge to main; tag v0.6.0; build Linux bundles/tarball; CI green; attach macOS/Windows artifacts; reinstall Linux copy.
- **Test Scenarios:** all gates; installers under 25 MB; six assets on release.
- **Verification:** Local gates + green CI.
- **Dependencies:** U1–U7.

## Verification Contract

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (new metadata core tests with fixtures).
- `npm test` (metadata/autofetch/MetadataDialog/SettingsSheet/App updated + new tests), `npm run build`.
- Manual smoke on lenovo seeded demo library: fetch a book with both sources on → results list with sources & Has cover/Has summary, diff shows all differing fields, Merge Tags, choose Open Library cover, Apply → book updated (incl. comments/rating/pubdate), details drawer shows new fields; disable Google in Settings → only OL results; disable both → clear error; auto-fetch Activity progress with new fields.
- Release check: six assets, Linux copy reinstalled, config left clean.

## Definition of Done

- R1–R16 true; AE1–AE6 pass as automated tests plus manual smoke.
- Existing library upgrades cleanly; all previous features (imports, activity jobs, trash, search, covers/thumbs, Kindle) unchanged.
- Installers under 25 MB; only the `md-5` crate added (placeholder-cover detection); 0.6.0 tagged and released with all platform assets.
