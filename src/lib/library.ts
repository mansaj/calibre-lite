// Pure helpers for library view state: sort, facets, combined filter/search.
import { normalize, preferredFormat, type Book } from "./filter";

export type SortKey = "title" | "author" | "added" | "series";
export type SortDir = "asc" | "desc";

export interface ViewOptions {
  query: string;
  formats: string[];
  tags: string[];
  sort: SortKey;
  dir: SortDir;
}

const FORMAT_ORDER = ["epub", "pdf", "docx", "txt", "mobi", "azw3"];

function seriesOf(book: Book): string {
  return (book.meta.series ?? "").trim();
}

// Sort a copy of the books. Books without a series always sort last.
export function sortBooks(books: Book[], key: SortKey, dir: SortDir): Book[] {
  const mul = dir === "asc" ? 1 : -1;
  const copy = [...books];
  if (key === "series") {
    const withSeries = copy.filter((b) => seriesOf(b) !== "");
    const withoutSeries = copy.filter((b) => seriesOf(b) === "");
    withSeries.sort(
      (a, b) => seriesOf(a).toLowerCase().localeCompare(seriesOf(b).toLowerCase()) * mul,
    );
    return [...withSeries, ...withoutSeries];
  }
  copy.sort((a, b) => {
    switch (key) {
      case "author":
        return a.meta.author.toLowerCase().localeCompare(b.meta.author.toLowerCase()) * mul;
      case "added":
        return a.added_at.localeCompare(b.added_at) * mul;
      default:
        return a.meta.title.toLowerCase().localeCompare(b.meta.title.toLowerCase()) * mul;
    }
  });
  return copy;
}

// Formats and tags present in the library, in display order.
export function availableFacets(books: Book[]): { formats: string[]; tags: string[] } {
  const fmts = new Set<string>();
  const tags = new Set<string>();
  for (const book of books) {
    for (const f of book.formats) {
      fmts.add(f.ext);
    }
    const tag = (book.meta.tag ?? "").trim();
    if (tag) {
      tags.add(tag);
    }
  }
  const formats = [...fmts].sort((a, b) => {
    const ia = FORMAT_ORDER.indexOf(a);
    const ib = FORMAT_ORDER.indexOf(b);
    if (ia !== -1 || ib !== -1) {
      return (ia === -1 ? FORMAT_ORDER.length : ia) - (ib === -1 ? FORMAT_ORDER.length : ib);
    }
    return a.localeCompare(b);
  });
  return {
    formats,
    tags: [...tags].sort((a, b) => a.toLowerCase().localeCompare(b.toLowerCase())),
  };
}

// Apply search + format/tag filters, then sort.
export function applyView(books: Book[], view: ViewOptions): Book[] {
  const q = normalize(view.query.trim());
  const filtered = books.filter((book) => {
    if (
      q &&
      !normalize(book.meta.title).includes(q) &&
      !normalize(book.meta.author).includes(q)
    ) {
      return false;
    }
    if (view.formats.length > 0 && !book.formats.some((f) => view.formats.includes(f.ext))) {
      return false;
    }
    if (view.tags.length > 0) {
      const tag = (book.meta.tag ?? "").trim();
      if (!view.tags.includes(tag)) {
        return false;
      }
    }
    return true;
  });
  return sortBooks(filtered, view.sort, view.dir);
}

// Human-readable file size, e.g. "9.1 MB", "946 KB", "512 B".
export function formatBytes(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  const kb = bytes / 1024;
  if (kb < 1024) {
    return `${kb >= 10 ? kb.toFixed(0) : kb.toFixed(1)} KB`;
  }
  const mb = kb / 1024;
  return `${mb >= 10 ? mb.toFixed(0) : mb.toFixed(1)} MB`;
}

// File name of the format that Open prefers (epub, pdf, docx, txt, then first).
export function primaryFile(book: Book): string | null {
  const ext = preferredFormat(book);
  return book.formats.find((f) => f.ext === ext)?.filename ?? null;
}
