import { describe, expect, it } from "vitest";
import {
  FIELD_ORDER,
  formatIdentifiers,
  formatPubdate,
  formatRating,
  formatSeries,
  mergedText,
  parseIdentifiers,
  patchFromRows,
  suggestionRows,
  validatePubdate,
  validateRating,
  type FieldKey,
} from "./metadata";
import type { Book, Candidate } from "./filter";

const book: Book = {
  id: "b1",
  meta: {
    title: "The Sample Book",
    author: "Unknown author",
    tags: ["Old"],
    year: null,
    isbn: "316148410X",
    identifiers: { isbn: "316148410X", amazon: "B000" },
    rating: 3.5,
    pubdate: "",
    comments: "Old summary",
    series: "Saga",
    series_index: 1,
  },
  formats: [{ ext: "epub", filename: "s.epub", bytes: 10 }],
  added_at: "2026-01-01T00:00:00Z",
};

const candidate: Candidate = {
  title: "The Sample Book",
  author: "Ada Author & Bob Writer",
  year: 1921,
  source: "googlebooks",
  tags: ["Fiction", "Space"],
  publisher: "Acme Press",
  language: "en",
  isbn: "9783161484100",
  series: "Saga",
  series_index: 2,
  rating: 4.5,
  pubdate: "1921-05-01",
  comments: "Longer summary",
  identifiers: { isbn: "9783161484100", google: "g1" },
  cover_url: "https://example.test/c.jpg",
  sources: ["Google Books", "Open Library"],
  field_sources: {
    title: "Open Library",
    author: "Google Books",
    tags: "Open Library",
    rating: "Average",
    comments: "Google Books",
  },
  has_cover: true,
  has_summary: true,
  relevance: 0,
};

describe("suggestionRows", () => {
  it("uses calibre field order and defaults every differing field to checked", () => {
    const rows = suggestionRows(book, candidate);
    const keys = rows.map((r) => r.key);
    expect(keys).toEqual(FIELD_ORDER.filter((key) => key !== "title"));
    for (const row of rows) {
      expect(row.current).not.toBe(row.suggested);
    }
    const byKey = Object.fromEntries(rows.map((r) => [r.key, r]));
    expect(byKey.author.current).toBe("Unknown author");
    expect(byKey.author.source).toBe("Google Books");
    expect(byKey.series.suggested).toBe("Saga [2]");
    expect(byKey.rating.suggested).toBe("4.5/5");
    expect(byKey.pubdate.suggested).toBe("1921-05-01");
    expect(byKey.identifiers.suggested).toBe("google: g1, isbn: 9783161484100");
    expect(byKey.comments.current).toBe("Old summary");
    expect(byKey.tags.mergeable).toBe(true);
    expect(byKey.identifiers.mergeable).toBe(true);
    expect(byKey.comments.mergeable).toBe(true);
    expect(byKey.publisher.mergeable).toBe(false);
    expect(byKey.tags.source).toBe("Open Library");
  });

  it("hides unchanged and empty fields", () => {
    const bare: Candidate = { title: "The Sample Book", author: "Unknown author", source: "googlebooks" };
    expect(suggestionRows(book, bare)).toEqual([]);
  });
});

describe("patchFromRows", () => {
  it("includes only checked fields with calibre value shapes", () => {
    const rows = suggestionRows(book, candidate);
    const checked = new Set<FieldKey>(["author", "series", "tags", "rating", "pubdate", "identifiers", "comments"]);
    const patch = patchFromRows(book, rows, checked, new Set(), candidate);
    expect(patch).toEqual({
      author: "Ada Author & Bob Writer",
      series: "Saga",
      series_index: 2,
      tags: ["Fiction", "Space"],
      rating: 4.5,
      pubdate: "1921-05-01",
      year: 1921,
      identifiers: { isbn: "9783161484100", google: "g1" },
      comments: "Longer summary",
    });
    expect(patch.publisher).toBeUndefined();
  });

  it("merges tags, identifiers and comments when requested", () => {
    const rows = suggestionRows(book, candidate);
    const checked = new Set<FieldKey>(["tags", "identifiers", "comments"]);
    const merged = new Set<FieldKey>(["tags", "identifiers", "comments"]);
    const patch = patchFromRows(book, rows, checked, merged, candidate);
    expect(patch.tags).toEqual(["Old", "Fiction", "Space"]);
    expect(patch.identifiers).toEqual({
      isbn: "9783161484100",
      amazon: "B000",
      google: "g1",
    });
    expect(patch.comments).toBe("Longer summary\n\nOld summary");
    expect(mergedText(book, candidate, "tags")).toBe("Old, Fiction, Space");
  });

  it("unchecking everything produces an empty patch", () => {
    const rows = suggestionRows(book, candidate);
    expect(patchFromRows(book, rows, new Set(), new Set(), candidate)).toEqual({});
  });
});

describe("formatters and validators", () => {
  it("formats series, rating, pubdate and identifiers", () => {
    expect(formatSeries("Saga", 2)).toBe("Saga [2]");
    expect(formatSeries("Saga", null)).toBe("Saga");
    expect(formatSeries("", 2)).toBe("");
    expect(formatRating(4.5)).toBe("4.5/5");
    expect(formatRating(null)).toBe("");
    expect(formatPubdate("", 1921)).toBe("1921");
    expect(formatIdentifiers({ isbn: "1", amazon: "B0" })).toBe("amazon: B0, isbn: 1");
  });

  it("parses identifier lists and rejects malformed input", () => {
    expect(parseIdentifiers("google: g1, openlibrary: OL1W").map).toEqual({
      google: "g1",
      openlibrary: "OL1W",
    });
    expect(parseIdentifiers("isbn: 978-3-16-148410-0").map.isbn).toBe("9783161484100");
    expect(parseIdentifiers("bad").error).toMatch(/key: value/);
    expect(parseIdentifiers("bad key!: 1").error).toMatch(/keys/);
    expect(parseIdentifiers("isbn: 123").error).toMatch(/ISBN/);
  });

  it("validates pubdate and rating", () => {
    expect(validatePubdate("")).toBeNull();
    expect(validatePubdate("1921")).toBeNull();
    expect(validatePubdate("1921-05")).toBeNull();
    expect(validatePubdate("1921-05-01")).toBeNull();
    expect(validatePubdate("20-1")).toMatch(/YYYY/);
    expect(validatePubdate("1921-13")).toMatch(/month/);
    expect(validateRating("4.5")).toBeNull();
    expect(validateRating("7")).toMatch(/between 0 and 5/);
  });
});
