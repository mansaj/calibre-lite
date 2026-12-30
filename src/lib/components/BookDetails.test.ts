import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import BookDetails from "./BookDetails.svelte";
import type { Book } from "../filter";

const book: Book = {
  id: "book-1",
  meta: { title: "The Sample Book", author: "Ada Author", series: "Saga", tag: "sci-fi" },
  formats: [
    { ext: "epub", filename: "sample.epub", bytes: 10 * 1024 },
    { ext: "pdf", filename: "sample.pdf", bytes: 2 * 1024 * 1024 },
  ],
  added_at: "2026-12-29T12:00:00Z",
};

function props(overrides: Record<string, unknown> = {}) {
  return {
    book,
    libraryPath: "/home/reader/books",
    onopen: vi.fn(),
    onedit: vi.fn(),
    onfetch: vi.fn(),
    onsend: vi.fn(),
    onsendusb: vi.fn(),
    onconvert: vi.fn(),
    onremove: vi.fn(),
    ...overrides,
  };
}

describe("BookDetails", () => {
  it("shows metadata, formats with sizes, and the primary path", () => {
    render(BookDetails, { props: props() });
    expect(screen.getByText("The Sample Book")).toBeTruthy();
    expect(screen.getByText("Ada Author")).toBeTruthy();
    expect(screen.getByText("Saga")).toBeTruthy();
    expect(screen.getByText("sci-fi")).toBeTruthy();
    expect(screen.getByText("2026-12-29")).toBeTruthy();
    expect(screen.getByText(/EPUB — sample\.epub \(10 KB\)/)).toBeTruthy();
    expect(screen.getByText(/PDF — sample\.pdf \(2\.0 MB\)/)).toBeTruthy();
    expect(screen.getByTestId("file-path").textContent).toBe(
      "/home/reader/books/book-1/sample.epub",
    );
  });

  it("renders em dashes for empty series and tag", () => {
    const bare: Book = { ...book, meta: { title: "Bare", author: "Nobody" } };
    render(BookDetails, { props: props({ book: bare }) });
    expect(screen.getAllByText("—").length).toBeGreaterThanOrEqual(2);
  });

  it("wires the action buttons", async () => {
    const p = props();
    render(BookDetails, { props: p });
    await fireEvent.click(screen.getByText("Open"));
    expect(p.onopen).toHaveBeenCalledWith(book);
    await fireEvent.click(screen.getByText("Send to Kindle"));
    expect(p.onsend).toHaveBeenCalledWith(book, "epub");
    await fireEvent.click(screen.getByText("Send via USB"));
    expect(p.onsendusb).toHaveBeenCalledWith(book, "epub");
    await fireEvent.click(screen.getByText("Convert for Kindle (MOBI)"));
    expect(p.onconvert).toHaveBeenCalledWith(book);
    await fireEvent.click(screen.getByText("Remove"));
    expect(p.onremove).toHaveBeenCalledWith(["book-1"]);
  });
});
