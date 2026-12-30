# Changelog

## 0.11.0 — 2026-12-30 In-app update check and one-click install

- **Settings → General → Updates**: shows the running version, a **Check for updates** button that asks GitHub Releases for the latest version, and when a newer version exists shows its date, release notes under **What's new**, a **Release page** button, and **Install vX**.
- **One-click install**: downloads the right asset for the platform (macOS `.dmg`, Windows NSIS `.exe` / `.msi`, Linux `.tar.gz`), verifies GitHub's SHA-256 digest when provided, refuses unknown download URLs and files over 80 MB, installs in place and relaunches.
  - macOS: mounts the dmg read-only, copies the new app bundle next to the installed one with `ditto`, swaps it with a backup that is restored if the swap or relaunch fails, clears quarantine with `xattr -cr`, opens the new app and exits the old one.
  - Linux: unpacks the tarball and atomically replaces the running binary.
  - Windows: runs the NSIS installer silently (`/S`) or `msiexec /qn`, then relaunches.
- **Library and settings persist across updates**: the app bundle/binary is replaced; `settings.sqlite` (per-user app data folder) and the chosen library folder are untouched.

## 0.10.0 — 2026-12-30 Calibre import uses metadata.db, keeps all authors, merges duplicates

- **Calibre's `metadata.db` is now the source of truth** when importing a calibre library: active books only (stale/orphan folders left by deleted calibre records are skipped), and metadata comes from the database instead of possibly outdated `metadata.opf` files. OPF scanning remains the fallback for libraries without a database.
- **All authors are preserved**: multi-author calibre books now import as `Author One & Author Two` instead of only the first creator (139 books in the test library).
- **Merged title/author fixed**: a trailing ` - Author` matching the record's author is stripped from titles, and bare files with no OPF/embedded metadata split `Title - Author.ext` into title and author instead of leaving both in the title.
- **Duplicate calibre records merge**: when epub/mobi live in separate calibre records with slightly different author formatting (extra initials, reordered co-authors), the records merge into one book with all formats; existing same-title+author merging still applies.
- **Tags, series, publisher, language, pubdate, rating, comments (HTML stripped) and identifiers** are imported from the database columns; cover still comes from `cover.*` beside the formats.

## 0.9.0 — 2026-12-30 Fetch dialog height recovery

- **More diff rows visible**: merged the book context line and Edit/Fetch tabs into one row, tightened dialog padding, rebalanced the diff table columns (checkbox 26 px, Field 92 px, Current 21%, Source 92 px, Suggested gets the rest), and rendered tag suggestions as a two-line comma summary instead of tall chip stacks so several field rows fit at once.
- **Readable source alerts**: provider errors now span the full results pane in a tinted alert card with real Settings/Retry buttons, and transport failures are rewritten in plain language (e.g. `Open Library timed out; try again`) instead of raw strings like `timeout: global`. Source column widened so “Internet Archive” fits.
- **Collapsible cover strip**: the cover picker can be hidden with a **Hide covers** toggle and reopened with **Show covers (N)**, giving the metadata diff the full right pane; Merge moved under the field label to free suggested-column width.
- Covers connect count and Apply total remain explicit (`6 of 6 fields + 1 cover selected` → `Apply selected (7)`).

## 0.8.0 — 2026-12-30 Cover relevance, placeholder fix and dialog polish

- **Covers match the book**: cover candidate collection is now restricted to results whose cleaned title matches the queried title, so fetching "Dune" no longer offers a Dune Messiah cover (and Cover Studio gets the same fix).
- **Coverless cards fixed**: the card placeholder had been overridden by a 96×144 dashed box from the cover picker; it now fills the card with the initial-on-gradient placeholder again.
- **Scroll styling**: thin custom scrollbar styles for the library and dialogs in WebKit builds that honor them, plus compact card spacing.
- **Fetch dialog polish**: compact cover strip and diff rows (more fields visible without scrolling), tag chips carry full-text tooltips, and Google Books API-key errors now include a **Settings** button that closes the dialog and opens Settings.

## 0.7.0 — 2026-12-30 Metadata Studio, Cover Studio and UI Parity

**Metadata editing (calibre three-pane layout)**
- The Edit metadata dialog now mirrors calibre: cover panel on the left (preview, **Change cover…**, **Remove cover**), the field column in the middle in calibre's order, and a Comments panel on the right. Fields gained clear controls: a 5-star **Rating** widget with numeric half-star display and clear, Clear tags, Clear publisher, Clear pubdate, Clear identifiers; tabs are now **Edit metadata** / **Fetch metadata**.

**Cover Studio**
- New **Change cover** dialog: downloads provider covers (Open Library, Internet Archive, Google Books) into a selectable grid with source labels and pixel dimensions alongside the current cover, with **Choose file…** for a local image, **Remove cover**, loading state and compact provider errors.
- New core/service/commands: `fetch_covers`, `apply_cover_file`, `remove_cover`; cover changes apply immediately and show "Cover updated." / "Cover removed." toasts.

**Metadata fetching**
- **Internet Archive** is now a third metadata and cover source (advancedsearch JSON, `archive.org/services/img` covers, identifier `internetarchive`), enabled by default with its own Settings toggle.
- **Google Books API key** setting (masked, never shown after saving, with Clear) raises Google's anonymous daily quota; Google 429 quota errors now fail fast with a clear "add a Google Books API key in Settings" message instead of sleeping through retries.
- Candidate ranking now prioritizes exact title and language match, then cover/field completeness and source order (instead of trusting the source's raw result index); identical provider covers are de-duplicated by content hash.
- Open Library/Internet Archive language lists prefer English (or the first language) instead of the raw first value; Internet Archive "Last, First" creators are normalized to "First Last".
- Cover picker thumbnails load from their provider URL (CSP img-src now allows https images); candidate/comments fields stay unchanged.
- Open Library / Internet Archive subjects are cleaned: BISAC slash headings become their trailing segment, long headings dropped, duplicates removed case-insensitively, capped at 15 tags.
- Fetch dialog rebuilt as two panes: ranked results list (title, author, year, source badges, Has cover/Has summary) on the left, cover strip and a fixed-width diff table on the right; tag values are chips, comments clamp to 4 lines, columns no longer break words mid-letter, source errors are compact with Retry, loading shows a spinner, and the footer is a fixed Close / Apply selected (N) bar.
- Results are no longer hidden below the fold: the cover strip and diff scroll inside the pane and the results list is always visible.

**Dialogs and main window fixes**
- Dialog shell fixed: headers and footers are pinned, bodies scroll inside a `calc(100vh - 32px)` sheet, so Save / Cancel / Apply are never clipped at the 906×508 window size; new `xl` dialog width.
- Main library polish: empty state is vertically centered with one primary action and the header Add button hidden while empty; search field grows to fill the app bar; the toolbar has an explicit **All** format chip, thin scrollbar for the chip strip, labeled sort direction and 36 px hit targets; **Select all** flips to **Clear selection**; the footer count only appears when filtered or batched; grid bottom padding and scrollbar gutter added; Activity button has a tooltip and larger hit area.
- **Fixed Fetch metadata freezing on real results**: tag chips were keyed by tag text, so subjects containing commas ("Fiction, science fiction, general") produced duplicate keys and Svelte aborted rendering, leaving the dialog spinning forever. Tag subjects now split on commas/semicolons in the cleaner and chips are keyed by position; source errors no longer repeat the provider name ("Google Books: Google Books …").
- **Window minimum size** lowered to 760×460 so tiling window managers can give the app a small tile without clipping modal footers at the compositor boundary.
- **Fixed upgrade regression**: opening a library whose index is empty (for example after the 0.6 schema change) now rebuilds from the per-book sidecars instead of showing an empty library.

## 0.6.0 — 2026-12-29 Calibre-grade Metadata Download

**Calibre-style fetch pipeline** (after studying calibre's `metadata/sources` and `gui2/metadata`)
- **Both sources, configurable**: Google Books (v1 API) and Open Library search are queried for every fetch (Settings → General → Metadata sources can disable either); one source failing shows a clear inline alert while the other's results stay usable.
- **Calibre queries and matching**: ISBN drives `isbn:` queries; otherwise title tokens (edition/year brackets and joiners stripped) plus first-author tokens (`Last, First` reordered) are used. Google results with a different ISBN are dropped and non-ISBN results must cover every query token.
- **Ranking and merge**: within each source results sort by same identifier → reliable cover → complete fields → language → exact normalised title → longer comments → source order. Results for the same book across sources merge with calibre's rules: shortest title/publisher and fewest tags, longest authors/series/comments, earliest pubdate, average rating rounded to a half star, union of identifiers and sources, per-field source attribution. Up to 10 ranked results stay separate.
- **Fields**: new **Rating** (0–5), **Pubdate** (YYYY / YYYY-MM / YYYY-MM-DD, syncs Year), **Comments** (plain text, HTML stripped) and **Identifiers** (`isbn`, `google`, `openlibrary`, `openlibrary_edition`). Calibre/EPUB extraction fills rating (calibre 0–10 → 0–5), descriptions, identifiers and full dates; sidecars and the index cache migrate transparently.
- **Results list**: every candidate shows title, author, published date, source badges, and **Has cover / Has summary** flags like calibre's results view; selecting a result swaps the diff and covers.
- **Diff in calibre's field order**: Title, Authors, Series, Tags, Rating, Publisher, Pubdate, Identifiers, Languages, Comments. Each row shows current, suggested and source; differing fields are checked by default (untick to keep the current value); Tags/Identifiers/Comments offer **Merge** with the existing value.
- **Cover picker**: current cover plus every downloaded cover (Open Library by cover id, edition and ISBN; Google Books zoom-0) validated ≥50×50, dummy Google placeholder images rejected, previewed and sorted by resolution with pixel dimensions; pick one or keep current.
- **Auto-fetch** now fills every empty field (series, rating, pubdate, comments, identifiers, …) and applies the best cover option.

Notes: Amazon and Edelweiss sources from calibre are not included (they need a browser/anti-bot worker); multi-author results are stored as calibre's display string (`A & B`). Adds `md-5` for placeholder-cover detection.

## 0.5.0 — 2026-12-29 Library at Scale, Background Activity and Trash

**Fixes and transparency**
- **Import feedback**: a blocking overlay (“Importing N files…”) with a spinner appears while an import runs, the Add books button is disabled and repeated clicks/drops are ignored until it finishes.
- **Metadata fetch rate limits**: search requests to the same host are paced (~1 request per 1.1 s), HTTP 429/503 responses are retried up to 3 times honoring `Retry-After` with exponential backoff, Google Books stays the fallback only when Open Library is empty, and persistent limiting reports a readable message instead of a raw 429.
- **Activity panel** in the app bar (badge + spinner while jobs run): import jobs, watch-folder imports and failures, and **auto-fetch as a real background job** with a progress bar (“4 of 12 — Title”), per-book error list and an applied/skipped/failed summary. Auto-fetch no longer blocks imports (the backend stops fetching inline) and still fills only empty fields for unknown-author imports.
- **Watch folder transparency**: successful imports create an Activity entry naming the books; failed polls emit an error shown under a deduplicated “Watch folder import failed” job (retrying every 5 s) instead of failing silently.

**Performance, search and organization**
- **Cover thumbnails**: covers are decoded once into 480 px JPEG thumbnails cached in `.calibre-lite/thumbs/` (fingerprinted by size+mtime, old files pruned, safe fallback for corrupt/oversized images); the UI no longer ships full-size base64 images.
- **Progressive grid**: 60-card batches with an intersection sentinel plus a “Show more books” button, “Showing X of Y”, reset on any query/filter/sort change.
- **Search language**: plain terms match every metadata field; `title:`, `author:`, `series:`, `tag:`, `publisher:`, `language:`, `isbn:`, `year:`, `format:`/`ext:` operators, quoted phrases, and `is:no-cover | no-year | unknown-author | no-tags | no-series | no-isbn` gap filters; shortcut sheet lists examples.
- **Sort and facets**: Year sort (missing last), Series sort respects `series_index` (missing index last), Series filter chips in the toolbar, Clear filters resets query + formats + tags + series, no-results shows the active query.
- **Trash view**: new `list_trash` / `restore_trash` / `empty_trash` core, service and command API with trash manifests (book id, timestamp, reason removed/merged) and legacy folder fallback; overflow menu **Trash…** lists entries with formats/size/date, restores them (original id or `<id>-rN` when occupied), and permanently empties Trash only after an explicit confirmation.

## 0.4.0 — 2026-12-29 Studio UI and Metadata Workspace

- **New look, same library**: token-based design system (light + dark) with bundled Lora/Raleway fonts, one app bar (wordmark, `/` search, **Add books** split menu, overflow menu), a single contextual toolbar, 2:3 card grid with hover quick actions, a details drawer shown only for a single selected book, toast success notices and persistent dismissible error alerts, skeleton loading, and a restyled two-path first-run screen.
- **Accessible dialogs everywhere**: one `Dialog` primitive with focus move/trap, Escape close, focus return, `aria-modal`; Settings now has General + Kindle tabs; keyboard shortcuts (`/`, `Esc`, `⌘/Ctrl+A`, `⌘/Ctrl+E`, `⌘/Ctrl+O`, `?`).
- **Richer book metadata**: `tags` list (migrating the old single tag), series index, year, publisher, language and ISBN; EPUB/DOCX/PDF/calibre import and Open Library/Google Books suggestions fill the new fields; the index cache is rebuilt transparently on schema change.
- **Metadata workspace**: one dialog for editing all fields with validation, tag chips and unsaved-change guard; **Suggestions** shows a per-field compare table (current vs suggested) with opt-in checkboxes — only empty fields are pre-checked — plus an opt-in cover row; Apply sends only the ticked fields.
- **Bulk metadata review**: select several books → Fetch metadata walks the selection with "Metadata review · n of m", Apply & next / Skip / Stop; auto-fetch on import now fills empty fields only.
- Window minimum size 900×600; installers remain under 25 MB.

## 0.3.3 — 2026-12-29

Review follow-up fixes.

- **Watch folder**: files are imported one at a time, so one corrupt book can no longer
  block or livelock the valid ones; only successfully imported files are marked seen.
- **Watch folder seen state**: a missing `watch-seen.json` no longer skips the files already
  sitting in the watched folder; they are imported (merged) once and recorded.
- **EPUB→MOBI**: OPF hrefs are percent-decoded (chapters/images with spaces or non-ASCII names
  convert now), and named HTML entities like `&nbsp;` are rewritten so a chapter no longer
  truncates at the first one. Chapter XML entries are capped at 4 MB.
- **Find duplicates**: group labels stay correct when groups merge (`same file` wins over
  `same title`).
- **Duplicates dialog**: the chosen "keep" book is keyed by the group, so a merge that shifts
  the list can no longer send a stale id; Merge is disabled while running.
- **Rebuild index** runs in one SQLite transaction.
- **Import from Calibre**: source is checked with a cheap folder scan before the destination
  is created (no double metadata/cover pass), and a destination created for an import that
  ends up importing nothing is removed.
- **Folder import notice** now reads "Imported books from the folder." instead of
  "…; 0 files."; default calibre destination handles drive roots (`C:\`).
- Removed the unused `list_kindle_devices` command (frontend already dropped it).
- Tests: 97 Rust, 78 Vitest, all offline.

## 0.3.2 — 2026-12-29

Bugfix release.

- **Watch folder**: seen files are remembered across restarts, so editing a book after it
  was imported is not overwritten on the next launch. Files dropped while the app was closed
  still import. macOS `._*` AppleDouble files are ignored, so a real book next to one is
  still imported.
- **Import from Calibre**: Windows paths work for the default destination. A stray book file
  at the library root is not treated as the library itself.
- **Find duplicates**: entries with the same title are grouped only when authors are equal
  or unknown; `A` is no longer treated as matching `Aaron`.
- **Send via USB**: a same-name file already on the Kindle is treated as copied only when
  the bytes match.
- Library open shows the grid before covers finish loading. Auto-fetch on import no longer
  holds the library lock during HTTP.
- An empty Calibre import no longer leaves a leftover destination folder.
- Tests: 94 Rust, 78 Vitest, all offline.

## 0.3.1 — 2026-12-29

- **Import from Calibre flow fixed**: one folder picker (with a title) opens a confirmation
  dialog showing the calibre folder and the new library destination (default
  `<calibre folder>/../Calibre Lite Library`, editable or choosable with a second picker).
  Errors (no books found, destination inside the calibre folder) are shown inside that dialog
  instead of silently closing.
- Importing 0 books is now an error instead of opening an empty library.
- The new library folder may not be inside the calibre library folder.
- Setup path cards are centered.

## 0.3.0 — 2026-12-29

Metadata, covers, migration and device paths.

- **Covers in metadata fetch**: candidates carry a cover URL and an inlined preview; applying
  applies title/author and (when **Replace cover** is ticked, default on) downloads the cover
  to `cover.<ext>` replacing an old differently typed one. Cover failures leave the text
  update and report "cover skipped".
- **Auto-fetch on import** (Settings, off by default): new books with author "Unknown author"
  get their top candidate applied with its cover.
- **Import from Calibre**: the first-run screen offers two paths — **Import from Calibre**
  (reads `metadata.opf` title/author/series/first subject and `cover.*`, copies book files)
  or **Start a new library**.
- **Duplicates**: Find duplicates groups entries by identical file bytes or same title with
  matching authors; merge moves missing formats and cover into the kept book and trashes the rest.
- **Watch folder** (Settings): a chosen folder is polled every 5s; new or changed book files
  import automatically and the grid refreshes.
- **Send via USB** (book details): copies a Kindle-readable format into a mounted Kindle's
  `documents` folder; identical file is a no-op, a different same-name file is refused.
- **Convert for Kindle (MOBI)** (book details): minimal EPUB→MOBI6 conversion (text + images,
  no CSS/TOC) attached as a `.mobi` format.
- Tests: 89 Rust, 76 Vitest, all offline.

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
