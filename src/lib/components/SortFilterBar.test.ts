import { describe, expect, it } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import SortFilterBar from "./SortFilterBar.svelte";

describe("SortFilterBar", () => {
  it("toggles a format chip", async () => {
    render(SortFilterBar, { props: { formats: ["epub", "pdf"], tags: [] } });
    const chips = screen.getAllByText("PDF");
    const pdf = chips.find((el) => el.tagName === "BUTTON") as HTMLButtonElement;
    expect(pdf.getAttribute("aria-pressed")).toBe("false");
    await fireEvent.click(pdf);
    expect(pdf.getAttribute("aria-pressed")).toBe("true");
  });

  it("toggles sort direction", async () => {
    render(SortFilterBar, { props: {} });
    expect(screen.getByLabelText("Toggle sort direction").textContent).toContain("Ascending");
    await fireEvent.click(screen.getByLabelText("Toggle sort direction"));
    expect(screen.getByLabelText("Toggle sort direction").textContent).toContain("Descending");
  });
});
