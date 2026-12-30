import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";

vi.mock("../api", () => ({
  coverThumbUrl: vi.fn(),
  fetchCovers: vi.fn().mockResolvedValue({ covers: [], errors: [] }),
  removeCover: vi.fn(),
  applyCoverUrl: vi.fn(),
  applyCoverFile: vi.fn(),
}));
vi.mock("../dialog", () => ({ pickImageFile: vi.fn() }));

import * as api from "../api";
import MetadataDialog from "./MetadataDialog.svelte";
import type { Book } from "../filter";

const book: Book = {
  id: "b1",
  meta: {
    title: "Dune",
    author: "Frank Herbert",
    tags: ["Classic"],
    rating: 3,
    publisher: "Chilton",
    pubdate: "1965-08-01",
    cover: "cover.png",
  },
  formats: [{ ext: "epub", filename: "dune.epub", bytes: 10 }],
  added_at: "2026-01-01T00:00:00Z",
};

function renderEdit() {
  const onsave = vi.fn().mockResolvedValue(undefined);
  const oncoverchange = vi.fn();
  render(MetadataDialog, {
    props: {
      book,
      initialMode: "edit",
      onsave,
      onapply: vi.fn(),
      onclose: vi.fn(),
      oncoverchange,
    } as never,
  });
  return { onsave, oncoverchange };
}

beforeEach(() => {
  vi.mocked(api.coverThumbUrl).mockReset();
  vi.mocked(api.coverThumbUrl).mockResolvedValue("data:image/png;base64,CURRENT");
  vi.mocked(api.removeCover).mockReset();
  vi.mocked(api.fetchCovers).mockResolvedValue({ covers: [], errors: [] });
});

describe("MetadataDialog edit studio", () => {
  it("shows the cover panel with Change cover and Remove cover, and opens CoverDialog", async () => {
    renderEdit();
    const sheet = await waitFor(() => screen.getByRole("dialog", { name: "Edit metadata" }));
    await waitFor(() => expect(within(sheet).getByAltText("Current cover")).toBeTruthy());
    expect(within(sheet).getByRole("button", { name: /Change cover/ })).toBeTruthy();
    expect(within(sheet).getByRole("button", { name: "Remove cover" })).toBeTruthy();
    await fireEvent.click(within(sheet).getByRole("button", { name: /Change cover/ }));
    await waitFor(() => expect(screen.getByRole("dialog", { name: "Change cover" })).toBeTruthy());
    expect(api.fetchCovers).toHaveBeenCalledWith("b1");
  });

  it("sets rating with stars and clears fields via labeled clear buttons", async () => {
    const { onsave } = renderEdit();
    const sheet = await waitFor(() => screen.getByRole("dialog", { name: "Edit metadata" }));
    await fireEvent.click(within(sheet).getByRole("button", { name: "Set rating to 5 stars" }));
    expect((within(sheet).getByLabelText("Rating") as HTMLInputElement).value).toBe("5");
    await fireEvent.click(within(sheet).getByRole("button", { name: "Clear tags" }));
    await fireEvent.click(within(sheet).getByRole("button", { name: "Clear publisher" }));
    await fireEvent.click(within(sheet).getByRole("button", { name: "Clear pubdate" }));
    await fireEvent.click(within(sheet).getByRole("button", { name: "Clear identifiers" }));
    await fireEvent.click(within(sheet).getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(onsave).toHaveBeenCalledWith({
        rating: 5,
        tags: [],
        publisher: null,
        pubdate: null,
      }),
    );
  });

  it("removes the cover from the edit panel and notifies the app", async () => {
    const updated = { ...book, meta: { ...book.meta, cover: null } };
    vi.mocked(api.removeCover).mockResolvedValue(updated);
    const { oncoverchange } = renderEdit();
    const sheet = await waitFor(() => screen.getByRole("dialog", { name: "Edit metadata" }));
    await fireEvent.click(within(sheet).getByRole("button", { name: "Remove cover" }));
    await waitFor(() => expect(api.removeCover).toHaveBeenCalledWith("b1"));
    expect(oncoverchange).toHaveBeenCalledWith(updated, true);
  });
});
