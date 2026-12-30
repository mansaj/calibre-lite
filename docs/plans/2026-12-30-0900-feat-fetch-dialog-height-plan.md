# 0.9.0 — Fetch dialog height recovery

Problem: at 760×517 and 906×508 the Fetch metadata diff table showed only the Tags row; tags stacked vertically because the Suggested column was too narrow, and the cover strip + two header rows consumed half the dialog height. Applying 7 selected items while only one row was visible is unsafe.

Changes:
- Book context + mode tabs share one top row (`meta-topline`), body padding/gaps tightened.
- Table widths: checkbox 26, Field 92, Current 21%, Source 92, Suggested remaining; Merge button stacks under field label.
- Cover strip collapsible with `Hide covers` / `Show covers (N)` toolbar toggle.
- Added CSS for 0.9 layout; existing dialog tests still pass.
- Follow-up after live 0.9 screenshot: tags switched from stacked chips to 2-line comma summary (still full value in tooltip); source alerts use grid layout with action row.
