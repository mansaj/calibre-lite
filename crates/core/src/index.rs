//! SQLite cache of the library. The authoritative data is the files plus sidecars.

use crate::error::Result;
use crate::types::{Book, BookMeta, FormatFile};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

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

    fn init(conn: &Connection) -> Result<()> {
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS books (
                 id TEXT PRIMARY KEY,
                 title TEXT NOT NULL,
                 author TEXT NOT NULL,
                 series TEXT,
                 tag TEXT,
                 cover TEXT,
                 added_at TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS formats (
                 book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
                 ext TEXT NOT NULL,
                 filename TEXT NOT NULL,
                 bytes INTEGER NOT NULL,
                 PRIMARY KEY (book_id, ext)
             );",
        )?;
        Ok(())
    }

    /// Remove every indexed row.
    pub fn clear(&self) -> Result<()> {
        self.conn
            .execute_batch("DELETE FROM formats; DELETE FROM books;")?;
        Ok(())
    }

    /// Replace the whole index with `books` in one transaction.
    pub fn replace_all(&self, books: &[Book]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute_batch("DELETE FROM formats; DELETE FROM books;")?;
        for book in books {
            tx.execute(
                "INSERT INTO books (id, title, author, series, tag, cover, added_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    book.id,
                    book.meta.title,
                    book.meta.author,
                    book.meta.series,
                    book.meta.tag,
                    book.meta.cover,
                    book.added_at
                ],
            )?;
            for f in &book.formats {
                tx.execute(
                    "INSERT INTO formats (book_id, ext, filename, bytes) VALUES (?1, ?2, ?3, ?4)",
                    params![book.id, f.ext, f.filename, f.bytes as i64],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Insert or replace a book and its format rows.
    pub fn upsert_book(&self, book: &Book) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO books (id, title, author, series, tag, cover, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
                 title = excluded.title, author = excluded.author, series = excluded.series,
                 tag = excluded.tag, cover = excluded.cover, added_at = excluded.added_at",
            params![
                book.id,
                book.meta.title,
                book.meta.author,
                book.meta.series,
                book.meta.tag,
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
        tx.commit()?;
        Ok(())
    }

    /// Delete one book and its formats.
    pub fn delete_book(&self, id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM books WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// All books ordered by title then author, case-insensitively.
    pub fn list_books(&self) -> Result<Vec<Book>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, author, series, tag, cover, added_at FROM books
             ORDER BY title COLLATE NOCASE, author COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, String>(6)?,
            ))
        })?;
        let mut books = Vec::new();
        for row in rows {
            let (id, title, author, series, tag, cover, added_at) = row?;
            let formats = self.formats_for(&id)?;
            books.push(Book {
                id,
                meta: BookMeta {
                    title,
                    author,
                    series,
                    tag,
                    cover,
                },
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
                "SELECT id, title, author, series, tag, cover, added_at FROM books WHERE id = ?1",
                params![id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Option<String>>(3)?,
                        row.get::<_, Option<String>>(4)?,
                        row.get::<_, Option<String>>(5)?,
                        row.get::<_, String>(6)?,
                    ))
                },
            )
            .optional()?;
        let Some((id, title, author, series, tag, cover, added_at)) = row else {
            return Ok(None);
        };
        let formats = self.formats_for(&id)?;
        Ok(Some(Book {
            id,
            meta: BookMeta {
                title,
                author,
                series,
                tag,
                cover,
            },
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
                bytes: row.get::<_, i64>(2)?.max(0) as u64,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }
}
