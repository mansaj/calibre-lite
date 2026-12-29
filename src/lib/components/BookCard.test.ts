import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import BookCard from "./BookCard.svelte";
import type { Book } from "../filter";

const book: Book = {
  id: "book-1",
  meta: { title: "The Sample Book", author: "Ada Author" },
  formats: [
    { ext: "epub", filename: "sample.epub", bytes: 10 },
    { ext: "pdf", filename: "sample.pdf", bytes: 20 },
  ],
  added_at: "2026-12-29T00:00:00Z",
};

describe("BookCard", () => {
  it("renders title, author and one badge per format", () => {
    render(BookCard, {
      props: { book, onopen: vi.fn(), onsend: vi.fn(), onedit: vi.fn(), onfetch: vi.fn() },
    });
    expect(screen.getByText("The Sample Book")).toBeTruthy();
    expect(screen.getByText("Ada Author")).toBeTruthy();
    expect(screen.getByText("EPUB")).toBeTruthy();
    expect(screen.getByText("PDF")).toBeTruthy();
  });

  it("shows a letter placeholder when there is no cover", () => {
    render(BookCard, {
      props: { book, onopen: vi.fn(), onsend: vi.fn(), onedit: vi.fn(), onfetch: vi.fn() },
    });
    expect(screen.getByText("T")).toBeTruthy();
  });

  it("renders the cover image when a cover URL is given", () => {
    render(BookCard, {
      props: {
        book,
        coverUrl: "data:image/png;base64,AAAA",
        onopen: vi.fn(),
        onsend: vi.fn(),
        onedit: vi.fn(),
        onfetch: vi.fn(),
      },
    });
    const img = screen.getByAltText("Cover of The Sample Book") as HTMLImageElement;
    expect(img.getAttribute("src")).toBe("data:image/png;base64,AAAA");
  });

  it("calls onsend with the preferred format when Send to Kindle is clicked", async () => {
    const onsend = vi.fn();
    render(BookCard, {
      props: { book, onopen: vi.fn(), onsend, onedit: vi.fn(), onfetch: vi.fn() },
    });
    await fireEvent.click(screen.getByText("Send to Kindle"));
    expect(onsend).toHaveBeenCalledWith(book, "epub");
  });

  it("shows Sending… and disables the send button while sending", () => {
    render(BookCard, {
      props: { book, sending: true, onopen: vi.fn(), onsend: vi.fn(), onedit: vi.fn(), onfetch: vi.fn() },
    });
    const button = screen.getByText("Sending…") as HTMLButtonElement;
    expect(button.disabled).toBe(true);
  });
});
