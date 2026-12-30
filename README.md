# Calibre Lite

A small desktop e-book library manager for macOS, Windows and Linux, with one-action
**Send to Kindle**. Rust core, Tauri shell (the OS's own webview — no bundled Chromium or
Qt), Svelte 5 front end.

What it does, and nothing else:

- **Import** EPUB, PDF, DOCX and TXT files via the file picker, a folder (scanned recursively),
  or by dropping files on the window. Title, author and cover are read from the file itself.
- **One entry per book**, carrying every format of that book (EPUB + PDF share a title,
  cover and metadata).
- **Search** by title and author; **double-click** a book to open it in the OS default reader
  app.
- **Metadata workspace**: edit title, authors, series + index, tags (chips), year, rating,
  pubdate, comments, publisher, language, ISBN and identifiers, with validation. **Fetch
  metadata** uses a calibre-style download: Google Books and Open Library are both queried
  (tokens/queries built like calibre, results validated, ranked within each source and
  merged field by field across sources), a results list shows source badges and Has
  cover/Has summary, then a compare table in calibre's field order (Title, Authors, Series,
  Tags, Rating, Publisher, Pubdate, Identifiers, Languages, Comments) shows current vs
  suggested with per-field source labels. Differing fields are checked by default; Merge
  combines tags, identifiers or comments; the cover picker offers the current cover plus
  each source's cover sorted by resolution. Bulk selection reviews books one at a time
  (Apply & next / Skip). The Edit dialog uses calibre's three-pane layout — cover panel
  (Change cover…, Remove cover), fields with clear controls and a 5-star rating widget,
  and a Comments panel — while **Change cover** opens the Cover Studio grid with provider
  covers, local image files and cover removal. Optional **auto-fetch** fills every empty field and the best cover
  for "Unknown author" imports only, as a background job with live progress and per-book
  errors in the **Activity** panel. Requests are paced (~1/s per host) and retry 429/503
  with backoff; Settings → General → **Metadata sources** toggles Google Books and Open
  Library.
- **Activity panel** (app bar icon + badge): import, watch-folder and auto-fetch jobs with
  progress bars, current title, error lists and a Clear finished action; watch-folder poll
  failures are reported and deduplicated. Imports show a blocking overlay and cannot be
  started twice.
- **Fast on big libraries**: covers are served as cached 480 px JPEG thumbnails; the grid
  renders 60-card batches with "Show more books" and a "Showing X of Y" count.
- **Trash view**: overflow menu → Trash… lists removed books and merged duplicates, lets you
  restore a book (or restore under a free id) and permanently empty Trash after a confirmation.
- **Search & sort**: plain search matches all metadata fields; operators `title:`, `author:`,
  `series:`, `tag:`, `publisher:`, `language:`, `isbn:`, `year:`, `format:` and gap filters
  `is:no-cover`, `is:no-year`, `is:unknown-author`, `is:no-tags`, `is:no-series`, `is:no-isbn`
  (quote values with spaces). Sort by Year and by Series index; filter by Format, Tag and
  Series chips.
- **In-app updates**: Settings → General → Updates checks GitHub Releases and, when a newer version is available, offers **Install vX** — downloads the platform asset, verifies its SHA-256 digest, replaces the app and relaunches. Your library and settings stay where they are.
- **Import from Calibre**: the first-run screen has two paths — **Import from Calibre** (reads
  calibre's `metadata.db` for active books and all authors/tags/series/identifiers, plus
  `cover.*`; falls back to `metadata.opf` when there is no database) or **Start a new library**.
- **Find duplicates** and merge entries (formats, cover, empty series/tag; merged entries go
  to the library trash).
- **Watch folder** in Settings: new book files dropped into it are imported automatically.
- **Send via USB** copies a book file into a mounted Kindle's `documents` folder; **Convert
  for Kindle (MOBI)** makes a minimal EPUB→MOBI copy (text + images, no CSS/TOC).
- **Select** books (click, Cmd/Ctrl-click, Select all visible), **bulk-edit** series and tag
  (Keep / Set / Clear) across the selection, and **remove** books — their folders move to
  `.calibre-lite/trash/` inside the library for recovery.
- **Sort** by title, author, recently added or series; **filter** by format and tag chips
  (combined with search); a **details drawer** shows metadata, each format with its size, and
  the primary file path. Keyboard shortcuts: `/` search, `?` list, `⌘/Ctrl+A` select visible,
  `⌘/Ctrl+E` edit metadata, `⌘/Ctrl+O` add books, `Esc` closes/clears.
- **Edit** title, author, series and a tag; **Fetch metadata** from Open Library with a
  Google Books fallback.
- **Send to Kindle** over your own SMTP account: EPUB, PDF, DOCX and TXT only, with the
  file type and size checked before any connection is opened.
- The library is a plain folder. Each book lives in its own directory with its files and an
  app-owned `metadata.json`; the SQLite index in `.calibre-lite/index.sqlite` is only a
  cache and can be rebuilt from the folder.

Not in this app: built-in reader/editor, format conversion, plugins, news recipes, device
drivers, full-text search, custom columns, DRM removal.

## Install

Release page: https://github.com/mansaj/calibre-lite/releases

**Linux — Arch, Omarchy, or any distro without .deb/.rpm**: download
`calibre-lite-0.2.0-x86_64-linux.tar.gz`, unpack and run the user installer (no sudo, no
system package needed):

```bash
tar -xzf calibre-lite-0.2.0-x86_64-linux.tar.gz
./calibre-lite-0.2.0/install-linux-user.sh
```

That installs `~/.local/bin/calibre-lite`, icons under `~/.local/share/icons/hicolor`, and a
launcher entry (`~/.local/share/applications/calibre-lite.desktop`). Open **Calibre Lite** from
your app launcher or run `calibre-lite`.

**Debian/Ubuntu**: `sudo apt install ./Calibre.Lite_0.2.0_amd64.deb`
**Fedora/openSUSE**: `sudo rpm -i Calibre.Lite-0.2.0-1.x86_64.rpm`
**macOS** (Apple Silicon): open the `.dmg`, drag **Calibre Lite** to Applications. Builds are
unsigned/not notarized yet, so macOS quarantines the download. After the first launch is blocked
("damaged" or "cannot be verified"), clear the quarantine flag once:

```bash
xattr -cr "/Applications/Calibre Lite.app"
open "/Applications/Calibre Lite.app"
```

Then click **Open** if macOS still asks. (Remove and re-run this after installing a new `.dmg`.)
**Windows**: run the `.msi` or the `setup.exe`.

## Development

Prerequisites:

- Rust stable (`rustup`)
- Node 20+ and npm
- Linux only: `webkit2gtk-4.1`, `gtk3`, `libsoup-3.0`, `librsvg`, `libayatana-appindicator`
  development packages (plus `libxdo` for the opener plugin)

```bash
npm install
npm run tauri dev      # run the desktop app
```

## Tests and checks

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm test               # Vitest: UI components and App flows with mocked Tauri commands
npm run build          # front-end production build
```

All Rust tests and all UI tests run offline: metadata JSON is recorded fixtures and SMTP is
an in-process recording mailer. Nothing in the test suite touches the network or a real
keychain.

## Building installers

```bash
npm run tauri build
LIMIT_MB=25 bash scripts/check-size.sh
```

`scripts/check-size.sh` fails if any installer is over 25 MB. GitHub Actions
(`.github/workflows/build.yml`) runs the checks, then builds `.deb`/`.rpm`,
`.msi`/NSIS `.exe`, and `.app`/`.dmg` bundles on the three operating systems and uploads
them as artifacts (Linux `ubuntu-24.04`, Windows `windows-latest`, macOS `macos-15`).

Builds are unsigned: on macOS, right-click the app and choose **Open** the first time.
Apple notarization and Windows code signing are follow-up work.

## Send to Kindle setup

1. In Amazon's *Send to Kindle* settings, add your sender address to the approved personal
   document e-mail list.
2. In the app, enter your `@kindle.com` address and your mail provider's SMTP host, port,
   username and app password (Gmail requires an app password with 2-Step Verification on).
3. The password is stored in the OS keychain; the other settings go to the app config
   directory. Deleting the app config re-triggers setup without touching your library.

## Layout

```text
crates/core/      library, index, metadata extraction, metadata fetch, Kindle gates (no GUI deps)
src-tauri/        Tauri commands, service layer, bundling config
src/              Svelte front end (App.svelte, lib/components, lib/filter.ts, lib/api.ts)
tests/fixtures/   tiny EPUB/PDF/DOCX/TXT samples used by the Rust tests
scripts/          fixture and icon generators, installer size gate
docs/plans/       the product and implementation plan behind this release
```

## Manual smoke checklist (run on each OS before a release)

1. Fresh launch (no app config): the "Choose your library folder" screen appears.
2. Pick an empty folder: the empty library with "Import books" / "Import folder" appears.
3. Import (or drop) `tests/fixtures/sample.epub` and `tests/fixtures/same.pdf`: one card appears
   with two format badges and the cover image.
4. Double-click the card: the EPUB opens in the OS default reader.
5. Edit the title and clear a series/tag: the change sticks after restarting the app.
6. Fetch metadata: candidates from Open Library appear (or the error is readable).
7. Send to Kindle with a real Kindle address and SMTP app password: the book arrives; a wrong
   password shows "SMTP authentication failed" without credentials.
8. Import a `.mobi`: Send to Kindle refuses it immediately with the accepted-formats message.
9. Cmd/Ctrl-click two books: the toolbar shows "2 selected" and the per-card Send to Kindle
   buttons disable; clicking a single book shows its details panel with formats and path.
10. Filter with a format chip and a tag chip, combine with search; clear the filters.
11. Select two books → Edit → set tag "sci-fi" and Clear series → both update and the change
    survives a restart.
12. Select a book → Remove → confirm: the card disappears and its folder is under
    `.calibre-lite/trash/` in the library folder.
13. Fetch metadata: candidates show cover previews; unticking Replace cover applies text only.
14. Settings → toggle auto-fetch, drop a PDF with unknown author → notice reports filled count.
15. First-run: Import from Calibre → pick the calibre library folder → the dialog offers a
    new library folder next to it (editable / Choose another folder…) → Import → books, series
    and covers land in the chosen new library folder.
16. Find duplicates on two entries with the same title → merge → one entry keeps both formats.
    Same title with unrelated authors (`A` vs `Aaron`) stays ungrouped.
17. Settings → Watch folder → drop an EPUB into it → book appears within ~5 seconds.
    Edit that book's title, restart the app: the edited title is kept.
18. Select a book → Convert for Kindle (MOBI) → a MOBI badge appears; Send via USB copies the
    file to a mounted Kindle's `documents` folder (or reports that no Kindle is connected).
19. Launch: app bar shows wordmark, search with `/` hint, **Add books** split menu and the
    overflow menu (Find duplicates, Settings); the grid has 2:3 covers, skeleton load, hover
    quick actions; selecting one book shows the details drawer, selecting two hides it.
20. Every dialog moves focus inside, traps Tab, closes on Esc and returns focus; a failed save
    keeps the typed values and shows a dismissible error alert; success shows a 4 s toast.
21. Edit metadata: add/remove tag chips, set series index/year/publisher/language/ISBN, clear a
    field (sends null), invalid year shows an inline error; Save sends only changed fields.
22. Fetch metadata: suggestion rows show Current vs Suggested; only empty fields are pre-checked;
    untick one field + untick Replace cover → only the rest applies. Select 2+ books → Fetch
    metadata → review queue with Apply & next / Skip and a final Applied/skipped toast.
23. Old 0.3.x library with a single `tag` opens with it as the first tag chip; the sidecar is
    rewritten with `tags` on the next save. Keyboard pass: `?` sheet, Ctrl/Cmd+A, Ctrl/Cmd+E,
    `/` search focus, Esc closes dialog before clearing selection.
24. Import a large EPUB: a blocking “Importing…” overlay appears, Add books shows Working… and
    is disabled, a second click/drop does nothing; the overlay clears when the import ends.
25. Settings → auto-fetch on; import a PDF with unknown author: the book appears immediately
    and the Activity panel shows “Auto-fetching metadata” with a progress bar, the current
    title and a final “Filled 1 of 1 book” summary; failures list the book and reason under
    “Needs attention”. Backend auto-fetch tests confirm imports never fetch inline.
26. Watch folder: drop an EPUB into the watched folder → Activity shows “Watch folder import”
    with the title; move a corrupt file in → “Watch folder import failed” with the error and
    “Still failing” on repeat (one deduplicated job, not a new job every 5 s).
27. Search tips: `tag:fiction`, `series:dune`, `author:"Ada Author"`, `year:1965`,
    `format:epub`, `is:no-cover`; plain terms hit title/author/tags/series/publisher/ISBN.
    Series chips filter; Sort → Year and Sort → Series (#1 before #2, missing last).
28. Cover thumbnails: `.calibre-lite/thumbs/` fills with small JPEGs on first view; second
    launch is fast; a 150-book view shows 60 cards and “Showing 60 of 150”, Show more loads 60
    more; changing the search resets to 60.
29. Remove a book → toast “Removed 1 book to Trash.” → More actions → Trash… → Restore puts
    it back; Trash… → Empty trash… asks “Permanently delete N items?” before deleting.
30. Fetch several books in a row quickly: pauses between requests, transient 429s retry
    automatically, and a lasting limit shows “rate limiting requests; try again in a moment”.

31. Fetch metadata with both sources enabled: results list shows source badges and Has
    cover/Has summary flags; the diff lists calibre fields with source labels; untick a row
    to keep the current value; Merge on Tags produces the union.
32. Cover picker: current cover + one tile per source cover with dimensions; pick a
    non-default tile and apply → cover changes; pick Keep current → text still applies.
33. Settings → General → Metadata sources: turn off Google Books, fetch again → only Open
    Library results/covers; turn both off → fetch shows “enable a metadata source in Settings”.
34. Stop one source (e.g. block network to Google): the dialog shows an inline alert for
    that source while Open Library results and covers remain usable.
35. Edit Rating 4.5, Pubdate 1921-05-01, Comments, Identifiers `google: g1, isbn: …` → Save
    persists, Year becomes 1921, the details drawer shows Rating/Pubdate/Comments.
36. Invalid edit values: Rating 7 and Pubdate `20-1` show inline errors and block Save.
37. Auto-fetch an unknown-author import: Activity fills author, series, rating, pubdate,
    comments, identifiers and applies the highest-resolution cover option.
38. Calibre import of a book whose metadata.opf has description/rating/identifiers: imported
    Comments have tags stripped, Rating is halved from calibre's 0–10 scale, Identifiers include google/openlibrary.

39. Open Edit metadata on a 906×508 window: cover panel, Star rating, Comments pane and the
    Save/Cancel footer are all fully visible without clipping; Change cover opens Cover Studio.
40. Cover Studio: provider covers load with dimensions; pick one → Use cover → toast “Cover
    updated.”; Choose file → image applied; Remove cover → placeholder and “Cover removed.”.
41. Fetch metadata: spinner while searching; results list left, cover strip + diff right; tags
    are chips, comments clamped; source alerts have Retry; only Close + Apply selected in footer.
42. Settings → Metadata sources has Google Books, Open Library, Internet Archive; entering a key
    saves it masked; Clear removes it; Google 429 shows the “add a Google Books API key” message.
43. Internet Archive: fetch a book with only IA enabled → result + IA cover appears.
44. Delete `.calibre-lite/index.sqlite` in a library folder, reopen → books reappear from sidecars.
45. Empty library: empty state centered, one primary action, no header Add button; toolbar shows
    All format chip, Select all toggles to Clear selection, no footer count when unfiltered.
46. Main grid at 906×508: bottom padding and visible scrollbar; 6th book scrolls into view.

## Known limits

- PDF covers are placeholders; title, author, subject/keywords tags and creation year are read from PDFs.
- No format conversion: files are stored and sent as-is. Amazon's Send to Kindle accepts
  EPUB, PDF, DOCX and TXT directly.
- Unsigned installers.
- Removed or merged books stay in `<library>/.calibre-lite/trash/` until you restore them or
  empty Trash from the Trash dialog (permanent deletion requires confirmation).
- Thumbnails are generated lazily on first view and cached; the very first view of a large
  library pays a one-time decode cost per cover.
- Bibliographic fetches are paced to respect source rate limits, so a bulk review of many
  books takes several seconds per book (progress is visible in the dialog and Activity).
- Metadata sources are Google Books, Open Library and Internet Archive. Calibre's Amazon and
  Edelweiss sources are not included because they require a browser/anti-bot worker; multi-author
  values are stored as calibre's display string (`A & B`) and a book has one language value.
- Fetch metadata lists the top 10 ranked candidates and up to 5 cover options; cover candidates are
  limited to exact title matches so sequels do not leak covers into the picker. Thumbnails load
  directly from provider URLs (https images), and tag subjects are split on commas/semicolons into
  individual tags with a 15-tag cap.
- Linux builds link WebKitGTK 4.1 (`webkit2gtk-4.1` on Arch, `libwebkit2gtk-4.1-0` on Debian/Ubuntu).
- Google Books' anonymous daily quota can be exhausted; set a Google Books API key in Settings →
  General → Metadata sources (or rely on Open Library and Internet Archive).
- Convert for Kindle is a minimal EPUB→MOBI6 writer (text and images; no CSS, no navigation TOC).
- Watch folders are polled every 5 seconds while the app is open (no background service).
- USB send looks for a mounted Kindle volume (a `documents` folder plus a `system` folder or
  "Kindle" in the volume name); no Kindle found is reported as an error.
- Linux ships `.deb` and `.rpm` only. Tauri's AppImage bundler copies WebKitGTK into the
  image, which produced a 106 MB file and would duplicate the system browser engine; that
  is outside this app's size budget.
