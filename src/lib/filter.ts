// Shared types mirroring the Rust core and pure helpers used by the UI.

export interface FormatFile {
  ext: string;
  filename: string;
  bytes: number;
}

export interface BookMeta {
  title: string;
  author: string;
  series?: string | null;
  tag?: string | null;
  cover?: string | null;
}

export interface Book {
  id: string;
  meta: BookMeta;
  formats: FormatFile[];
  added_at: string;
}

export interface Candidate {
  title: string;
  author: string;
  year?: number | null;
  source: string;
  cover_url?: string | null;
  cover_preview?: string | null;
}

export interface ImportOutcome {
  books: Book[];
  auto_fetched: number;
}

export interface CalibreOutcome {
  books: Book[];
  imported: number;
  skipped: number;
  auto_fetched: number;
}

export interface ApplyOutcome {
  book: Book;
  cover_applied: boolean;
  cover_error?: string | null;
}

export interface DuplicateGroup {
  reason: string;
  books: Book[];
}

export interface KindleDevice {
  name: string;
  root: string;
  documents: string;
}

export interface AppSettingsView {
  auto_fetch_metadata: boolean;
  watch_folder?: string | null;
}

export interface KindleSettings {
  kindle_address: string;
  smtp_host: string;
  smtp_port: number;
  smtp_user: string;
}

export interface KindleSettingsView {
  settings: KindleSettings;
  has_password: boolean;
}

export interface MetaPatch {
  title?: string;
  author?: string;
  series?: string | null;
  tag?: string | null;
}

// Lower-case, accent-stripped text used for search comparison.
export function normalize(text: string): string {
  return text
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase();
}

// Case- and accent-insensitive search over title and author.
export function filterBooks(books: Book[], query: string): Book[] {
  const q = normalize(query.trim());
  if (!q) {
    return books;
  }
  return books.filter(
    (b) =>
      normalize(b.meta.title).includes(q) ||
      normalize(b.meta.author).includes(q),
  );
}

// Uppercase extension badges for a book, e.g. ["EPUB", "PDF"].
export function formatBadges(book: Book): string[] {
  return book.formats.map((f) => f.ext.toUpperCase());
}

// The format a Send to Kindle click should use: EPUB first, then PDF, DOCX, TXT,
// and finally whatever first format exists.
export function preferredFormat(book: Book): string | null {
  const order = ["epub", "pdf", "docx", "txt"];
  for (const ext of order) {
    if (book.formats.some((f) => f.ext === ext)) {
      return ext;
    }
  }
  return book.formats[0]?.ext ?? null;
}
