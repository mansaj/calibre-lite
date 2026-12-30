// Pure helpers for library view state: sort, facets, combined filter/search.
import { bookTags, preferredFormat, type Book } from "./filter";
import { matchesQuery } from "./search";

export type SortKey = "title" | "author" | "added" | "series" | "year";
export type SortDir = "asc" | "desc";

export interface ViewOptions {
  query: string;
  formats: string[];
  tags: string[];
  series: string[];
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
    withSeries.sort((a, b) => {
      const byName = seriesOf(a).toLowerCase().localeCompare(seriesOf(b).toLowerCase());
      if (byName !== 0) {
        return byName * mul;
      }
      const ai = a.meta.series_index;
      const bi = b.meta.series_index;
      if (ai == null && bi == null) {
        return a.meta.title.toLowerCase().localeCompare(b.meta.title.toLowerCase()) * mul;
      }
      if (ai == null) {
        return 1; // missing index always last within a series
      }
      if (bi == null) {
        return -1;
      }
      if (ai !== bi) {
        return (ai - bi) * mul;
      }
      return a.meta.title.toLowerCase().localeCompare(b.meta.title.toLowerCase()) * mul;
    });
    return [...withSeries, ...withoutSeries];
  }
  if (key === "year") {
    const withYear = copy.filter((b) => b.meta.year != null);
    const withoutYear = copy.filter((b) => b.meta.year == null);
    withYear.sort((a, b) => ((a.meta.year ?? 0) - (b.meta.year ?? 0)) * mul);
    return [...withYear, ...withoutYear];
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

// Formats, tags and series present in the library, in display order.
export function availableFacets(books: Book[]): {
  formats: string[];
  tags: string[];
  series: string[];
} {
  const fmts = new Set<string>();
  const tags = new Set<string>();
  const series = new Set<string>();
  for (const book of books) {
    for (const f of book.formats) {
      fmts.add(f.ext);
    }
    for (const tag of bookTags(book)) {
      tags.add(tag);
    }
    if (seriesOf(book) !== "") {
      series.add(seriesOf(book));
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
    series: [...series].sort((a, b) => a.toLowerCase().localeCompare(b.toLowerCase())),
  };
}

// Apply search + format/tag filters, then sort.
export function applyView(books: Book[], view: ViewOptions): Book[] {
  const query = view.query.trim();
  const filtered = books.filter((book) => {
    if (query !== "" && !matchesQuery(book, query)) {
      return false;
    }
    if (view.formats.length > 0 && !book.formats.some((f) => view.formats.includes(f.ext))) {
      return false;
    }
    if (view.tags.length > 0) {
      const tags = bookTags(book);
      if (!tags.some((t) => view.tags.includes(t))) {
        return false;
      }
    }
    if (view.series.length > 0 && !view.series.includes(seriesOf(book))) {
      return false;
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
