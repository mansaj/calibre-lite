import { describe, expect, it, vi } from "vitest";
import { emptyFieldPatch, needsAutoFetch, runAutoFetch } from "./autofetch";
import type { Book, Candidate } from "./filter";

const book = (overrides: Partial<Book["meta"]> = {}, id = "b1"): Book => ({
  id,
  meta: { title: "Book", author: "Unknown author", ...overrides },
  formats: [{ ext: "epub", filename: "b.epub", bytes: 10 }],
  added_at: "2026-01-01T00:00:00Z",
});

const candidate: Candidate = {
  title: "Fetched Title",
  author: "Ada Author",
  year: 1921,
  source: "openlibrary",
  tags: ["Fiction"],
  publisher: "Acme Press",
  language: "en",
  isbn: "9783161484100",
  cover_url: "https://example.test/cover.jpg",
};

describe("auto-fetch helpers", () => {
  it("identifies books with a missing author", () => {
    expect(needsAutoFetch(book())).toBe(true);
    expect(needsAutoFetch(book({ author: "" }))).toBe(true);
    expect(needsAutoFetch(book({ author: "Ada Author" }))).toBe(false);
  });

  it("fills only empty fields and never overwrites existing metadata", () => {
    const existing = book({ title: "Keep Me", year: 2000, tags: ["Old"] });
    const patch = emptyFieldPatch(existing, candidate);
    expect(patch).toEqual({
      author: "Ada Author",
      publisher: "Acme Press",
      language: "en",
      isbn: "9783161484100",
    });
    expect(emptyFieldPatch(book({ title: "" }), candidate).title).toBe("Fetched Title");
  });
});

describe("runAutoFetch", () => {
  it("runs book by book, reports progress, and keeps going after errors", async () => {
    const books = [book({}, "b1"), book({}, "b2"), book({}, "b3"), book({ author: "Grace" }, "b4")];
    const api = {
      fetchMetadata: vi
        .fn()
        .mockResolvedValueOnce([candidate])
        .mockRejectedValueOnce(new Error("Open Library is rate limiting requests"))
        .mockResolvedValueOnce([]),
      updateBook: vi.fn().mockResolvedValue({ ...book({}, "b1"), meta: { ...book({}, "b1").meta, author: "Ada Author" } }),
      applyCoverUrl: vi.fn().mockResolvedValue({
        book: book({ author: "Ada Author" }, "b1"),
        cover_applied: true,
        cover_error: null,
      }),
    };
    const progress: string[] = [];
    const summary = await runAutoFetch(books, api, (p) =>
      progress.push(`${p.index}/${p.total}:${p.outcome}:${p.message ?? ""}`),
    );
    expect(progress).toEqual([
      "1/3:filled:",
      "2/3:error:Open Library is rate limiting requests",
      "3/3:skipped:No candidates found",
    ]);
    expect(summary).toEqual({ filled: 1, skipped: 1, failed: 1 });
    expect(api.fetchMetadata).toHaveBeenCalledTimes(3); // b4 skipped (has author)
    expect(api.updateBook).toHaveBeenCalledWith("b1", expect.objectContaining({ author: "Ada Author" }));
    expect(api.applyCoverUrl).toHaveBeenCalledWith("b1", "https://example.test/cover.jpg");
  });
});
