# 0.10.0 — Calibre import fixes (metadata loss, merged titles, duplicate formats)

Reported:
1. Importing from calibre loses metadata; common error is title and author merged into title, hurting metadata fetch.
2. Epub/mobi of the same book end up as two entries.

Findings (audit of /mnt/media/1tb/calibre):
- Calibre DB has 997 active books; folder scan found 1083 entries incl. 110 orphan folders not in `metadata.db` (deleted/duplicate records), and 37 duplicate key groups.
- `parse_calibre_opf` kept only the first `<dc:creator>` (139 multi-author books in DB, 5 parsed as multi).
- Calibre records can carry merged titles ("22 King of Thorns - Mark Lawrence FORBIDDEN").
- Bare calibre filenames `Title - Author.ext` fell through to `from_filename` which puts the whole stem in title.

Fix:
- `calibre::scan` reads `metadata.db` read-only (books + authors + tags + series + publisher + language + rating + comments + identifiers) and builds entries per active row with format files from folder; orphan folders skipped. Folder/OPF scan is fallback when no DB.
- OPF parser joins all creators with ` & `; strip trailing ` - Author` matching authors; filename fallback splits `Title - Author.ext` with name-like heuristic.
- `util::authors_similar` + library import fallback merge duplicate title records with initials/coauthor-order variations.
- Tests in `crates/core/tests/calibre_import_test.rs` (5).
