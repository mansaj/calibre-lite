import { describe, expect, it, vi } from "vitest";
import { emptyFieldPatch, needsAutoFetch, runAutoFetch } from "./autofetch";
import type { Book, Candidate, FetchOutcome } from "./filter";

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
  source: "googlebooks",
  tags: ["Fiction"],
  publisher: "Acme Press",
  language: "en",
  isbn: "9783161484100",
  series: "Saga",
  series_index: 2,
  rating: 4.5,
  pubdate: "1921-05-01",
  comments: "A great book",
  identifiers: { isbn: "9783161484100", google: "g1" },
  cover_url: "https://example.test/cover.jpg",
  sources: ["Google Books"],
  has_cover: true,
  has_summary: true,
};

const outcome = (candidates: Candidate[], covers: FetchOutcome["covers"] = []): FetchOutcome => ({
  candidates,
  covers,
  errors: [],
});

describe("auto-fetch helpers", () => {
  it("identifies books with a missing author", () => {
    expect(needsAutoFetch(book())).toBe(true);
    expect(needsAutoFetch(book({ author: "" }))).toBe(true);
    expect(needsAutoFetch(book({ author: "Ada Author" }))).toBe(false);
  });

  it("fills only empty fields and never overwrites existing metadata", () => {
    const existing = book({ title: "Keep Me", year: 2000, tags: ["Old"], isbn: "316148410X" });
    const patch = emptyFieldPatch(existing, candidate);
    expect(patch).toEqual({
      author: "Ada Author",
      publisher: "Acme Press",
      language: "en",
      series: "Saga",
      series_index: 2,
      rating: 4.5,
      pubdate: "1921-05-01",
      comments: "A great book",
      identifiers: { isbn: "316148410X", google: "g1" },
    });
    expect(patch.title).toBeUndefined();
    expect(patch.tags).toBeUndefined();
    expect(patch.year).toBeUndefined();
    expect(emptyFieldPatch(book({ title: "" }), candidate).title).toBe("Fetched Title");
  });
});

describe("runAutoFetch", () => {
  it("runs book by book, reports progress, and keeps going after errors", async () => {
    const books = [book({}, "b1"), book({}, "b2"), book({}, "b3"), book({ author: "Grace" }, "b4")];
    const api = {
      fetchMetadata: vi
        .fn()
        .mockResolvedValueOnce(
          outcome([candidate], [
            {
              source: "openlibrary",
              label: "Open Library",
              url: "https://covers.openlibrary.org/b/id/1-L.jpg",
              width: 600,
              height: 900,
              preview: "data:image/jpeg;base64,AAA",
            },
          ]),
        )
        .mockRejectedValueOnce(new Error("Open Library is rate limiting requests"))
        .mockResolvedValueOnce(outcome([])),
      updateBook: vi
        .fn()
        .mockResolvedValue({ ...book({}, "b1"), meta: { ...book({}, "b1").meta, author: "Ada Author" } }),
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
    expect(api.fetchMetadata).toHaveBeenCalledTimes(3);
    expect(api.updateBook).toHaveBeenCalledWith("b1", expect.objectContaining({ author: "Ada Author" }));
    expect(api.applyCoverUrl).toHaveBeenCalledWith(
      "b1",
      "https://covers.openlibrary.org/b/id/1-L.jpg",
    );
  });

  it("falls back to the candidate cover when no cover options were produced", async () => {
    const api = {
      fetchMetadata: vi.fn().mockResolvedValue(outcome([candidate])),
      updateBook: vi.fn().mockResolvedValue(book({ author: "Ada Author" })),
      applyCoverUrl: vi.fn().mockResolvedValue({
        book: book({ author: "Ada Author" }),
        cover_applied: true,
        cover_error: null,
      }),
    };
    await runAutoFetch([book()], api, () => {});
    expect(api.applyCoverUrl).toHaveBeenCalledWith("b1", "https://example.test/cover.jpg");
  });
});
