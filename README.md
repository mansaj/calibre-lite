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
- **Select** books (click, Cmd/Ctrl-click, Select all visible), **bulk-edit** series and tag
  (Keep / Set / Clear) across the selection, and **remove** books — their folders move to
  `.calibre-lite/trash/` inside the library for recovery.
- **Sort** by title, author, recently added or series; **filter** by format and tag chips
  (combined with search); a **details panel** shows metadata, each format with its size, and
  the primary file path.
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
**macOS** (Apple Silicon): open the `.dmg`, drag to Applications; unsigned, so right-click → Open
the first time.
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

## Known limits

- PDF covers are placeholders; only embedded title/author are read from PDFs.
- No format conversion: files are stored and sent as-is. Amazon's Send to Kindle accepts
  EPUB, PDF, DOCX and TXT directly.
- Unsigned installers.
- Removed books stay in `<library>/.calibre-lite/trash/<id>-<time>/` until you delete them by
  hand; there is no empty-trash button yet.
- Linux ships `.deb` and `.rpm` only. Tauri's AppImage bundler copies WebKitGTK into the
  image, which produced a 106 MB file and would duplicate the system browser engine; that
  is outside this app's size budget.
