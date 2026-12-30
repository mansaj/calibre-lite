# Calibre Lite 0.7.0 — Metadata Studio parity plan

Date: 2026-12-30 03:00
Goal: close the remaining metadata/cover UI parity gaps with calibre, fix the dialog sizing/overflow bugs, and release 0.7.0.

## Units
1. **Dialog shell + geometry** — pinned header/footer, `height: min(calc(100vh - 32px))`-style containment via `.sheet.size-xl`, fixed-body mode for MetadataDialog, lowered Tauri min window height to 460 so Hyprland tiles are not clipped by the compositor.
2. **Calibre three-pane Edit metadata** — cover panel (preview, Change cover…, Remove cover), field column in calibre's FIELD_ORDER with 5-star Rating + numeric input, Clear buttons per field, Comments panel on the right, Edit/Fetch tabs.
3. **Cover Studio** — `CoverDialog` grid of provider covers (Open Library, Internet Archive, Google Books) with dimensions, Choose file…, Remove cover, loading and per-source errors; backend `fetch_covers` / `apply_cover_file` / `remove_cover`; App toast + cover cache refresh.
4. **Fetch metadata two-pane dialog** — results list (ranked, source badges, Has cover/summary), compact cover strip, fixed-width diff table (FIELD/CURRENT/SUGGESTED/SOURCE, chips for tags, clamped comments), fixed footer Close + Apply selected (N), source alerts with Retry, spinner loading state.
5. **Sources parity** — Internet Archive as a third source + covers, Google Books API key setting (masked, Clear), Open Library/IA subject cleanup (slash headings + comma splitting + dedupe + cap), language preference for English, IA `Last, First` author normalization, identical cover de-duplication by md5, candidate ranking (title > language > cover/all-fields > source order > search index).
6. **Main library polish** — empty state centered with one primary action, search fills bar, All format chip, scrollable chip strip, Select all toggles to Clear selection, footer count only when filtered/batched, grid bottom padding/scrollbar gutter, Activity tooltip/hit area; rebuild index from sidecars when sqlite index is missing/empty (upgrade regression).
7. **Bug fixes found in live audit** — Svelte duplicate-key crash when comma-separated subjects produced repeated tag chips; Google error prefix duplication; cover thumbnails now load remote cover URLs under a CSP that permits https images.

## Key decisions
- Cover picker sends provider image URLs (not base64 previews) to keep IPC responses compact; dimensions are still decoded server-side to rank by area.
- Metadata dialog layout uses fixed grid rows (`minmax(0, 1fr)`) so only the diff table / field column scroll while header/footer stay pinned.
- Keep metadata responses < 8 KiB where practical (10 candidates + cover URLs ~12 KB currently verified; see follow-up).
- No versions bumped beyond 0.7.0; size budget unchanged (deb/rpm ~9 MB, app binary ~21 MB).

## Verification
- `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` (run before release).
- `npx vitest run` (frontend, mocked Tauri API).
- Live smoke on seeded demo library at 906×508: Edit metadata (panels/footer), Fetch metadata (populated rows/covers/diff), CoverDialog (provider covers), main grid polish, index rebuild after deleting `index.sqlite`.
- `bash scripts/check-size.sh`.
