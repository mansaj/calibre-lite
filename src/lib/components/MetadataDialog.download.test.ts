import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";

vi.mock("../api", () => ({
  fetchMetadata: vi.fn(),
  coverThumbUrl: vi.fn().mockResolvedValue(null),
}));

import * as api from "../api";
import MetadataDialog from "./MetadataDialog.svelte";
import type { Book, FetchOutcome } from "../filter";

const book: Book = {
  id: "b1",
  meta: {
    title: "Old Title",
    author: "Ada Author",
    tags: ["Fiction"],
    year: 2000,
    publisher: null,
    language: "en",
    isbn: null,
  },
  formats: [{ ext: "epub", filename: "s.epub", bytes: 10 }],
  added_at: "2026-01-01T00:00:00Z",
};

const outcome: FetchOutcome = {
  candidates: [
    {
      title: "Fresh Title",
      author: "Ada Author",
      year: 2001,
      source: "googlebooks",
      sources: ["Google Books", "Open Library"],
      tags: ["Space", "New"],
      rating: 4.5,
      publisher: "Acme Press",
      pubdate: "2001-02-03",
      comments: "A new summary",
      language: "en",
      isbn: "9783161484100",
      identifiers: { isbn: "9783161484100", google: "g1" },
      field_sources: {
        title: "Open Library",
        tags: "Open Library",
        comments: "Google Books",
        rating: "Average",
      },
      has_cover: true,
      has_summary: true,
    },
    {
      title: "Other Result",
      author: "Someone Else",
      year: 1999,
      source: "openlibrary",
      sources: ["Open Library"],
      publisher: "Other Press",
      has_cover: false,
      has_summary: false,
    },
  ],
  covers: [
    {
      source: "openlibrary",
      label: "Open Library",
      url: "https://covers.openlibrary.org/b/id/1-L.jpg",
      width: 600,
      height: 900,
      preview: "data:image/jpeg;base64,AAA",
    },
    {
      source: "googlebooks",
      label: "Google Books",
      url: "https://books.google.com/books/content?id=g1&zoom=0",
      width: 300,
      height: 450,
      preview: "data:image/jpeg;base64,BBB",
    },
  ],
  errors: [{ source: "Open Library", message: "rate limiting requests" }],
};

function renderSuggest(onapply = vi.fn().mockResolvedValue(undefined)) {
  render(MetadataDialog, {
    props: {
      book,
      initialMode: "suggest",
      onsave: vi.fn(),
      onapply,
      onclose: vi.fn(),
    } as never,
  });
  return { onapply };
}

beforeEach(() => {
  vi.mocked(api.fetchMetadata).mockReset();
  vi.mocked(api.fetchMetadata).mockResolvedValue(outcome);
});

describe("MetadataDialog download flow", () => {
  it("shows results with source badges and flags, and keeps results usable when a source fails", async () => {
    renderSuggest();
    const sheet = await waitFor(() => screen.getByRole("dialog", { name: "Fetch metadata" }));
    await waitFor(() => expect(within(sheet).getAllByText("Fresh Title").length).toBeGreaterThan(0));
    expect(within(sheet).getByText("Google Books + Open Library")).toBeTruthy();
    expect(within(sheet).getByText("Has cover ✓")).toBeTruthy();
    expect(within(sheet).getByText("Has summary ✓")).toBeTruthy();
    expect(within(sheet).getByText(/Open Library: rate limiting requests/)).toBeTruthy();
    expect(within(sheet).getAllByRole("option").length).toBe(2);

    await fireEvent.click(within(sheet).getByRole("option", { name: /Other Result/ }));
    await waitFor(() => expect(within(sheet).getByText("Other Press")).toBeTruthy());
    expect(within(sheet).getAllByText("Other Result").length).toBeGreaterThan(0);
  });

  it("defaults fields to checked, supports merge tags, unchecking, and applying the chosen cover", async () => {
    const { onapply } = renderSuggest();
    const sheet = await waitFor(() => screen.getByRole("dialog", { name: "Fetch metadata" }));
    const titleBox = (await waitFor(() =>
      within(sheet).getByLabelText("Use suggested Title"),
    )) as HTMLInputElement;
    expect(titleBox.checked).toBe(true);
    expect((within(sheet).getByLabelText("Use suggested Publisher") as HTMLInputElement).checked).toBe(true);
    await fireEvent.click(within(sheet).getByLabelText("Use suggested Publisher"));

    // Merge tags with the existing tag.
    const tagsRow = within(sheet).getByLabelText("Use suggested Tags").closest("tr") as HTMLElement;
    await fireEvent.click(within(tagsRow).getByRole("button", { name: "Merge" }));
    const chips = Array.from(tagsRow.querySelectorAll(".suggested .tag-chip")).map(
      (el) => el.textContent,
    );
    expect(chips).toEqual(["Fiction", "Space", "New"]);

    // Pick the second cover option (Google Books).
    const coverGroup = within(sheet).getByRole("radiogroup", { name: "Choose cover" });
    const googleCover = within(coverGroup).getByRole("radio", { name: /Google Books/ });
    await fireEvent.click(googleCover);
    expect(googleCover.getAttribute("aria-checked")).toBe("true");

    await fireEvent.click(within(sheet).getByRole("button", { name: /Apply selected/ }));
    await waitFor(() => expect(onapply).toHaveBeenCalled());
    const [patch, coverUrl] = onapply.mock.calls[0];
    expect(patch.title).toBe("Fresh Title");
    expect(patch.tags).toEqual(["Fiction", "Space", "New"]);
    expect(patch.rating).toBe(4.5);
    expect(patch.pubdate).toBe("2001-02-03");
    expect(patch.year).toBe(2001);
    expect(patch.comments).toBe("A new summary");
    expect(patch.identifiers).toEqual({ isbn: "9783161484100", google: "g1" });
    expect(patch.publisher).toBeUndefined();
    expect(coverUrl).toBe("https://books.google.com/books/content?id=g1&zoom=0");
  });

  it("keeping the current cover applies null for the cover", async () => {
    const { onapply } = renderSuggest();
    const sheet = await waitFor(() => screen.getByRole("dialog", { name: "Fetch metadata" }));
    const coverGroup = await waitFor(() =>
      within(sheet).getByRole("radiogroup", { name: "Choose cover" }),
    );
    await fireEvent.click(within(coverGroup).getByRole("radio", { name: /Keep current/ }));
    await fireEvent.click(within(sheet).getByRole("button", { name: /Apply selected/ }));
    await waitFor(() => expect(onapply).toHaveBeenCalled());
    expect(onapply.mock.calls[0][1]).toBeNull();
  });

  it("edit mode saves rating, pubdate, comments and identifiers and rejects bad values", async () => {
    const onsave = vi.fn().mockResolvedValue(undefined);
    render(MetadataDialog, {
      props: { book, initialMode: "edit", onsave, onapply: vi.fn(), onclose: vi.fn() } as never,
    });
    await fireEvent.input(screen.getByLabelText("Rating"), { target: { value: "7" } });
    await fireEvent.input(screen.getByLabelText("Pubdate"), { target: { value: "20-1" } });
    await fireEvent.click(screen.getByText("Save"));
    expect(screen.getByText(/Rating must be between 0 and 5/)).toBeTruthy();
    expect(screen.getByText(/Published date must be/)).toBeTruthy();
    expect(onsave).not.toHaveBeenCalled();

    await fireEvent.input(screen.getByLabelText("Rating"), { target: { value: "4.5" } });
    await fireEvent.input(screen.getByLabelText("Pubdate"), { target: { value: "2001-02-03" } });
    await fireEvent.input(screen.getByLabelText("Comments"), { target: { value: "New summary" } });
    await fireEvent.input(screen.getByLabelText("ISBN"), { target: { value: "9783161484100" } });
    await fireEvent.input(screen.getByLabelText("Identifiers"), { target: { value: "google: g1" } });
    await fireEvent.click(screen.getByText("Save"));
    await waitFor(() =>
      expect(onsave).toHaveBeenCalledWith({
        rating: 4.5,
        pubdate: "2001-02-03",
        comments: "New summary",
        identifiers: { google: "g1", isbn: "9783161484100" },
      }),
    );
  });
});


describe("MetadataDialog fetch states", () => {
  it("shows a spinner while searching, then renders result rows as list options", async () => {
    let resolveFetch!: (value: FetchOutcome) => void;
    vi.mocked(api.fetchMetadata).mockReturnValue(
      new Promise<FetchOutcome>((resolve) => {
        resolveFetch = resolve;
      }),
    );
    renderSuggest();
    const sheet = await waitFor(() => screen.getByRole("dialog", { name: "Fetch metadata" }));
    expect(within(sheet).getByRole("status").textContent).toMatch(/Searching Google Books/);
    resolveFetch({ ...outcome, errors: [] });
    await waitFor(() => expect(within(sheet).getAllByRole("option").length).toBe(2));
    expect(within(sheet).getByRole("listbox", { name: "Metadata results" })).toBeTruthy();
    expect(within(sheet).getAllByText("Fresh Title").length).toBeGreaterThan(0);
  });

  it("retry in a source alert re-runs the fetch", async () => {
    renderSuggest();
    const sheet = await waitFor(() => screen.getByRole("dialog", { name: "Fetch metadata" }));
    await waitFor(() => expect(within(sheet).getByText(/rate limiting requests/)).toBeTruthy());
    expect(api.fetchMetadata).toHaveBeenCalledTimes(1);
    await fireEvent.click(within(sheet).getByRole("button", { name: "Retry" }));
    await waitFor(() => expect(api.fetchMetadata).toHaveBeenCalledTimes(2));
  });
});


describe("MetadataDialog duplicate tag chips", () => {
  it("renders tags that split into duplicate words with applied subjects", async () => {
    vi.mocked(api.fetchMetadata).mockResolvedValue({
      ...outcome,
      candidates: [
        {
          ...outcome.candidates[0],
          tags: ["Fiction", "Fiction, science fiction, general", "Fiction"],
        },
      ],
      covers: [],
    });
    renderSuggest();
    const sheet = await waitFor(() => screen.getByRole("dialog", { name: "Fetch metadata" }));
    await waitFor(() => expect(within(sheet).getAllByText("Fiction").length).toBeGreaterThan(0));
    const tagsRow = within(sheet).getByText("Tags").closest("tr") as HTMLElement;
    const chips = Array.from(tagsRow.querySelectorAll(".suggested .tag-chip")).map(
      (el) => el.textContent,
    );
    expect(chips).toContain("Fiction");
    expect(chips).toContain("science fiction");
    expect(chips).toContain("general");
  });
});


describe("MetadataDialog API key error", () => {
  it("offers a Settings button for Google API key errors and calls onopensettings", async () => {
    vi.mocked(api.fetchMetadata).mockResolvedValue({
      ...outcome,
      errors: [
        {
          source: "Google Books",
          message:
            "Google Books quota/rate limit reached — add a Google Books API key in Settings or try again later",
        },
      ],
    });
    const onopensettings = vi.fn();
    render(MetadataDialog, {
      props: {
        book,
        initialMode: "suggest",
        onsave: vi.fn(),
        onapply: vi.fn(),
        onclose: vi.fn(),
        onopensettings,
      } as never,
    });
    const sheet = await waitFor(() => screen.getByRole("dialog", { name: "Fetch metadata" }));
    const btn = await waitFor(() => within(sheet).getByRole("button", { name: "Settings" }));
    await fireEvent.click(btn);
    expect(onopensettings).toHaveBeenCalledTimes(1);
  });
});
