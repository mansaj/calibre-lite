//! SQLite cache of the library. The authoritative data is the files plus sidecars.

use crate::error::Result;
use crate::types::{Book, BookMeta, FormatFile};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS books (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    series TEXT,
    series_index REAL,
    tags TEXT NOT NULL DEFAULT '[]',
    year INTEGER,
    publisher TEXT,
    language TEXT,
    isbn TEXT,
    rating REAL,
    pubdate TEXT,
    comments TEXT,
    identifiers TEXT NOT NULL DEFAULT '{}',
    cover TEXT,
    added_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS formats (
    book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    ext TEXT NOT NULL,
    filename TEXT NOT NULL,
    bytes INTEGER NOT NULL,
    PRIMARY KEY (book_id, ext)
);";

/// SQLite-backed book index.
pub struct Index {
    conn: Connection,
}

impl Index {
    /// Open (or create) the index database at `path` and run its schema.
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        Self::init(&conn)?;
        Ok(Self { conn })
    }

    /// An in-memory index for tests.
    pub fn in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::init(&conn)?;
        Ok(Self { conn })
    }

    /// Create the schema; an older (pre-tags) cache is dropped because the sidecars are
    /// authoritative and the index is rebuilt from them.
    fn init(conn: &Connection) -> Result<()> {
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let has_books: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'books')",
            [],
            |row| row.get(0),
        )?;
        if has_books {
            let mut stmt = conn.prepare("PRAGMA table_info(books)")?;
            let columns: Vec<String> = stmt
                .query_map([], |row| row.get::<_, String>(1))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            if !columns.iter().any(|c| c == "tags") || !columns.iter().any(|c| c == "comments") {
                conn.execute_batch("DROP TABLE IF EXISTS formats; DROP TABLE IF EXISTS books;")?;
            }
        }
        conn.execute_batch(SCHEMA)?;
        Ok(())
    }

    /// Remove every indexed row.
    pub fn clear(&self) -> Result<()> {
        self.conn
            .execute_batch("DELETE FROM formats; DELETE FROM books;")?;
        Ok(())
    }

    fn encode_tags(tags: &[String]) -> String {
        serde_json::to_string(tags).unwrap_or_else(|_| "[]".to_string())
    }

    fn decode_tags(text: &str) -> Vec<String> {
        serde_json::from_str::<Vec<String>>(text).unwrap_or_default()
    }

    fn encode_identifiers(map: &std::collections::BTreeMap<String, String>) -> String {
        serde_json::to_string(map).unwrap_or_else(|_| "{}".to_string())
    }

    fn decode_identifiers(text: &str) -> std::collections::BTreeMap<String, String> {
        serde_json::from_str(text).unwrap_or_default()
    }

    fn insert_book(tx: &rusqlite::Transaction<'_>, book: &Book) -> Result<()> {
        tx.execute(
            "INSERT INTO books
             (id, title, author, series, series_index, tags, year, publisher, language, isbn,
              rating, pubdate, comments, identifiers, cover, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
             ON CONFLICT(id) DO UPDATE SET
                 title = excluded.title, author = excluded.author, series = excluded.series,
                 series_index = excluded.series_index, tags = excluded.tags, year = excluded.year,
                 publisher = excluded.publisher, language = excluded.language, isbn = excluded.isbn,
                 rating = excluded.rating, pubdate = excluded.pubdate, comments = excluded.comments,
                 identifiers = excluded.identifiers,
                 cover = excluded.cover, added_at = excluded.added_at",
            params![
                book.id,
                book.meta.title,
                book.meta.author,
                book.meta.series,
                book.meta.series_index.map(f64::from),
                Self::encode_tags(&book.meta.tags),
                book.meta.year,
                book.meta.publisher,
                book.meta.language,
                book.meta.isbn,
                book.meta.rating.map(f64::from),
                book.meta.pubdate,
                book.meta.comments,
                Self::encode_identifiers(&book.meta.identifiers),
                book.meta.cover,
                book.added_at
            ],
        )?;
        tx.execute("DELETE FROM formats WHERE book_id = ?1", params![book.id])?;
        for f in &book.formats {
            tx.execute(
                "INSERT INTO formats (book_id, ext, filename, bytes) VALUES (?1, ?2, ?3, ?4)",
                params![book.id, f.ext, f.filename, f.bytes as i64],
            )?;
        }
        Ok(())
    }

    /// Insert or replace a book and its format rows.
    pub fn upsert_book(&self, book: &Book) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        Self::insert_book(&tx, book)?;
        tx.commit()?;
        Ok(())
    }

    /// Replace the whole index with `books` in one transaction.
    pub fn replace_all(&self, books: &[Book]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute_batch("DELETE FROM formats; DELETE FROM books;")?;
        for book in books {
            Self::insert_book(&tx, book)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Delete one book and its formats.
    pub fn delete_book(&self, id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM books WHERE id = ?1", params![id])?;
        Ok(())
    }

    fn row_to_parts(row: &rusqlite::Row<'_>) -> rusqlite::Result<(String, BookMeta, String)> {
        let tags_text: String = row.get(5)?;
        Ok((
            row.get(0)?,
            BookMeta {
                title: row.get(1)?,
                author: row.get(2)?,
                series: row.get(3)?,
                series_index: row.get::<_, Option<f64>>(4)?.map(|v| v as f32),
                tags: Self::decode_tags(&tags_text),
                year: row.get(6)?,
                publisher: row.get(7)?,
                language: row.get(8)?,
                isbn: row.get(9)?,
                rating: row.get::<_, Option<f64>>(10)?.map(|v| v as f32),
                pubdate: row.get(11)?,
                comments: row.get(12)?,
                identifiers: {
                    let ids: String = row.get(13)?;
                    Self::decode_identifiers(&ids)
                },
                legacy_tag: None,
                cover: row.get(14)?,
            },
            row.get(15)?,
        ))
    }

    const SELECT_COLUMNS: &'static str =
        "id, title, author, series, series_index, tags, year, publisher, language, isbn, rating, pubdate, comments, identifiers, cover, added_at";

    /// All books ordered by title then author, case-insensitively.
    pub fn list_books(&self) -> Result<Vec<Book>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {} FROM books ORDER BY title COLLATE NOCASE, author COLLATE NOCASE",
            Self::SELECT_COLUMNS
        ))?;
        let rows = stmt.query_map([], Self::row_to_parts)?;
        let mut books = Vec::new();
        for row in rows {
            let (id, meta, added_at) = row?;
            let formats = self.formats_for(&id)?;
            books.push(Book {
                id,
                meta,
                formats,
                added_at,
            });
        }
        Ok(books)
    }

    /// One book by id, if indexed.
    pub fn get_book(&self, id: &str) -> Result<Option<Book>> {
        let row = self
            .conn
            .query_row(
                &format!("SELECT {} FROM books WHERE id = ?1", Self::SELECT_COLUMNS),
                params![id],
                Self::row_to_parts,
            )
            .optional()?;
        let Some((id, meta, added_at)) = row else {
            return Ok(None);
        };
        let formats = self.formats_for(&id)?;
        Ok(Some(Book {
            id,
            meta,
            formats,
            added_at,
        }))
    }

    fn formats_for(&self, book_id: &str) -> Result<Vec<FormatFile>> {
        let mut stmt = self
            .conn
            .prepare("SELECT ext, filename, bytes FROM formats WHERE book_id = ?1 ORDER BY ext")?;
        let rows = stmt.query_map(params![book_id], |row| {
            Ok(FormatFile {
                ext: row.get(0)?,
                filename: row.get(1)?,
                bytes: row.get::<_, i64>(2)? as u64,
            })
        })?;
        let mut formats = Vec::new();
        for row in rows {
            formats.push(row?);
        }
        Ok(formats)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_pre_tags_schema_is_dropped_and_recreated() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("index.sqlite");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "PRAGMA foreign_keys = ON;
                 CREATE TABLE books (id TEXT PRIMARY KEY, title TEXT NOT NULL, author TEXT NOT NULL,
                     series TEXT, tag TEXT, cover TEXT, added_at TEXT NOT NULL);
                 CREATE TABLE formats (book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
                     ext TEXT NOT NULL, filename TEXT NOT NULL, bytes INTEGER NOT NULL,
                     PRIMARY KEY (book_id, ext));
                 INSERT INTO books VALUES ('old', 'Old', 'A', NULL, 't', NULL, '2026-01-01T00:00:00Z');",
            )
            .unwrap();
        }
        let index = Index::open(&path).unwrap();
        assert!(index.list_books().unwrap().is_empty(), "old cache dropped");
        let conn = Connection::open(&path).unwrap();
        let mut stmt = conn.prepare("PRAGMA table_info(books)").unwrap();
        let cols: Vec<String> = stmt
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        for expected in [
            "tags",
            "year",
            "publisher",
            "language",
            "isbn",
            "series_index",
        ] {
            assert!(
                cols.iter().any(|c| c == expected),
                "missing {expected}: {cols:?}"
            );
        }
    }
}
