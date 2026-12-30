// Small search query language: plain terms match every metadata field; field:value
// operators narrow to one field; is: predicates filter metadata gaps.
import { bookTags, normalize, type Book } from "./filter";

export type SearchField =
  | "title"
  | "author"
  | "series"
  | "tags"
  | "publisher"
  | "language"
  | "isbn"
  | "year"
  | "format"
  | "is";

export interface QueryToken {
  field: SearchField | null;
  value: string;
}

const FIELD_ALIASES: Record<string, SearchField> = {
  title: "title",
  author: "author",
  series: "series",
  tag: "tags",
  tags: "tags",
  publisher: "publisher",
  language: "language",
  isbn: "isbn",
  year: "year",
  format: "format",
  ext: "format",
  is: "is",
};

export interface SearchTip {
  syntax: string;
  example: string;
  note: string;
}

export function searchTips(): SearchTip[] {
  return [
    { syntax: "tag:", example: "tag:fiction", note: "Any tag contains the text" },
    { syntax: "series:", example: "series:dune", note: "Series name" },
    { syntax: "author:", example: 'author:"Ada Author"', note: "Quote values with spaces" },
    { syntax: "year:", example: "year:1965", note: "Exact publication year" },
    { syntax: "format:", example: "format:epub", note: "Books carrying that format" },
    {
      syntax: "is:",
      example: "is:no-cover",
      note: "no-cover, no-year, unknown-author, no-tags, no-series, no-isbn",
    },
  ];
}

// Split a query into tokens. Double quotes keep spaces inside one token; quote
// characters are stripped. Unclosed quotes run to the end of the query.
export function tokenize(query: string): QueryToken[] {
  const tokens: QueryToken[] = [];
  let current = "";
  let inQuotes = false;
  let hasContent = false;
  const flush = () => {
    if (!hasContent && current === "") {
      return;
    }
    const raw = current;
    current = "";
    hasContent = false;
    tokens.push(parseToken(raw));
  };
  for (const ch of query) {
    if (ch === '"') {
      inQuotes = !inQuotes;
      hasContent = true;
      continue;
    }
    if (!inQuotes && /\s/.test(ch)) {
      flush();
      continue;
    }
    current += ch;
    hasContent = true;
  }
  flush();
  return tokens;
}

function parseToken(raw: string): QueryToken {
  const colon = raw.indexOf(":");
  if (colon > 0) {
    const prefix = raw.slice(0, colon).toLowerCase();
    const field = FIELD_ALIASES[prefix];
    if (field) {
      return { field, value: raw.slice(colon + 1).trim() };
    }
  }
  return { field: null, value: raw };
}

function haystacks(book: Book): string[] {
  const meta = book.meta;
  return [
    meta.title,
    meta.author,
    meta.series ?? "",
    bookTags(book).join(" "),
    meta.publisher ?? "",
    meta.comments ?? "",
    meta.pubdate ?? "",
    ...Object.values(meta.identifiers ?? {}),
    meta.language ?? "",
    meta.isbn ?? "",
    meta.year != null ? String(meta.year) : "",
  ].map((value) => normalize(value));
}

function isPredicate(book: Book, predicate: string): boolean {
  const meta = book.meta;
  switch (predicate.toLowerCase()) {
    case "no-cover":
      return !meta.cover;
    case "no-year":
      return meta.year == null;
    case "unknown-author": {
      const author = (meta.author ?? "").trim().toLowerCase();
      return author === "" || author === "unknown author";
    }
    case "no-tags":
      return bookTags(book).length === 0;
    case "no-series":
      return (meta.series ?? "").trim() === "";
    case "no-isbn":
      return (meta.isbn ?? "").trim() === "";
    default:
      return false;
  }
}

function matchesToken(book: Book, token: QueryToken): boolean {
  const value = token.value.trim();
  if (value === "") {
    return true; // recognised field with an empty value is ignored
  }
  const needle = normalize(value);
  const meta = book.meta;
  switch (token.field) {
    case "title":
      return normalize(meta.title).includes(needle);
    case "author":
      return normalize(meta.author).includes(needle);
    case "series":
      return normalize(meta.series ?? "").includes(needle);
    case "tags":
      return bookTags(book).some((tag) => normalize(tag).includes(needle));
    case "publisher":
      return normalize(meta.publisher ?? "").includes(needle);
    case "language":
      return normalize(meta.language ?? "").includes(needle);
    case "isbn":
      return normalize(meta.isbn ?? "").includes(needle);
    case "year":
      return meta.year != null && String(meta.year) === value;
    case "format":
      return book.formats.some((f) => f.ext.toLowerCase() === value.toLowerCase());
    case "is":
      return isPredicate(book, value);
    case null:
      return haystacks(book).some((hay) => hay.includes(needle));
  }
}

// Every token must match (AND). Empty query matches every book.
export function matchesQuery(book: Book, query: string): boolean {
  const tokens = tokenize(query);
  if (tokens.length === 0) {
    return true;
  }
  return tokens.every((token) => matchesToken(book, token));
}
