import { describe, expect, it } from "vitest";
import { matchesQuery, searchTips, tokenize } from "./search";
import type { Book } from "./filter";

function book(overrides: Partial<Book["meta"]> = {}, id = "b1"): Book {
  return {
    id,
    meta: {
      title: "The Sample Book",
      author: "Ada Author",
      series: "Saga",
      tags: ["Fiction", "Adventure"],
      year: 1921,
      publisher: "Acme Press",
      language: "en",
      isbn: "9783161484100",
      cover: "cover.png",
      ...overrides,
    },
    formats: [
      { ext: "epub", filename: "s.epub", bytes: 10 },
      { ext: "pdf", filename: "s.pdf", bytes: 20 },
    ],
    added_at: "2026-01-01T00:00:00Z",
  };
}

const bare = book(
  {
    title: "Bare Notes",
    author: "Unknown author",
    series: null,
    tags: [],
    year: null,
    publisher: null,
    language: null,
    isbn: null,
    cover: null,
  },
  "b2",
);

describe("search query language", () => {
  it("plain terms match any metadata field", () => {
    expect(matchesQuery(book(), "ada") && matchesQuery(book(), "sample")).toBe(true);
    expect(matchesQuery(book(), "fiction")).toBe(true); // tag
    expect(matchesQuery(book(), "acme")).toBe(true); // publisher
    expect(matchesQuery(book(), "1921")).toBe(true); // year
    expect(matchesQuery(book(), "9783161484100")).toBe(true); // isbn
    expect(matchesQuery(book(), "dune")).toBe(false);
  });

  it("supports quoted values with operator prefixes", () => {
    expect(tokenize('author:"Ada Author" tag:fiction')).toEqual([
      { field: "author", value: "Ada Author" },
      { field: "tags", value: "fiction" },
    ]);
    expect(matchesQuery(book(), 'author:"Ada Author"')).toBe(true);
    expect(matchesQuery(book(), 'title:"sample book"')).toBe(true);
    expect(matchesQuery(book(), 'series:"sa"')).toBe(true);
    expect(matchesQuery(book(), 'author:"Ada Author" title:other')).toBe(false);
  });

  it("tag and format operators match lists", () => {
    expect(matchesQuery(book(), "tag:fiction")).toBe(true);
    expect(matchesQuery(book(), "tags:ADVENTURE")).toBe(true);
    expect(matchesQuery(book(), "tag:poetry")).toBe(false);
    expect(matchesQuery(book(), "format:pdf")).toBe(true);
    expect(matchesQuery(book(), "ext:mobi")).toBe(false);
  });

  it("year requires an exact year", () => {
    expect(matchesQuery(book(), "year:1921")).toBe(true);
    expect(matchesQuery(book(), "year:192")).toBe(false);
    expect(matchesQuery(bare, "year:1921")).toBe(false);
  });

  it("is: predicates find books with missing metadata", () => {
    expect(matchesQuery(bare, "is:no-cover")).toBe(true);
    expect(matchesQuery(book(), "is:no-cover")).toBe(false);
    expect(matchesQuery(bare, "is:unknown-author")).toBe(true);
    expect(matchesQuery(bare, "is:no-tags")).toBe(true);
    expect(matchesQuery(bare, "is:no-series")).toBe(true);
    expect(matchesQuery(bare, "is:no-year")).toBe(true);
    expect(matchesQuery(bare, "is:no-isbn")).toBe(true);
    expect(matchesQuery(book(), "is:no-year")).toBe(false);
    expect(matchesQuery(book(), "is:made-up")).toBe(false);
  });

  it("ANDs tokens, ignores empty values, and treats unknown prefixes as text", () => {
    expect(matchesQuery(book(), "tag:fiction year:1921")).toBe(true);
    expect(matchesQuery(book(), "tag:fiction year:2000")).toBe(false);
    expect(matchesQuery(book(), "tag:")).toBe(true);
    expect(matchesQuery(book(), "foo:bar")).toBe(false);
    expect(matchesQuery(book(), "sample foo:bar")).toBe(false);
    expect(matchesQuery(book({ title: "foo:bar guide" }), "foo:bar")).toBe(true);
  });

  it("handles unclosed quotes and empty queries", () => {
    expect(tokenize('title:"unclosed value')).toEqual([
      { field: "title", value: "unclosed value" },
    ]);
    expect(matchesQuery(book(), "")).toBe(true);
    expect(matchesQuery(book(), "   ")).toBe(true);
  });

  it("offers search tips", () => {
    expect(searchTips().some((t) => t.example === "tag:fiction")).toBe(true);
  });
});
