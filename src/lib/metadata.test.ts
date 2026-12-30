import { describe, expect, it } from "vitest";
import { patchFromSuggestions, suggestionsFor, type FieldKey } from "./metadata";
import type { Book, Candidate } from "./filter";

const book: Book = {
  id: "b1",
  meta: { title: "The Sample Book", author: "Unknown author", tags: ["Old"], year: null },
  formats: [{ ext: "epub", filename: "s.epub", bytes: 10 }],
  added_at: "2026-01-01T00:00:00Z",
};

const candidate: Candidate = {
  title: "The Sample Book",
  author: "Ada Author",
  year: 1921,
  source: "openlibrary",
  tags: ["Fiction", "Space"],
  publisher: "Acme Press",
  language: "en",
  isbn: "9783161484100",
  cover_url: "https://example.test/c.jpg",
};

describe("suggestionsFor", () => {
  it("shows changed fields and checks only empty or unknown ones", () => {
    const sugs = suggestionsFor(book, candidate);
    const byKey = Object.fromEntries(sugs.map((s) => [s.key, s]));
    expect(byKey.title).toBeUndefined(); // unchanged
    expect(byKey.author.checked).toBe(true); // Unknown author counts as empty
    expect(byKey.tags.checked).toBe(false); // "Old" exists
    expect(byKey.year.checked).toBe(true);
    expect(byKey.publisher.checked).toBe(true);
    expect(byKey.isbn.checked).toBe(true);
    expect(byKey.tags.suggested).toBe("Fiction, Space");
  });

  it("omits fields the candidate has no value for", () => {
    const bare: Candidate = { title: "X", author: "Y", source: "googlebooks" };
    const keys = suggestionsFor(book, bare).map((s) => s.key);
    expect(keys).not.toContain("publisher");
    expect(keys).not.toContain("isbn");
  });
});

describe("patchFromSuggestions", () => {
  it("includes only checked fields", () => {
    const sugs = suggestionsFor(book, candidate);
    const checked = new Set<FieldKey>(["author", "year"]);
    const patch = patchFromSuggestions(sugs, checked, candidate);
    expect(patch).toEqual({ author: "Ada Author", year: 1921 });
  });

  it("maps tags to an array", () => {
    const sugs = suggestionsFor(book, candidate);
    const patch = patchFromSuggestions(sugs, new Set<FieldKey>(["tags"]), candidate);
    expect(patch).toEqual({ tags: ["Fiction", "Space"] });
  });
});
