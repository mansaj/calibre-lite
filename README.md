# Calibre Lite

A small desktop e-book library manager for macOS, Windows and Linux, with one-action
**Send to Kindle**. Rust core, Tauri shell (the OS's own webview — no bundled Chromium or
Qt), Svelte 5 front end.

What it does, and nothing else:

- **Import** EPUB, PDF, DOCX and TXT files (folder or drag-in). Title, author and cover are
  read from the file itself.
- **One entry per book**, carrying every format of that book (EPUB + PDF share a title,
  cover and metadata).
- **Search** by title and author, **open** any book in the OS default reader app.
- **Edit** title, author, series and a tag; **Fetch metadata** from Open Library with a
  Google Books fallback.
- **Send to Kindle** over your own SMTP account: EPUB, PDF, DOCX and TXT only, with the
  file type and size checked before any connection is opened.
- The library is a plain folder. Each book lives in its own directory with its files and an
  app-owned `metadata.json`; the SQLite index in `.calibre-lite/index.sqlite` is only a
  cache and can be rebuilt from the folder.

Not in this app: built-in reader/editor, format conversion, plugins, news recipes, device
drivers, full-text search, custom columns, DRM removal.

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
(`.github/workflows/build.yml`) runs the checks, then builds `.deb`/`.rpm`/AppImage,
`.msi`/NSIS `.exe`, and `.app`/`.dmg` bundles on the three operating systems and uploads
them as artifacts.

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

## Known limits

- PDF covers are placeholders; only embedded title/author are read from PDFs.
- No format conversion: files are stored and sent as-is. Amazon's Send to Kindle accepts
  EPUB, PDF, DOCX and TXT directly.
- Unsigned installers.
