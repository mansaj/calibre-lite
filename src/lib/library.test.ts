import { describe, expect, it } from "vitest";
import { applyView, availableFacets, formatBytes, primaryFile, sortBooks } from "./library";
import type { Book } from "./filter";

function book(
  id: string,
  title: string,
  author: string,
  opts: { series?: string; series_index?: number; tags?: string[]; year?: number; added?: string; exts?: string[] } = {},
): Book {
  return {
    id,
    meta: {
      title,
      author,
      series: opts.series ?? null,
      series_index: opts.series_index,
      tags: opts.tags ?? [],
      year: opts.year,
    },
    formats: (opts.exts ?? ["epub"]).map((ext) => ({ ext, filename: `${id}.${ext}`, bytes: 1024 })),
    added_at: opts.added ?? "2026-01-01T00:00:00Z",
  };
}

const b1 = book("b1", "The Sample Book", "Ada Author", {
  series: "Saga",
  tags: ["sci-fi"],
  added: "2026-01-02T00:00:00Z",
  exts: ["epub", "pdf"],
});
const b2 = book("b2", "A Mind at Play", "Jimmy Soni", {
  tags: ["sci-fi"],
  added: "2026-01-03T00:00:00Z",
  exts: ["pdf"],
});
const b3 = book("b3", "Zebra Tales", "bob writer", {
  series: "Saga",
  tags: ["fantasy"],
  added: "2026-01-01T00:00:00Z",
  exts: ["mobi"],
});
const b4 = book("b4", "No Series Book", "Ada Author", {
  added: "2026-01-04T00:00:00Z",
  exts: ["txt"],
});
const all = [b1, b2, b3, b4];

const view = (over: Partial<Parameters<typeof applyView>[1]> = {}) => ({
  query: "",
  formats: [],
  tags: [],
  series: [],
  sort: "title" as const,
  dir: "asc" as const,
  ...over,
});

describe("sortBooks", () => {
  it("sorts by title ascending and descending", () => {
    expect(sortBooks(all, "title", "asc").map((b) => b.id)).toEqual(["b2", "b4", "b1", "b3"]);
    expect(sortBooks(all, "title", "desc").map((b) => b.id)).toEqual(["b3", "b1", "b4", "b2"]);
  });

  it("sorts by author case-insensitively", () => {
    expect(sortBooks(all, "author", "asc").map((b) => b.id)).toEqual(["b1", "b4", "b3", "b2"]);
  });

  it("sorts by recently added", () => {
    expect(sortBooks(all, "added", "desc").map((b) => b.id)).toEqual(["b4", "b2", "b1", "b3"]);
  });

  it("keeps books without a series last in both directions", () => {
    for (const dir of ["asc", "desc"] as const) {
      const ids = sortBooks(all, "series", dir).map((b) => b.id);
      expect(ids.slice(0, 2).sort()).toEqual(["b1", "b3"]);
      expect(ids.slice(2).sort()).toEqual(["b2", "b4"]);
    }
  });
});

describe("availableFacets", () => {
  it("lists formats in display order and tags alphabetically", () => {
    const facets = availableFacets(all);
    expect(facets.formats).toEqual(["epub", "pdf", "txt", "mobi"]);
    expect(facets.tags).toEqual(["fantasy", "sci-fi"]);
    expect(facets.series).toEqual(["Saga"]);
  });

  it("returns empty arrays for an empty library", () => {
    expect(availableFacets([])).toEqual({ formats: [], tags: [], series: [] });
  });
});

describe("applyView", () => {
  it("filters by format", () => {
    expect(applyView(all, view({ formats: ["pdf"] })).map((b) => b.id)).toEqual(["b2", "b1"]);
  });

  it("filters by tag", () => {
    expect(applyView(all, view({ tags: ["sci-fi"] })).map((b) => b.id)).toEqual(["b2", "b1"]);
  });

  it("combines format and tag with AND", () => {
    expect(applyView(all, view({ formats: ["pdf"], tags: ["sci-fi"] })).map((b) => b.id)).toEqual([
      "b2",
      "b1",
    ]);
    expect(
      applyView(all, view({ formats: ["mobi"], tags: ["sci-fi"] })).map((b) => b.id),
    ).toEqual([]);
  });

  it("combines search with filters and applies the sort", () => {
    expect(
      applyView(all, view({ query: "ada", tags: ["sci-fi"], sort: "author", dir: "asc" })).map(
        (b) => b.id,
      ),
    ).toEqual(["b1"]);
  });

  it("returns an empty list when nothing matches", () => {
    expect(applyView(all, view({ query: "zzz" }))).toEqual([]);
  });
});

describe("year sort, series index and series filter", () => {
  const s1 = book("s1", "Saga One", "Ada", { series: "Saga", series_index: 1, year: 2001 });
  const s2 = book("s2", "Saga Two", "Ada", { series: "Saga", series_index: 2, year: 1999 });
  const s0 = book("s0", "Saga Undated", "Ada", { series: "Saga", year: 2010 });
  const sx = book("sx", "Other Series", "Ada", { series: "Dune", series_index: 1 });
  const none = book("sn", "Standalone", "Ada", { year: 2005 });

  it("sorts by year with missing years last in both directions", () => {
    expect(sortBooks([none, sx, s2, s1, s0], "year", "asc").map((b) => b.id)).toEqual([
      "s2",
      "s1",
      "sn",
      "s0",
      "sx",
    ]);
    expect(sortBooks([none, sx, s2, s1, s0], "year", "desc").map((b) => b.id)).toEqual([
      "s0",
      "sn",
      "s1",
      "s2",
      "sx",
    ]);
  });

  it("orders series by name then index, missing index last within a series", () => {
    expect(sortBooks([s2, s0, sx, s1], "series", "asc").map((b) => b.id)).toEqual([
      "sx",
      "s1",
      "s2",
      "s0",
    ]);
    expect(sortBooks([s2, s0, sx, s1], "series", "desc").map((b) => b.id)).toEqual([
      "s2",
      "s1",
      "s0",
      "sx",
    ]);
  });

  it("filters by series and combines with tag filters", () => {
    const tagged = { ...s1, meta: { ...s1.meta, tags: ["sci-fi"] } };
    const all = [tagged, s2, sx];
    expect(applyView(all, view({ series: ["Saga"] })).map((b) => b.id)).toEqual(["s1", "s2"]);
    expect(
      applyView(all, view({ series: ["Saga"], tags: ["sci-fi"] })).map((b) => b.id),
    ).toEqual(["s1"]);
    expect(applyView(all, view({ series: ["Missing"] }))).toEqual([]);
  });
});

describe("formatBytes", () => {
  it("formats bytes, kilobytes and megabytes", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(946 * 1024)).toBe("946 KB");
    expect(formatBytes(9.1 * 1024 * 1024)).toBe("9.1 MB");
    expect(formatBytes(18.7 * 1024 * 1024)).toBe("19 MB");
  });
});

describe("primaryFile", () => {
  it("prefers epub over pdf and falls back to the first format", () => {
    expect(primaryFile(b1)).toBe("b1.epub");
    expect(primaryFile(b3)).toBe("b3.mobi");
    expect(primaryFile(book("e", "Empty", "Nobody", { exts: [] }))).toBeNull();
  });
});
