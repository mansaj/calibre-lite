// Per-field metadata suggestions from a fetched candidate.
import { bookTags, type Book, type Candidate, type MetaPatch } from "./filter";

export type FieldKey =
  | "title"
  | "author"
  | "series"
  | "series_index"
  | "tags"
  | "year"
  | "publisher"
  | "language"
  | "isbn";

export interface FieldSuggestion {
  key: FieldKey;
  label: string;
  current: string;
  suggested: string;
  checked: boolean;
}

const LABELS: Record<FieldKey, string> = {
  title: "Title",
  author: "Author",
  series: "Series",
  series_index: "Series index",
  tags: "Tags",
  year: "Year",
  publisher: "Publisher",
  language: "Language",
  isbn: "ISBN",
};

export function currentText(book: Book, key: FieldKey): string {
  const meta = book.meta;
  switch (key) {
    case "title":
      return meta.title;
    case "author":
      return meta.author;
    case "series":
      return meta.series ?? "";
    case "series_index":
      return meta.series_index != null ? String(meta.series_index) : "";
    case "tags":
      return bookTags(book).join(", ");
    case "year":
      return meta.year != null ? String(meta.year) : "";
    case "publisher":
      return meta.publisher ?? "";
    case "language":
      return meta.language ?? "";
    case "isbn":
      return meta.isbn ?? "";
  }
}

export function candidateText(candidate: Candidate, key: FieldKey): string {
  switch (key) {
    case "title":
      return candidate.title;
    case "author":
      return candidate.author;
    case "tags":
      return (candidate.tags ?? []).join(", ");
    case "year":
      return candidate.year != null ? String(candidate.year) : "";
    case "publisher":
      return candidate.publisher ?? "";
    case "language":
      return candidate.language ?? "";
    case "isbn":
      return candidate.isbn ?? "";
    default:
      return "";
  }
}

function isBlank(current: string): boolean {
  const trimmed = current.trim();
  return trimmed === "" || trimmed === "Unknown author";
}

// Fields with a suggested value that differs from the current value.
// Default opt-in: checked only when the current field is empty/unknown.
export function suggestionsFor(book: Book, candidate: Candidate): FieldSuggestion[] {
  const keys: FieldKey[] = [
    "title",
    "author",
    "tags",
    "year",
    "publisher",
    "language",
    "isbn",
  ];
  const out: FieldSuggestion[] = [];
  for (const key of keys) {
    const suggested = candidateText(candidate, key).trim();
    if (suggested === "") {
      continue;
    }
    const current = currentText(book, key);
    if (current.trim().toLowerCase() === suggested.toLowerCase()) {
      continue;
    }
    out.push({
      key,
      label: LABELS[key],
      current,
      suggested,
      checked: isBlank(current),
    });
  }
  return out;
}

// Build the patch for the fields the user ticked.
export function patchFromSuggestions(
  suggestions: FieldSuggestion[],
  checked: Set<FieldKey>,
  candidate: Candidate,
): MetaPatch {
  const patch: MetaPatch = {};
  for (const s of suggestions) {
    if (!checked.has(s.key)) {
      continue;
    }
    switch (s.key) {
      case "title":
        patch.title = candidate.title;
        break;
      case "author":
        patch.author = candidate.author;
        break;
      case "tags":
        patch.tags = candidate.tags ?? [];
        break;
      case "year":
        patch.year = candidate.year ?? null;
        break;
      case "publisher":
        patch.publisher = candidate.publisher ?? null;
        break;
      case "language":
        patch.language = candidate.language ?? null;
        break;
      case "isbn":
        patch.isbn = candidate.isbn ?? null;
        break;
      default:
        break;
    }
  }
  return patch;
}
