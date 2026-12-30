# Calibre Lite 0.8.0 — cover relevance + UI polish plan

Date: 2026-12-30 08:45
Trigger: post-0.7 audit on the live app (760×517 and 946×508) plus ui-ux-pro-max check.

## Findings
- Cover picker offered a *Dune Messiah* cover when fetching *Dune* because cover candidates were collected from every validated result (sequels share a title token).
- Coverless library cards showed a tiny dashed placeholder box: a later `.cover-placeholder` rule for the cover picker leaked onto `.card .cover`.
- Main library clips its sixth card at 508 px height; WebKitGTK overlay scrollbars stay hidden until scroll.
- Fetch diff shows only one row at 508 px height; tag chips had no tooltip for truncated labels.
- Google Books quota errors tell users to add an API key in Settings without a direct path.

## Changes
- Core: scope `collect_cover_options` to results whose cleaned title equals the queried title; fall back to all results only when no exact title exists.
- CSS: scope cover-picker placeholder rule to `.cover-option .cover-placeholder`; restore full-card gradient placeholder; add thin scrollbar styling for `html`/`.library-content`; compact cover strip and diff cell padding; round sort-direction chip.
- Fetch dialog: Google "API key" alerts expose a **Settings** button wired through App to close the dialog and open Settings → General; tag chips tooltips via `title`.
- Tests: cover title-scoping regression test; Google API-key alert Settings button test.

## Verification
- Rust tests + clippy + fmt; Vitest; local build with `PKG_CONFIG_PATH=$HOME/.local/opt/webkit2gtk-4.1/pc`; live fetch on Dune should show only Dune covers and two-plus visible diff rows.
