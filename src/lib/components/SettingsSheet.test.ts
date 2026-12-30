import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";

vi.mock("../api", () => ({
  getSettings: vi.fn(),
  setAutoFetchMetadata: vi.fn().mockResolvedValue(undefined),
  setMetadataSources: vi.fn().mockResolvedValue(undefined),
  setWatchFolder: vi.fn(),
  getKindleSettings: vi.fn().mockResolvedValue({ settings: { kindle_address: "", smtp_host: "", smtp_port: 465, smtp_user: "" }, has_password: false }),
  saveKindleSettings: vi.fn(),
  testSmtp: vi.fn(),
}));
vi.mock("../dialog", () => ({ pickDirectory: vi.fn() }));

import * as api from "../api";
import SettingsSheet from "./SettingsSheet.svelte";
import type { Book } from "../filter";

function renderSheet() {
  const onwatch = vi.fn();
  render(SettingsSheet, {
    props: { onsavekindle: vi.fn(), ontestkindle: vi.fn(), onwatch, onclose: vi.fn() } as never,
  });
  return { onwatch };
}

beforeEach(() => {
  vi.mocked(api.getSettings).mockReset();
  vi.mocked(api.getSettings).mockResolvedValue({
    auto_fetch_metadata: false,
    watch_folder: null,
    metadata_sources: { google_books: true, open_library: true },
  });
  vi.mocked(api.setMetadataSources).mockClear();
});

describe("SettingsSheet metadata sources", () => {
  it("shows both sources on and toggles one without changing the other", async () => {
    renderSheet();
    const google = (await waitFor(() =>
      screen.getByRole("switch", { name: "Google Books metadata source" }),
    )) as HTMLButtonElement;
    const ol = screen.getByRole("switch", { name: "Open Library metadata source" }) as HTMLButtonElement;
    expect(google.getAttribute("aria-checked")).toBe("true");
    expect(ol.getAttribute("aria-checked")).toBe("true");

    await fireEvent.click(google);
    await waitFor(() =>
      expect(api.setMetadataSources).toHaveBeenCalledWith({ google_books: false, open_library: true }),
    );
    expect(google.getAttribute("aria-checked")).toBe("false");
    expect(ol.getAttribute("aria-checked")).toBe("true");
    await waitFor(() => expect(screen.getByText(/Google Books metadata source disabled/)).toBeTruthy());
  });
});
