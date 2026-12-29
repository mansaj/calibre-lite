---
title: Calibre Lite - Plan
type: feat
date: 2026-12-29
topic: calibre-lite
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-brainstorm
execution: code
---

# Calibre Lite - Plan

## Goal Capsule

- **Objective:** A small desktop app on macOS, Windows and Linux that turns a folder of e-books into a tidy, searchable library and sends any book to a Kindle in one action — installs in seconds, with no bundled browser engine and no plugin framework.
- **Product authority:** This plan defines the product. A built-in reader/editor, a conversion engine and a plugin system are outside its scope and named here only to be excluded.
- **Open blockers:** One product fork remains (R6 / Outstanding Questions): whether one library entry can hold multiple formats of the same book.
- **Next step:** `ce-plan` turns these requirements into implementation units.

## Product Contract

### Summary

Calibre Lite is a three-OS desktop library manager reduced to its two jobs: keep a clean library of books, and send a book to your Kindle. Everything else calibre does is out of v1.

### Problem Frame

calibre has accumulated twenty years of surface: a bundled Qt runtime including Chromium, a conversion matrix for dead formats, an editor, a viewer, a device-driver zoo, plugins, news recipes, a content server. Someone who wants "put my EPUBs somewhere tidy and push one to my Kindle" pays for all of it in install size, UI complexity and mental model. Meanwhile modern Kindles accept EPUB directly, and every OS now ships a usable reader, so much of why calibre existed has dissolved.

### Key Decisions

- **No built-in reader or editor.** Books open in the OS default reader application; this removes the biggest dependency (a bundled browser engine) and the two largest secondary surfaces. Governs R4, R11.
- **No general conversion engine in v1.** Send-to-Kindle accepts EPUB, PDF, DOCX and TXT directly, so conversion is not on the critical path. Governs R9.
- **The library is plain files plus a rebuildable index.** Every book stays an ordinary file in an ordinary folder; deleting the index loses nothing. Governs R5.
- **"Native on all three OSes" means a small native binary per OS, not a bundled runtime.** UI uses the OS's own webview where needed; there is no Chromium or Qt shipped with the app. Governs R10.
- **Send to Kindle goes through the user's own mail account.** The app stores the user's @kindle.com address and SMTP settings and sends the file as an attachment; no Amazon API or account linking. Governs R7, R8.

### Requirements

**Import and metadata**

- R1. The app imports books from a chosen folder or drag-and-drop, copies the file into its library folder, and records title, author, cover and format read from the file itself.
- R2. A single "Fetch metadata" action on a book queries an open bibliographic source and shows the top match for the user to accept; import itself makes no network request.
- R3. The user can edit title, author, series and a free-form tag on any book. There are no custom columns and no bulk editor.

**Library**

- R4. The library is a searchable list or grid by title and author with covers; double-clicking a book opens its file in the OS default reader application.
- R5. The library folder is a plain directory of book files; the app's index can be rebuilt from that folder without loss of the user's data.
- R6. One library entry represents one book and may carry more than one file format for that book (for example EPUB and PDF) under one title, author and cover. (Open — see Outstanding Questions.)

**Send to Kindle**

- R7. Selecting a book and choosing "Send to Kindle" emails the book file to the user's configured Kindle address from the user's own SMTP account.
- R8. The first send asks for the @kindle.com address and SMTP settings, remembers them across restarts, and shows the success or failure of every send in the app.
- R9. Send to Kindle accepts EPUB, PDF, DOCX and TXT files and refuses any other format before sending, telling the user what Kindle accepts.

**Native packaging**

- R10. Native builds for macOS, Windows and Linux, each under 25 MB installed with no bundled Chromium or Qt runtime, and with the same feature set on all three.
- R11. First launch creates or selects a library folder and shows an empty library with a single import prompt; there is no setup wizard beyond the optional Kindle settings.

### Key Flows

- F1. First run and import
  - **Trigger:** The user opens the app for the first time.
  - **Steps:** App creates or selects a library folder → user drops files in → app reads embedded metadata and covers → library list appears.
  - **Outcome:** Books are visible with title, author and cover, and their files live in the library folder.
- F2. First send to Kindle
  - **Trigger:** The user clicks Send to Kindle on a book with no Kindle address or SMTP settings stored yet.
  - **Steps:** Settings sheet opens → user enters @kindle.com address and SMTP host, user and password → app validates the SMTP connection → app sends the book as an attachment → app reports the result.
  - **Outcome:** The book arrives in the user's Kindle Personal Documents library, and the settings are saved for later sends.

### Acceptance Examples

- AE1. Covers R1, R4. **Given** an empty library, **when** the user drops three EPUB files into the app, **then** three entries appear with embedded titles, authors and covers, and double-clicking one opens it in the OS default reader application.
- AE2. Covers R9. **Given** a MOBI file is in the library, **when** the user clicks Send to Kindle, **then** the app does not send it and states that Kindle accepts EPUB, PDF, DOCX and TXT.
- AE3. Covers R8. **Given** the stored SMTP password is wrong, **when** the user sends a book, **then** the app shows the error and leaves the book marked unsent.

### Scope Boundaries

Outside this product's identity, in v1 and later: built-in reader and editor, general format conversion, plugin system, news recipes and catalog, content server, device drivers, full-text search, virtual libraries, custom columns, bulk metadata editing, and DRM removal.

Deferred for later, revisit only on request: on-demand conversion (for example DOCX or HTML to EPUB), USB copy to a connected Kindle, duplicate detection, and cloud sync.

### Dependencies / Assumptions

- Kindle Personal Documents still accepts EPUB, PDF, DOCX and TXT by email to an @kindle.com address, and MOBI is no longer accepted; confirm against Amazon's current documentation before building R9.
- The user's mail provider permits SMTP with app passwords.
- "Native" here means a native binary per OS whose UI runs in the OS webview (WebView2, WKWebView, WebKitGTK). Wants OS-native widgets instead would change the UI layer, not these requirements.

### Outstanding Questions

- Resolve before planning: Does one book entry hold multiple formats of the same book, or is every file its own entry? (Recommendation: one entry per book with formats listed on it, as R6 states.)
- Deferred to planning: which bibliographic source(s) to query and in what order; the exact SMTP settings UI; where the index file lives.

### Sources / Research

- calibre (github.com/kovidgoyal/calibre, GPL-3, Python + Qt with bundled Chromium) — the product being stripped; codebase measured today: ~35 MB Python, ~6 MB C, ~1 MB C++.
- Amazon Send to Kindle supported formats (EPUB, PDF, DOCX, TXT; MOBI dropped) — verify at build time.
- ce-brainstorm, EveryInc/compound-engineering-plugin v3.43.0.
