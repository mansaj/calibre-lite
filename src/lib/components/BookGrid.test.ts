import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import BookGrid from "./BookGrid.svelte";
import type { Book } from "../filter";

function makeBooks(count: number): Book[] {
  return Array.from({ length: count }, (_, i) => ({
    id: `b${i}`,
    meta: { title: `Book ${i}`, author: "Ada" },
    formats: [{ ext: "epub", filename: `b${i}.epub`, bytes: 10 }],
    added_at: "2026-01-01T00:00:00Z",
  }));
}

function props(books: Book[]) {
  return {
    books,
    covers: {},
    selected: new Set<string>(),
    onopen: vi.fn(),
    onsend: vi.fn(),
    onedit: vi.fn(),
    onfetch: vi.fn(),
    onselect: vi.fn(),
    oncheck: vi.fn(),
  };
}

describe("BookGrid", () => {
  it("renders 60-card batches with a status line and Show more", async () => {
    render(BookGrid, { props: props(makeBooks(150)) });
    expect(screen.getAllByTestId("book-card")).toHaveLength(60);
    expect(screen.getByTestId("grid-status").textContent).toContain("Showing 60 of 150");
    await fireEvent.click(screen.getByTestId("show-more"));
    expect(screen.getAllByTestId("book-card")).toHaveLength(120);
    expect(screen.getByTestId("grid-status").textContent).toContain("Showing 120 of 150");
    await fireEvent.click(screen.getByTestId("show-more"));
    expect(screen.getAllByTestId("book-card")).toHaveLength(150);
    expect(screen.getByTestId("grid-status").textContent).toContain("Showing 150 of 150");
    expect(screen.queryByTestId("show-more")).toBeNull();
  });

  it("shows the count without a Show more button for small libraries", () => {
    render(BookGrid, { props: props(makeBooks(3)) });
    expect(screen.getAllByTestId("book-card")).toHaveLength(3);
    expect(screen.getByTestId("grid-status").textContent).toContain("Showing 3 of 3");
    expect(screen.queryByTestId("show-more")).toBeNull();
  });
});
