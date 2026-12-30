// Calibre-style per-field metadata diff: field order, merge actions and patch building.
import { bookTags, type Book, type Candidate, type MetaPatch } from "./filter";

export type FieldKey =
  | "title"
  | "author"
  | "series"
  | "tags"
  | "rating"
  | "publisher"
  | "pubdate"
  | "identifiers"
  | "language"
  | "comments";

export interface FieldSuggestion {
  key: FieldKey;
  label: string;
  current: string;
  suggested: string;
  source: string;
  mergeable: boolean;
}

// Fixed calibre diff order.
export const FIELD_ORDER: FieldKey[] = [
  "title",
  "author",
  "series",
  "tags",
  "rating",
  "publisher",
  "pubdate",
  "identifiers",
  "language",
  "comments",
];

const LABELS: Record<FieldKey, string> = {
  title: "Title",
  author: "Authors",
  series: "Series",
  tags: "Tags",
  rating: "Rating",
  publisher: "Publisher",
  pubdate: "Pubdate",
  identifiers: "Identifiers",
  language: "Languages",
  comments: "Comments",
};

// Candidate.field_sources keys use the metadata model names.
const SOURCE_KEYS: Record<FieldKey, string> = {
  title: "title",
  author: "author",
  series: "series",
  tags: "tags",
  rating: "rating",
  publisher: "publisher",
  pubdate: "pubdate",
  identifiers: "identifiers",
  language: "language",
  comments: "comments",
};

export function formatSeries(series?: string | null, index?: number | null): string {
  const name = (series ?? "").trim();
  if (name === "") {
    return "";
  }
  return index != null ? `${name} [${index}]` : name;
}

export function formatRating(rating?: number | null): string {
  if (rating == null || !Number.isFinite(rating)) {
    return "";
  }
  return `${rating}/5`;
}

export function formatPubdate(pubdate?: string | null, year?: number | null): string {
  const value = (pubdate ?? "").trim();
  if (value !== "") {
    return value;
  }
  return year != null ? String(year) : "";
}

export function identifierMap(meta: Book["meta"]): Record<string, string> {
  const map: Record<string, string> = { ...(meta.identifiers ?? {}) };
  if (meta.isbn && !map.isbn) {
    map.isbn = meta.isbn;
  }
  return map;
}

export function formatIdentifiers(map: Record<string, string> | null | undefined): string {
  if (!map) {
    return "";
  }
  return Object.keys(map)
    .sort()
    .map((key) => `${key}: ${map[key]}`)
    .join(", ");
}

export function candidateIdentifiers(candidate: Candidate): Record<string, string> {
  const map: Record<string, string> = { ...(candidate.identifiers ?? {}) };
  if (candidate.isbn && !map.isbn) {
    map.isbn = candidate.isbn;
  }
  return map;
}

export function parseIdentifiers(text: string): { map: Record<string, string>; error: string | null } {
  const map: Record<string, string> = {};
  const trimmed = text.trim();
  if (trimmed === "") {
    return { map, error: null };
  }
  for (const rawPart of trimmed.split(",")) {
    const part = rawPart.trim();
    if (part === "") {
      continue;
    }
    const colon = part.indexOf(":");
    if (colon <= 0) {
      return { map, error: "Identifiers must look like key: value, key: value" };
    }
    const key = part.slice(0, colon).trim().toLowerCase();
    let value = part.slice(colon + 1).trim();
    if (!/^[a-z0-9_-]+$/.test(key)) {
      return { map, error: "Identifier keys may only contain letters, digits, _ or -" };
    }
    if (value === "") {
      return { map, error: `Identifier ${key} needs a value` };
    }
    if (key === "isbn") {
      value = value.replace(/[- ]/g, "");
      if (!/^(\d{13}|\d{9}[\dXx])$/.test(value)) {
        return { map, error: "ISBN must have 10 or 13 characters" };
      }
    }
    map[key] = value;
  }
  return { map, error: null };
}

export function validatePubdate(value: string): string | null {
  if (value.trim() === "") {
    return null;
  }
  if (!/^\d{4}(-\d{2}(-\d{2})?)?$/.test(value.trim())) {
    return "Published date must be YYYY, YYYY-MM or YYYY-MM-DD";
  }
  const parts = value.trim().split("-");
  if (Number(parts[0]) < 1000 || Number(parts[0]) > 2100) {
    return "Published year must be between 1000 and 2100";
  }
  if (parts[1] != null && (Number(parts[1]) < 1 || Number(parts[1]) > 12)) {
    return "Published month must be between 01 and 12";
  }
  if (parts[2] != null && (Number(parts[2]) < 1 || Number(parts[2]) > 31)) {
    return "Published day must be between 01 and 31";
  }
  return null;
}

export function validateRating(value: string): string | null {
  if (value.trim() === "") {
    return null;
  }
  const n = Number(value);
  if (!Number.isFinite(n) || n < 0 || n > 5) {
    return "Rating must be between 0 and 5";
  }
  return null;
}

export function currentText(book: Book, key: FieldKey): string {
  const meta = book.meta;
  switch (key) {
    case "title":
      return meta.title;
    case "author":
      return meta.author;
    case "series":
      return formatSeries(meta.series, meta.series_index);
    case "tags":
      return bookTags(book).join(", ");
    case "rating":
      return formatRating(meta.rating);
    case "publisher":
      return meta.publisher ?? "";
    case "pubdate":
      return formatPubdate(meta.pubdate, meta.year);
    case "identifiers":
      return formatIdentifiers(identifierMap(meta));
    case "language":
      return meta.language ?? "";
    case "comments":
      return meta.comments ?? "";
  }
}

export function candidateText(candidate: Candidate, key: FieldKey): string {
  switch (key) {
    case "title":
      return candidate.title;
    case "author":
      return candidate.author;
    case "series":
      return formatSeries(candidate.series, candidate.series_index);
    case "tags":
      return (candidate.tags ?? []).join(", ");
    case "rating":
      return formatRating(candidate.rating);
    case "publisher":
      return candidate.publisher ?? "";
    case "pubdate":
      return formatPubdate(candidate.pubdate, candidate.year);
    case "identifiers":
      return formatIdentifiers(candidateIdentifiers(candidate));
    case "language":
      return candidate.language ?? "";
    case "comments":
      return candidate.comments ?? "";
  }
}

export function mergedTags(book: Book, candidate: Candidate): string[] {
  const out = [...bookTags(book)];
  const seen = new Set(out.map((tag) => tag.toLowerCase()));
  for (const tag of candidate.tags ?? []) {
    const clean = tag.trim();
    if (clean !== "" && !seen.has(clean.toLowerCase())) {
      out.push(clean);
      seen.add(clean.toLowerCase());
    }
  }
  return out;
}

export function mergedIdentifiers(book: Book, candidate: Candidate): Record<string, string> {
  return { ...identifierMap(book.meta), ...candidateIdentifiers(candidate) };
}

export function mergedComments(book: Book, candidate: Candidate): string {
  const suggested = (candidate.comments ?? "").trim();
  const current = (book.meta.comments ?? "").trim();
  if (current === "") {
    return suggested;
  }
  if (suggested === "") {
    return current;
  }
  return `${suggested}\n\n${current}`;
}

export function mergedText(book: Book, candidate: Candidate, key: FieldKey): string {
  switch (key) {
    case "tags":
      return mergedTags(book, candidate).join(", ");
    case "identifiers":
      return formatIdentifiers(mergedIdentifiers(book, candidate));
    case "comments":
      return mergedComments(book, candidate);
    default:
      return candidateText(candidate, key);
  }
}

function isBlank(current: string): boolean {
  const trimmed = current.trim();
  return trimmed === "" || trimmed === "Unknown author";
}

// Fields with a non-empty suggested value that differs from the current value.
// Calibre default: proposed fields are applied unless the user unticks them.
export function suggestionRows(book: Book, candidate: Candidate): FieldSuggestion[] {
  const out: FieldSuggestion[] = [];
  for (const key of FIELD_ORDER) {
    const suggested = candidateText(candidate, key).trim();
    if (suggested === "") {
      continue;
    }
    const current = currentText(book, key);
    if (current.trim().toLowerCase() === suggested.toLowerCase()) {
      continue;
    }
    const source =
      candidate.field_sources?.[SOURCE_KEYS[key]] ??
      candidate.sources?.[0] ??
      (candidate.source === "googlebooks"
        ? "Google Books"
        : candidate.source === "openlibrary"
          ? "Open Library"
          : candidate.source);
    out.push({
      key,
      label: LABELS[key],
      current,
      suggested,
      source: source || "",
      mergeable: key === "tags" || key === "identifiers" || key === "comments",
    });
  }
  return out;
}

export function defaultChecked(rows: FieldSuggestion[]): Set<FieldKey> {
  return new Set(rows.filter((row) => !isBlank(row.current) || row.current === "").map((row) => row.key));
}

export function patchFromRows(
  book: Book,
  rows: FieldSuggestion[],
  checked: Set<FieldKey>,
  merged: Set<FieldKey>,
  candidate: Candidate,
): MetaPatch {
  const patch: MetaPatch = {};
  for (const row of rows) {
    if (!checked.has(row.key)) {
      continue;
    }
    const useMerge = merged.has(row.key) && row.mergeable;
    switch (row.key) {
      case "title":
        patch.title = candidate.title;
        break;
      case "author":
        patch.author = candidate.author;
        break;
      case "series":
        patch.series = candidate.series ?? null;
        patch.series_index = candidate.series_index ?? null;
        break;
      case "tags":
        patch.tags = useMerge ? mergedTags(book, candidate) : [...(candidate.tags ?? [])];
        break;
      case "rating":
        patch.rating = candidate.rating ?? null;
        break;
      case "publisher":
        patch.publisher = candidate.publisher ?? null;
        break;
      case "pubdate": {
        if (candidate.pubdate) {
          patch.pubdate = candidate.pubdate;
        }
        const year = candidate.pubdate
          ? Number(candidate.pubdate.slice(0, 4))
          : candidate.year ?? null;
        if (year != null && Number.isFinite(year)) {
          patch.year = year;
        }
        break;
      }
      case "identifiers":
        patch.identifiers = useMerge
          ? mergedIdentifiers(book, candidate)
          : candidateIdentifiers(candidate);
        break;
      case "language":
        patch.language = candidate.language ?? null;
        break;
      case "comments":
        patch.comments = useMerge
          ? mergedComments(book, candidate)
          : (candidate.comments ?? null);
        break;
    }
  }
  return patch;
}
