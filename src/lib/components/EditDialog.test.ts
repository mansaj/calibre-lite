import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import EditDialog from "./EditDialog.svelte";
import type { Book } from "../filter";

const book: Book = {
  id: "b1",
  meta: { title: "The Sample Book", author: "Ada Author", series: "Old Series", tag: "old-tag" },
  formats: [{ ext: "epub", filename: "sample.epub", bytes: 10 }],
  added_at: "2026-12-29T00:00:00Z",
};

describe("EditDialog", () => {
  it("prefills the fields from the book", () => {
    render(EditDialog, { props: { book, onsaved: vi.fn(), onclose: vi.fn() } });
    expect((screen.getByDisplayValue("The Sample Book") as HTMLInputElement).value).toBe("The Sample Book");
    expect((screen.getByDisplayValue("Old Series") as HTMLInputElement).value).toBe("Old Series");
  });

  it("sends a patch with cleared series and tag as null", async () => {
    const onsaved = vi.fn().mockResolvedValue(undefined);
    render(EditDialog, { props: { book, onsaved, onclose: vi.fn() } });

    await fireEvent.input(screen.getByDisplayValue("Old Series"), { target: { value: "" } });
    await fireEvent.input(screen.getByDisplayValue("old-tag"), { target: { value: "" } });
    await fireEvent.click(screen.getByText("Save"));

    await waitFor(() => expect(onsaved).toHaveBeenCalled());
    expect(onsaved).toHaveBeenCalledWith({
      title: "The Sample Book",
      author: "Ada Author",
      series: null,
      tag: null,
    });
  });

  it("shows the error and stays open when saving fails", async () => {
    const onsaved = vi.fn().mockRejectedValue("title cannot be empty");
    const onclose = vi.fn();
    render(EditDialog, { props: { book, onsaved, onclose } });
    await fireEvent.click(screen.getByText("Save"));
    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("title cannot be empty"));
    expect(onclose).not.toHaveBeenCalled();
  });
});
