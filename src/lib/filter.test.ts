import { describe, expect, it } from "vitest";
import { applyView } from "./library";
import { formatBadges, normalize, preferredFormat, type Book } from "./filter";

function book(id: string, title: string, author: string, exts: string[]): Book {
  return {
    id,
    meta: { title, author },
    formats: exts.map((ext) => ({ ext, filename: `${id}.${ext}`, bytes: 10 })),
    added_at: "2026-12-29T00:00:00Z",
  };
}

const books = [
  book("a", "The Book of Ichigo Ichie", "Héctor García", ["epub"]),
  book("b", "A Mind at Play", "Jimmy Soni", ["pdf", "epub"]),
  book("c", "Alone on the Wall", "Alex Honnold", ["mobi"]),
];

describe("normalize", () => {
  it("lowercases and strips accents", () => {
    expect(normalize("Héctor GARCÍA")).toBe("hector garcia");
  });
});

describe("applyView search", () => {
  const view = (query: string) => ({
    query,
    formats: [] as string[],
    tags: [] as string[],
    series: [] as string[],
    sort: "title" as const,
    dir: "asc" as const,
  });

  it("returns everything for an empty query", () => {
    expect(applyView(books, view("   "))).toHaveLength(3);
  });

  it("matches titles case-insensitively", () => {
    const out = applyView(books, view("ichigo"));
    expect(out.map((b) => b.id)).toEqual(["a"]);
  });

  it("matches authors ignoring accents", () => {
    const out = applyView(books, view("hector"));
    expect(out.map((b) => b.id)).toEqual(["a"]);
  });

  it("returns nothing when nothing matches", () => {
    expect(applyView(books, view("zzz"))).toEqual([]);
  });
});

describe("formatBadges", () => {
  it("uppercases every attached format", () => {
    expect(formatBadges(books[1])).toEqual(["PDF", "EPUB"]);
  });
});

describe("preferredFormat", () => {
  it("prefers epub over pdf for Kindle sending", () => {
    expect(preferredFormat(books[1])).toBe("epub");
  });

  it("falls back to the first format when none of the preferred four exist", () => {
    expect(preferredFormat(books[2])).toBe("mobi");
  });

  it("returns null for a book with no files", () => {
    expect(preferredFormat(book("d", "Empty", "Nobody", []))).toBeNull();
  });
});
