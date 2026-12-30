import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import RatingStars from "./RatingStars.svelte";

describe("RatingStars", () => {
  it("fills stars up to the value and reports clicks", async () => {
    const onchange = vi.fn();
    render(RatingStars, { props: { value: 3, onchange } });
    const stars = screen.getAllByRole("button");
    expect(stars.length).toBe(5);
    expect(stars[0].getAttribute("aria-pressed")).toBe("true");
    expect(stars[2].getAttribute("aria-pressed")).toBe("true");
    expect(stars[3].getAttribute("aria-pressed")).toBe("false");
    await fireEvent.click(stars[4]);
    expect(onchange).toHaveBeenCalledWith(5);
  });
});
