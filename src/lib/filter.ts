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
  series_index?: number | null;
  tags?: string[];
  year?: number | null;
  publisher?: string | null;
  language?: string | null;
  isbn?: string | null;
  rating?: number | null;
  pubdate?: string | null;
  comments?: string | null;
  identifiers?: Record<string, string> | null;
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
  tags?: string[];
  publisher?: string | null;
  language?: string | null;
  isbn?: string | null;
  series?: string | null;
  series_index?: number | null;
  rating?: number | null;
  pubdate?: string | null;
  comments?: string | null;
  identifiers?: Record<string, string>;
  cover_url?: string | null;
  cover_preview?: string | null;
  sources?: string[];
  field_sources?: Record<string, string>;
  has_cover?: boolean;
  has_summary?: boolean;
  relevance?: number;
}

export interface CoverOption {
  source: string;
  label: string;
  url: string;
  width: number;
  height: number;
  preview: string;
}

export interface SourceFailure {
  source: string;
  message: string;
}

export interface FetchOutcome {
  candidates: Candidate[];
  covers: CoverOption[];
  errors: SourceFailure[];
}

export interface CoverFetchOutcome {
  covers: CoverOption[];
  errors: SourceFailure[];
}

export interface MetadataSources {
  google_books: boolean;
  open_library: boolean;
  internet_archive: boolean;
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

export interface AppSettingsView {
  auto_fetch_metadata: boolean;
  watch_folder?: string | null;
  metadata_sources?: MetadataSources;
  google_api_key?: string | null;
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
  series_index?: number | null;
  tags?: string[];
  year?: number | null;
  publisher?: string | null;
  language?: string | null;
  isbn?: string | null;
  rating?: number | null;
  pubdate?: string | null;
  comments?: string | null;
  identifiers?: Record<string, string>;
}

// Lower-case, accent-stripped text used for search comparison.
export function normalize(text: string): string {
  return text
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase();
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

// Tags of a book as a list (missing = none).
export function bookTags(book: Book): string[] {
  return book.meta.tags ?? [];
}

export interface TrashEntry {
  entry: string;
  book_id: string;
  title: string;
  author: string;
  formats: string[];
  bytes: number;
  trashed_at: number;
  reason: string;
}

export interface UpdateInfo {
  current_version: string;
  latest_version: string;
  update_available: boolean;
  release_url: string;
  release_notes: string;
  published_at: string | null;
  asset_name: string | null;
  asset_url: string | null;
  asset_digest: string | null;
  asset_size: number | null;
}
