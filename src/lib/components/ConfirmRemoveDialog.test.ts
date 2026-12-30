import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import ConfirmRemoveDialog from "./ConfirmRemoveDialog.svelte";

describe("ConfirmRemoveDialog", () => {
  it("names the count and the trash location", () => {
    render(ConfirmRemoveDialog, { props: { count: 2, onconfirm: vi.fn(), oncancel: vi.fn() } });
    expect(screen.getByText("Remove 2 books?")).toBeTruthy();
    expect(screen.getByText(/\.calibre-lite\/trash/)).toBeTruthy();
  });

  it("uses the singular for one book", () => {
    render(ConfirmRemoveDialog, { props: { count: 1, onconfirm: vi.fn(), oncancel: vi.fn() } });
    expect(screen.getByText("Remove 1 book?")).toBeTruthy();
  });

  it("calls onconfirm and oncancel from their buttons", async () => {
    const onconfirm = vi.fn();
    const oncancel = vi.fn();
    render(ConfirmRemoveDialog, { props: { count: 1, onconfirm, oncancel } });
    await fireEvent.click(screen.getByText("Cancel"));
    expect(oncancel).toHaveBeenCalled();
    expect(onconfirm).not.toHaveBeenCalled();
    await fireEvent.click(screen.getByText("Remove"));
    expect(onconfirm).toHaveBeenCalled();
  });
});
