import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import DialogHarness from "./__tests__/DialogHarness.svelte";

describe("Dialog", () => {
  it("moves focus into the dialog and traps Tab", async () => {
    render(DialogHarness, { props: {} });
    const first = screen.getByText("First") as HTMLButtonElement;
    const last = screen.getByText("Last") as HTMLButtonElement;
    const close = screen.getByLabelText("Close") as HTMLButtonElement;
    await waitFor(() => expect(document.activeElement).toBe(first));

    last.focus();
    await fireEvent.keyDown(last, { key: "Tab" });
    expect(document.activeElement).toBe(close);

    close.focus();
    await fireEvent.keyDown(close, { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(last);
  });

  it("closes on Escape and restores focus to the opener", async () => {
    const onclose = vi.fn();
    render(DialogHarness, { props: { onclose } });
    await waitFor(() => expect(screen.getByRole("dialog", { name: "Test dialog" })).toBeTruthy());
    await fireEvent.keyDown(document.activeElement!, { key: "Escape" });
    expect(onclose).toHaveBeenCalledTimes(1);
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(document.activeElement?.textContent?.trim()).toBe("Opener");
  });

  it("ignores Escape when not dismissible", async () => {
    const onclose = vi.fn();
    render(DialogHarness, { props: { onclose, dismissible: false } });
    const first = await waitFor(() => screen.getByText("First"));
    await waitFor(() => expect(document.activeElement).toBe(first));
    await fireEvent.keyDown(document.activeElement!, { key: "Escape" });
    expect(onclose).not.toHaveBeenCalled();
  });
});
