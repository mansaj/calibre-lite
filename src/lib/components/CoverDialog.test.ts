import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";

vi.mock("../api", () => ({
  fetchCovers: vi.fn(),
  applyCoverUrl: vi.fn(),
  applyCoverFile: vi.fn(),
  removeCover: vi.fn(),
}));
vi.mock("../dialog", () => ({ pickImageFile: vi.fn() }));

import * as api from "../api";
import * as dialog from "../dialog";
import CoverDialog from "./CoverDialog.svelte";
import type { Book, CoverOption } from "../filter";

const book: Book = {
  id: "b1",
  meta: { title: "Dune", author: "Frank Herbert", cover: "cover.png" },
  formats: [{ ext: "epub", filename: "d.epub", bytes: 10 }],
  added_at: "2026-01-01T00:00:00Z",
};

const covers: CoverOption[] = [
  {
    source: "openlibrary",
    label: "Open Library",
    url: "https://covers.openlibrary.org/b/id/1-L.jpg",
    width: 600,
    height: 900,
    preview: "data:image/jpeg;base64,AAA",
  },
  {
    source: "internetarchive",
    label: "Internet Archive",
    url: "https://archive.org/services/img/dune",
    width: 180,
    height: 284,
    preview: "data:image/jpeg;base64,BBB",
  },
];

function renderDialog() {
  const onupdated = vi.fn().mockResolvedValue(undefined);
  const onclose = vi.fn();
  render(CoverDialog, {
    props: { book, currentCoverUrl: "data:image/png;base64,CUR", onupdated, onclose } as never,
  });
  return { onupdated, onclose };
}

beforeEach(() => {
  vi.mocked(api.fetchCovers).mockReset();
  vi.mocked(api.fetchCovers).mockResolvedValue({ covers, errors: [] });
  vi.mocked(api.applyCoverUrl).mockReset();
  vi.mocked(api.removeCover).mockReset();
  vi.mocked(api.applyCoverFile).mockReset();
  vi.mocked(dialog.pickImageFile).mockReset();
});

describe("CoverDialog", () => {
  it("loads provider covers with the current cover first and applies a chosen cover", async () => {
    vi.mocked(api.applyCoverUrl).mockResolvedValue({
      book: { ...book, meta: { ...book.meta, cover: "cover.jpg" } },
      cover_applied: true,
      cover_error: null,
    });
    const { onupdated, onclose } = renderDialog();
    const sheet = screen.getByRole("dialog", { name: "Change cover" });
    await waitFor(() => expect(within(sheet).getByTestId("current-cover-tile")).toBeTruthy());
    expect(within(sheet).getByAltText("Open Library cover")).toBeTruthy();
    const use = within(sheet).getByRole("button", { name: "Use cover" }) as HTMLButtonElement;
    expect(use.disabled).toBe(true);
    const tiles = within(sheet).getAllByRole("radio");
    expect(tiles.length).toBe(2);
    await fireEvent.click(tiles[1]);
    expect(use.disabled).toBe(false);
    await fireEvent.click(use);
    await waitFor(() =>
      expect(api.applyCoverUrl).toHaveBeenCalledWith("b1", covers[1].url),
    );
    expect(onupdated).toHaveBeenCalled();
    expect(onclose).toHaveBeenCalled();
  });

  it("chooses a local image file and applies it", async () => {
    vi.mocked(dialog.pickImageFile).mockResolvedValue("/tmp/my-cover.jpg");
    const updated = { ...book, meta: { ...book.meta, cover: "cover.jpg" } };
    vi.mocked(api.applyCoverFile).mockResolvedValue(updated);
    const { onupdated } = renderDialog();
    const sheet = screen.getByRole("dialog", { name: "Change cover" });
    await waitFor(() => expect(within(sheet).getByRole("button", { name: /Choose file/ })).toBeTruthy());
    await fireEvent.click(within(sheet).getByRole("button", { name: /Choose file/ }));
    await waitFor(() => expect(within(sheet).getByTestId("chosen-file").textContent).toContain("my-cover.jpg"));
    await fireEvent.click(within(sheet).getByRole("button", { name: "Use cover" }));
    await waitFor(() => expect(api.applyCoverFile).toHaveBeenCalledWith("b1", "/tmp/my-cover.jpg"));
    expect(onupdated).toHaveBeenCalledWith(updated);
  });

  it("removes the current cover and surfaces provider errors", async () => {
    vi.mocked(api.fetchCovers).mockResolvedValue({
      covers: [],
      errors: [{ source: "Google Books", message: "quota reached" }],
    });
    const removed = { ...book, meta: { ...book.meta, cover: null } };
    vi.mocked(api.removeCover).mockResolvedValue(removed);
    const { onupdated, onclose } = renderDialog();
    const sheet = screen.getByRole("dialog", { name: "Change cover" });
    await waitFor(() => expect(within(sheet).getByText(/Google Books: quota reached/)).toBeTruthy());
    await fireEvent.click(within(sheet).getByRole("button", { name: "Remove cover" }));
    await waitFor(() => expect(api.removeCover).toHaveBeenCalledWith("b1"));
    expect(onupdated).toHaveBeenCalledWith(removed);
    expect(onclose).toHaveBeenCalled();
  });
});
