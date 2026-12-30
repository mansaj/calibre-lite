import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import MetadataDialog from "./MetadataDialog.svelte";
import type { Book } from "../filter";

const book: Book = {
  id: "b1",
  meta: {
    title: "Old Title",
    author: "Ada Author",
    series: "Saga",
    series_index: 2,
    tags: ["Fiction"],
    year: 2000,
    publisher: null,
    language: "en",
    isbn: null,
  },
  formats: [{ ext: "epub", filename: "s.epub", bytes: 10 }],
  added_at: "2026-01-01T00:00:00Z",
};

function renderDialog(overrides: Partial<Parameters<typeof MetadataDialog>[0]["props"]> = {}) {
  const onsave = overrides.onsave ?? vi.fn().mockResolvedValue(undefined);
  render(MetadataDialog, {
    props: {
      book,
      initialMode: "edit",
      onsave,
      onapply: vi.fn(),
      onclose: vi.fn(),
      ...overrides,
    } as never,
  });
  return { onsave };
}

describe("MetadataDialog editing", () => {
  it("saves only the changed fields and clears removed ones", async () => {
    const onsave = vi.fn().mockResolvedValue(undefined);
    renderDialog({ onsave });
    await fireEvent.input(screen.getByLabelText("Title"), { target: { value: "New Title" } });
    await fireEvent.input(screen.getByLabelText("Series index"), { target: { value: "" } });
    await fireEvent.input(screen.getByLabelText("Language"), { target: { value: "" } });
    await fireEvent.click(screen.getByText("Save"));
    await waitFor(() =>
      expect(onsave).toHaveBeenCalledWith({
        title: "New Title",
        series_index: null,
        language: null,
      }),
    );
  });

  it("adds and removes tag chips", async () => {
    const onsave = vi.fn().mockResolvedValue(undefined);
    renderDialog({ onsave });
    const input = screen.getByLabelText("Add tags");
    await fireEvent.input(input, { target: { value: "Space" } });
    await fireEvent.keyDown(input, { key: "Enter" });
    await fireEvent.click(screen.getByLabelText("Remove tag Fiction"));
    await fireEvent.click(screen.getByText("Save"));
    await waitFor(() => expect(onsave).toHaveBeenCalledWith({ tags: ["Space"] }));
  });

  it("validates the year, keeps values, and blocks the save", async () => {
    const onsave = vi.fn();
    renderDialog({ onsave });
    const year = screen.getByLabelText("Year") as HTMLInputElement;
    await fireEvent.input(year, { target: { value: "99" } });
    await fireEvent.click(screen.getByText("Save"));
    expect(screen.getByText(/Year must be a 4-digit year/)).toBeTruthy();
    expect(onsave).not.toHaveBeenCalled();
    expect(year.value).toBe("99");
  });

  it("keeps the dialog open with entered values when saving fails", async () => {
    const onsave = vi.fn().mockRejectedValue(new Error("disk full"));
    const onclose = vi.fn();
    renderDialog({ onsave, onclose });
    await fireEvent.input(screen.getByLabelText("Title"), { target: { value: "Kept Title" } });
    await fireEvent.click(screen.getByText("Save"));
    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("disk full"));
    expect((screen.getByLabelText("Title") as HTMLInputElement).value).toBe("Kept Title");
    expect(onclose).not.toHaveBeenCalled();
  });

  it("requires a non-empty title", async () => {
    const onsave = vi.fn();
    renderDialog({ onsave });
    await fireEvent.input(screen.getByLabelText("Title"), { target: { value: "   " } });
    await fireEvent.click(screen.getByText("Save"));
    expect(screen.getByText("Title is required")).toBeTruthy();
    expect(onsave).not.toHaveBeenCalled();
  });
});
