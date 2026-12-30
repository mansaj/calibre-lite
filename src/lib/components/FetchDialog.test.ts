import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import FetchDialog from "./FetchDialog.svelte";
import type { Book, Candidate } from "../filter";

const book: Book = {
  id: "b1",
  meta: { title: "The Sample Book", author: "Ada Author" },
  formats: [{ ext: "epub", filename: "sample.epub", bytes: 10 }],
  added_at: "2026-12-29T00:00:00Z",
};

const candidates: Candidate[] = [
  { title: "The Sample Book", author: "Ada Author", year: 1921, source: "openlibrary" },
  { title: "Another Candidate", author: "Someone Else", year: null, source: "openlibrary" },
];

describe("FetchDialog", () => {
  it("lists candidates and applies the chosen one", async () => {
    const onapply = vi.fn();
    render(FetchDialog, {
      props: { book, candidates, loading: false, error: null, onapply, onclose: vi.fn() },
    });
    expect(screen.getByText("Another Candidate")).toBeTruthy();
    expect(screen.getByText(/Someone Else/)).toBeTruthy();
    await fireEvent.click(screen.getAllByText("Use this")[1]);
    await waitFor(() => expect(onapply).toHaveBeenCalledWith(candidates[1], true));
  });

  it("shows a loading line while searching", () => {
    render(FetchDialog, {
      props: { book, candidates: [], loading: true, error: null, onapply: vi.fn(), onclose: vi.fn() },
    });
    expect(screen.getByText("Searching Open Library…")).toBeTruthy();
  });

  it("shows the fetch error", () => {
    render(FetchDialog, {
      props: {
        book,
        candidates: [],
        loading: false,
        error: "metadata fetch failed: timeout",
        onapply: vi.fn(),
        onclose: vi.fn(),
      },
    });
    expect(screen.getByRole("alert").textContent).toContain("metadata fetch failed");
  });

  it("says so when there are no candidates", () => {
    render(FetchDialog, {
      props: { book, candidates: [], loading: false, error: null, onapply: vi.fn(), onclose: vi.fn() },
    });
    expect(screen.getByText(/No candidates found/)).toBeTruthy();
  });
});
