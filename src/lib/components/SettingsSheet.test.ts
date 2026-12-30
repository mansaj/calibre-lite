import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";

vi.mock("../api", () => ({
  getSettings: vi.fn(),
  appVersion: vi.fn().mockResolvedValue("0.10.0"),
  checkForUpdate: vi.fn(),
  installUpdate: vi.fn(),
  openUpdatePage: vi.fn(),
  setAutoFetchMetadata: vi.fn().mockResolvedValue(undefined),
  setMetadataSources: vi.fn().mockResolvedValue(undefined),
  setGoogleApiKey: vi.fn().mockResolvedValue(undefined),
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
  vi.mocked(api.appVersion).mockResolvedValue("0.10.0");
  vi.mocked(api.checkForUpdate).mockReset();
  vi.mocked(api.installUpdate).mockReset();
  vi.mocked(api.openUpdatePage).mockReset();
  vi.mocked(api.getSettings).mockReset();
  vi.mocked(api.getSettings).mockResolvedValue({
    auto_fetch_metadata: false,
    watch_folder: null,
    metadata_sources: { google_books: true, open_library: true, internet_archive: true },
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
      expect(api.setMetadataSources).toHaveBeenCalledWith({
        google_books: false,
        open_library: true,
        internet_archive: true,
      }),
    );
    expect(google.getAttribute("aria-checked")).toBe("false");
    expect(ol.getAttribute("aria-checked")).toBe("true");
    await waitFor(() => expect(screen.getByText(/Google Books metadata source disabled/)).toBeTruthy());
  });
});


describe("SettingsSheet Google API key", () => {
  it("saves and clears a masked Google Books API key", async () => {
    renderSheet();
    const input = (await waitFor(() =>
      screen.getByLabelText("Google Books API key"),
    )) as HTMLInputElement;
    expect(input.type).toBe("password");
    await fireEvent.input(input, { target: { value: "  key-123  " } });
    await fireEvent.click(screen.getByRole("button", { name: "Save key" }));
    await waitFor(() => expect(api.setGoogleApiKey).toHaveBeenCalledWith("key-123"));
    expect(input.value).toBe("");
    expect(input.placeholder).toMatch(/API key saved/);
    await fireEvent.click(screen.getByRole("button", { name: "Clear" }));
    await waitFor(() => expect(api.setGoogleApiKey).toHaveBeenCalledWith(null));
    expect(input.placeholder).toBe("Paste Google Books API key");
  });

  it("shows the Internet Archive switch and toggles it", async () => {
    renderSheet();
    const ia = (await waitFor(() =>
      screen.getByRole("switch", { name: "Internet Archive metadata source" }),
    )) as HTMLButtonElement;
    expect(ia.getAttribute("aria-checked")).toBe("true");
    await fireEvent.click(ia);
    await waitFor(() =>
      expect(api.setMetadataSources).toHaveBeenCalledWith({
        google_books: true,
        open_library: true,
        internet_archive: false,
      }),
    );
  });
});


describe("SettingsSheet updates", () => {
  const available = {
    current_version: "0.10.0",
    latest_version: "0.11.0",
    update_available: true,
    release_url: "https://github.com/mansaj/calibre-lite/releases/tag/v0.11.0",
    release_notes: "Adds in-app updates.",
    published_at: "2026-12-30T20:00:00Z",
    asset_name: "Calibre.Lite_0.11.0_aarch64.dmg",
    asset_url:
      "https://github.com/mansaj/calibre-lite/releases/download/v0.11.0/Calibre.Lite_0.11.0_aarch64.dmg",
    asset_digest: "sha256:abc",
    asset_size: 7000000,
  };

  it("checks for an update, shows the install button and installs it", async () => {
    vi.mocked(api.checkForUpdate).mockResolvedValue(available);
    vi.mocked(api.installUpdate).mockResolvedValue("Update installed — restarting Calibre Lite…");
    renderSheet();
    await waitFor(() => expect(screen.getByText(/Calibre Lite v0\.10\.0/)).toBeTruthy());
    await fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    const install = await waitFor(() => screen.getByRole("button", { name: "Install v0.11.0" }));
    expect(screen.getByText("v0.11.0 is available.")).toBeTruthy();
    await fireEvent.click(install);
    await waitFor(() =>
      expect(api.installUpdate).toHaveBeenCalledWith(
        available.asset_url,
        available.asset_name,
        "sha256:abc",
      ),
    );
    await waitFor(() =>
      expect(screen.getByText("Update installed — restarting Calibre Lite…")).toBeTruthy(),
    );
  });

  it("reports when the app is up to date", async () => {
    vi.mocked(api.checkForUpdate).mockResolvedValue({
      ...available,
      latest_version: "0.10.0",
      update_available: false,
    });
    renderSheet();
    await waitFor(() => screen.getByRole("button", { name: "Check for updates" }));
    await fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    await waitFor(() => expect(screen.getByText("You're up to date (v0.10.0).")).toBeTruthy());
    expect(screen.queryByRole("button", { name: /Install v/ })).toBeNull();
  });
});
