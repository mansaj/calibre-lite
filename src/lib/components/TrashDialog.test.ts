import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import TrashDialog from "./TrashDialog.svelte";
import * as api from "../api";
import { clearToasts } from "../toast.svelte";
import type { TrashEntry } from "../filter";

vi.mock("../api", () => ({
  listTrash: vi.fn(),
  restoreTrash: vi.fn(),
  emptyTrash: vi.fn(),
}));

const entry: TrashEntry = {
  entry: "book-1-1700000000",
  book_id: "book-1",
  title: "Removed Book",
  author: "Ada Author",
  formats: ["epub", "pdf"],
  bytes: 2048,
  trashed_at: 1700000000,
  reason: "removed",
};

beforeEach(() => {
  vi.clearAllMocks();
  clearToasts();
});

describe("TrashDialog", () => {
  it("lists entries, restores one, and updates the callback", async () => {
    vi.mocked(api.listTrash).mockResolvedValue([entry]);
    vi.mocked(api.restoreTrash).mockResolvedValue([]);
    const onrestored = vi.fn();
    render(TrashDialog, { props: { onrestored, onclose: vi.fn() } });
    await waitFor(() => expect(screen.getByText("Removed Book")).toBeTruthy());
    expect(screen.getByText(/EPUB · PDF/)).toBeTruthy();
    await fireEvent.click(screen.getByTestId("trash-restore"));
    await waitFor(() => expect(api.restoreTrash).toHaveBeenCalledWith(entry.entry));
    expect(onrestored).toHaveBeenCalledWith([]);
    await waitFor(() => expect(screen.getByTestId("trash-empty-state")).toBeTruthy());
  });

  it("requires confirmation before emptying Trash", async () => {
    vi.mocked(api.listTrash).mockResolvedValue([entry]);
    vi.mocked(api.emptyTrash).mockResolvedValue(1);
    render(TrashDialog, { props: { onrestored: vi.fn(), onclose: vi.fn() } });
    await waitFor(() => expect(screen.getByText("Removed Book")).toBeTruthy());
    await fireEvent.click(screen.getByTestId("trash-empty"));
    expect(api.emptyTrash).not.toHaveBeenCalled();
    await fireEvent.click(screen.getByText("Cancel"));
    expect(screen.getByText("Removed Book")).toBeTruthy();
    await fireEvent.click(screen.getByTestId("trash-empty"));
    await fireEvent.click(screen.getByText("Delete permanently"));
    await waitFor(() => expect(api.emptyTrash).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(screen.getByTestId("trash-empty-state")).toBeTruthy());
  });

  it("shows an error and keeps the row when restore fails", async () => {
    vi.mocked(api.listTrash).mockResolvedValue([entry]);
    vi.mocked(api.restoreTrash).mockRejectedValue(new Error("no such entry"));
    render(TrashDialog, { props: { onrestored: vi.fn(), onclose: vi.fn() } });
    await waitFor(() => expect(screen.getByText("Removed Book")).toBeTruthy());
    await fireEvent.click(screen.getByTestId("trash-restore"));
    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("no such entry"));
    expect(screen.getByText("Removed Book")).toBeTruthy();
  });
});
