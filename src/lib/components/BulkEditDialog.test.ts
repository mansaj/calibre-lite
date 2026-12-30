import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import BulkEditDialog from "./BulkEditDialog.svelte";

describe("BulkEditDialog", () => {
  it("disables Save until a field is changed", async () => {
    const onsave = vi.fn();
    render(BulkEditDialog, { props: { count: 2, onsave, onclose: vi.fn() } });
    const save = screen.getByText("Save") as HTMLButtonElement;
    expect(save.disabled).toBe(true);
    await fireEvent.click(save);
    expect(onsave).not.toHaveBeenCalled();
  });

  it("sends Set tag and Clear series as a MetaPatch", async () => {
    const onsave = vi.fn().mockResolvedValue(undefined);
    render(BulkEditDialog, { props: { count: 3, onsave, onclose: vi.fn() } });
    await fireEvent.change(screen.getByLabelText("Tag action"), { target: { value: "set" } });
    await fireEvent.input(screen.getByLabelText("New tag"), { target: { value: "sci-fi" } });
    await fireEvent.change(screen.getByLabelText("Series action"), { target: { value: "clear" } });
    await fireEvent.click(screen.getByText("Save"));
    await waitFor(() => expect(onsave).toHaveBeenCalledWith({ tags: ["sci-fi"], series: null }));
  });

  it("treats Set with an empty value as Clear", async () => {
    const onsave = vi.fn().mockResolvedValue(undefined);
    render(BulkEditDialog, { props: { count: 1, onsave, onclose: vi.fn() } });
    await fireEvent.change(screen.getByLabelText("Tag action"), { target: { value: "set" } });
    await fireEvent.click(screen.getByText("Save"));
    await waitFor(() => expect(onsave).toHaveBeenCalledWith({ tags: [] }));
  });

  it("shows the API error and stays open", async () => {
    const onsave = vi.fn().mockRejectedValue("no such book: x");
    const onclose = vi.fn();
    render(BulkEditDialog, { props: { count: 1, onsave, onclose } });
    await fireEvent.change(screen.getByLabelText("Tag action"), { target: { value: "clear" } });
    await fireEvent.click(screen.getByText("Save"));
    await waitFor(() =>
      expect(screen.getByRole("alert").textContent).toContain("no such book: x"),
    );
    expect(onclose).not.toHaveBeenCalled();
  });
});
