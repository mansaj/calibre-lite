import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import ToastHost from "./ToastHost.svelte";
import { clearToasts, pushToast } from "../toast.svelte";

afterEach(() => {
  clearToasts();
  vi.useRealTimers();
});

describe("ToastHost", () => {
  it("auto-dismisses success toasts after 4 seconds", async () => {
    vi.useFakeTimers();
    render(ToastHost);
    pushToast("Saved");
    await Promise.resolve();
    expect(screen.getByText("Saved")).toBeTruthy();
    await vi.advanceTimersByTimeAsync(4000);
    expect(screen.queryByText("Saved")).toBeNull();
  });

  it("keeps error alerts until dismissed", async () => {
    vi.useFakeTimers();
    render(ToastHost);
    pushToast("Something broke", "error");
    await Promise.resolve();
    await vi.advanceTimersByTimeAsync(10000);
    expect(screen.getByRole("alert").textContent).toContain("Something broke");
    await fireEvent.click(screen.getByLabelText("Dismiss"));
    await Promise.resolve();
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
