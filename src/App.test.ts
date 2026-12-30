import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { within } from "@testing-library/dom";
import App from "./App.svelte";
import * as api from "./lib/api";
import * as dialog from "./lib/dialog";
import * as events from "./lib/events";
import type { Book, KindleSettingsView } from "./lib/filter";

vi.mock("./lib/api", () => ({
  getLibraryPath: vi.fn(),
  setLibrary: vi.fn(),
  listBooks: vi.fn(),
  importFiles: vi.fn(),
  importFolder: vi.fn(),
  rebuildIndex: vi.fn(),
  openBook: vi.fn(),
  updateBook: vi.fn(),
  deleteBooks: vi.fn(),
  updateBooks: vi.fn(),
  applyCandidate: vi.fn(),
  getSettings: vi.fn(),
  setAutoFetchMetadata: vi.fn(),
  setWatchFolder: vi.fn(),
  importCalibre: vi.fn(),
  findDuplicates: vi.fn(),
  mergeBooks: vi.fn(),
  sendToKindleUsb: vi.fn(),
  convertToKindle: vi.fn(),
  fetchMetadata: vi.fn(),
  coverDataUrl: vi.fn(),
  getKindleSettings: vi.fn(),
  saveKindleSettings: vi.fn(),
  testSmtp: vi.fn(),
  sendToKindle: vi.fn(),
}));

vi.mock("./lib/dialog", () => ({
  pickDirectory: vi.fn(),
  pickFiles: vi.fn(),
}));

vi.mock("./lib/events", () => ({
  onFileDrop: vi.fn(),
  onLibraryChanged: vi.fn(),
}));

const book: Book = {
  id: "book-1",
  meta: { title: "The Sample Book", author: "Ada Author" },
  formats: [{ ext: "epub", filename: "sample.epub", bytes: 10 }],
  added_at: "2026-12-29T00:00:00Z",
};

const readySettings: KindleSettingsView = {
  settings: {
    kindle_address: "reader@kindle.com",
    smtp_host: "smtp.example.com",
    smtp_port: 465,
    smtp_user: "me@example.com",
  },
  has_password: true,
};

const emptySettings: KindleSettingsView = {
  settings: { kindle_address: "", smtp_host: "", smtp_port: 465, smtp_user: "" },
  has_password: false,
};

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(api.coverDataUrl).mockResolvedValue(null);
  vi.mocked(events.onFileDrop).mockResolvedValue(() => {});
  vi.mocked(events.onLibraryChanged).mockResolvedValue(() => {});
  vi.mocked(api.getSettings).mockResolvedValue({
    auto_fetch_metadata: false,
    watch_folder: null,
  });
});

describe("App", () => {
  it("shows the setup screen when no library is configured and lists books after choosing one", async () => {
    vi.mocked(api.getLibraryPath).mockResolvedValue(null);
    vi.mocked(dialog.pickDirectory).mockResolvedValue("/home/reader/books");
    vi.mocked(api.setLibrary).mockResolvedValue([book]);

    render(App);
    await waitFor(() => expect(screen.getByText("Set up your library")).toBeTruthy());
    expect(screen.queryByTestId("book-card")).toBeNull();
    expect(screen.getByTestId("path-calibre")).toBeTruthy();

    await fireEvent.click(screen.getByTestId("path-new"));
    await waitFor(() => expect(screen.getByTestId("book-card")).toBeTruthy());
    expect(api.setLibrary).toHaveBeenCalledWith("/home/reader/books");
    expect(screen.getByText("The Sample Book")).toBeTruthy();
  });

  it("shows the empty state for an empty library and imports files", async () => {
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks).mockResolvedValue([]);
    vi.mocked(dialog.pickFiles).mockResolvedValue(["/tmp/a.epub"]);
    vi.mocked(api.importFiles).mockResolvedValue({ books: [book], auto_fetched: 0 });

    render(App);
    await waitFor(() => expect(screen.getByTestId("empty-state")).toBeTruthy());

    await fireEvent.click(screen.getAllByText("Import books")[0]);
    await waitFor(() => expect(screen.getByTestId("book-card")).toBeTruthy());
    expect(api.importFiles).toHaveBeenCalledWith(["/tmp/a.epub"]);
  });

  it("filters the grid from the search box", async () => {
    const other: Book = {
      ...book,
      id: "book-2",
      meta: { title: "A Mind at Play", author: "Jimmy Soni" },
    };
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks).mockResolvedValue([book, other]);

    render(App);
    await waitFor(() => expect(screen.getAllByTestId("book-card")).toHaveLength(2));

    await fireEvent.input(screen.getByLabelText("Search title or author"), {
      target: { value: "mind" },
    });
    await waitFor(() => expect(screen.getAllByTestId("book-card")).toHaveLength(1));
    expect(screen.getByText("A Mind at Play")).toBeTruthy();
  });

  it("opens the settings sheet when Send to Kindle is clicked without settings", async () => {
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks).mockResolvedValue([book]);
    vi.mocked(api.getKindleSettings).mockResolvedValue(emptySettings);

    render(App);
    await waitFor(() => expect(screen.getByTestId("book-card")).toBeTruthy());
    await fireEvent.click(screen.getByText("Send to Kindle"));

    await waitFor(() => expect(screen.getByText("Send to Kindle settings")).toBeTruthy());
    expect(api.sendToKindle).not.toHaveBeenCalled();
  });

  it("saves settings then sends the book", async () => {
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks).mockResolvedValue([book]);
    vi.mocked(api.getKindleSettings)
      .mockResolvedValueOnce(emptySettings)
      .mockResolvedValueOnce(readySettings);
    vi.mocked(api.saveKindleSettings).mockResolvedValue(undefined);
    vi.mocked(api.sendToKindle).mockResolvedValue(undefined);

    render(App);
    await waitFor(() => expect(screen.getByTestId("book-card")).toBeTruthy());
    await fireEvent.click(screen.getByText("Send to Kindle"));
    await waitFor(() => expect(screen.getByText("Send to Kindle settings")).toBeTruthy());

    await fireEvent.input(screen.getByPlaceholderText("you@kindle.com"), {
      target: { value: "reader@kindle.com" },
    });
    await fireEvent.input(screen.getByPlaceholderText("smtp.gmail.com"), {
      target: { value: "smtp.example.com" },
    });
    await fireEvent.input(screen.getByPlaceholderText("you@example.com"), {
      target: { value: "me@example.com" },
    });
    const password = document.querySelector('input[type="password"]') as HTMLInputElement;
    await fireEvent.input(password, { target: { value: "app-password" } });

    await fireEvent.click(screen.getByText("Save"));
    await waitFor(() => expect(api.sendToKindle).toHaveBeenCalledWith("book-1", "epub"));
    expect(api.saveKindleSettings).toHaveBeenCalledWith(
      {
        kindle_address: "reader@kindle.com",
        smtp_host: "smtp.example.com",
        smtp_port: 465,
        smtp_user: "me@example.com",
      },
      "app-password",
    );
    await waitFor(() => expect(screen.getByText(/Sent “The Sample Book” to your Kindle/)).toBeTruthy());
  });

  it("sends directly when settings are already complete", async () => {
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks).mockResolvedValue([book]);
    vi.mocked(api.getKindleSettings).mockResolvedValue(readySettings);
    vi.mocked(api.sendToKindle).mockResolvedValue(undefined);

    render(App);
    await waitFor(() => expect(screen.getByTestId("book-card")).toBeTruthy());
    await fireEvent.click(screen.getByText("Send to Kindle"));
    await waitFor(() => expect(api.sendToKindle).toHaveBeenCalledWith("book-1", "epub"));
  });

  it("shows the send error and leaves the book unsent", async () => {
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks).mockResolvedValue([book]);
    vi.mocked(api.getKindleSettings).mockResolvedValue(readySettings);
    vi.mocked(api.sendToKindle).mockRejectedValue("SMTP authentication failed");

    render(App);
    await waitFor(() => expect(screen.getByTestId("book-card")).toBeTruthy());
    await fireEvent.click(screen.getByText("Send to Kindle"));
    await waitFor(() =>
      expect(screen.getByText(/Send failed: SMTP authentication failed/)).toBeTruthy(),
    );
  });

  it("shows an error banner when loading the library fails", async () => {
    vi.mocked(api.getLibraryPath).mockRejectedValue("database is locked");
    render(App);
    await waitFor(() =>
      expect(screen.getByText(/Could not load the library: database is locked/)).toBeTruthy(),
    );
  });
});

describe("App import and send gates", () => {
  it("imports books from a chosen folder", async () => {
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks).mockResolvedValue([]);
    vi.mocked(dialog.pickDirectory).mockResolvedValue("/home/reader/incoming");
    vi.mocked(api.importFolder).mockResolvedValue({ books: [book], auto_fetched: 0 });

    render(App);
    await waitFor(() => expect(screen.getByTestId("empty-state")).toBeTruthy());
    await fireEvent.click(screen.getAllByText("Import folder").at(-1)!);
    await waitFor(() => expect(screen.getByTestId("book-card")).toBeTruthy());
    expect(api.importFolder).toHaveBeenCalledWith("/home/reader/incoming");
  });

  it("imports files dropped onto the window", async () => {
    let drop: ((paths: string[]) => void) | null = null;
    vi.mocked(events.onFileDrop).mockImplementation(async (cb) => {
      drop = cb;
      return () => {};
    });
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks).mockResolvedValue([]);
    vi.mocked(api.importFiles).mockResolvedValue({ books: [book], auto_fetched: 0 });

    render(App);
    await waitFor(() => expect(screen.getByTestId("empty-state")).toBeTruthy());
    expect(drop).not.toBeNull();
    drop!(["/tmp/dragged.epub"]);
    await waitFor(() => expect(screen.getByTestId("book-card")).toBeTruthy());
    expect(api.importFiles).toHaveBeenCalledWith(["/tmp/dragged.epub"]);
  });

  it("refuses a MOBI book before asking for settings", async () => {
    const mobiBook: Book = {
      ...book,
      formats: [{ ext: "mobi", filename: "old.mobi", bytes: 10 }],
    };
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks).mockResolvedValue([mobiBook]);

    render(App);
    await waitFor(() => expect(screen.getByTestId("book-card")).toBeTruthy());
    await fireEvent.click(screen.getByText("Send to Kindle"));
    await waitFor(() =>
      expect(
        screen.getByText("Kindle accepts EPUB, PDF, DOCX and TXT files; .mobi is not supported"),
      ).toBeTruthy(),
    );
    expect(api.getKindleSettings).not.toHaveBeenCalled();
    expect(api.sendToKindle).not.toHaveBeenCalled();
  });

  it("shows the error and refreshes the list when an import fails", async () => {
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks)
      .mockResolvedValueOnce([])
      .mockResolvedValueOnce([book]);
    vi.mocked(dialog.pickFiles).mockResolvedValue(["/tmp/a.epub", "/tmp/bad.epub"]);
    vi.mocked(api.importFiles).mockRejectedValue("could not read metadata: b.epub");

    render(App);
    await waitFor(() => expect(screen.getByTestId("empty-state")).toBeTruthy());
    await fireEvent.click(screen.getAllByText("Import books")[0]);
    await waitFor(() => expect(screen.getByTestId("book-card")).toBeTruthy());
    expect(screen.getByText(/could not read metadata/)).toBeTruthy();
  });
});


describe("Library essentials", () => {
  const twoFormat: Book = {
    id: "book-1",
    meta: { title: "The Sample Book", author: "Ada Author", series: "Saga" },
    formats: [
      { ext: "epub", filename: "sample.epub", bytes: 10 * 1024 },
      { ext: "pdf", filename: "sample.pdf", bytes: 2 * 1024 * 1024 },
    ],
    added_at: "2026-12-29T00:00:00Z",
  };
  const other: Book = {
    id: "book-2",
    meta: { title: "A Mind at Play", author: "Jimmy Soni", tag: "sci-fi" },
    formats: [{ ext: "pdf", filename: "mind.pdf", bytes: 5 * 1024 * 1024 }],
    added_at: "2026-12-28T00:00:00Z",
  };

  function cardByTitle(title: string): HTMLElement {
    const card = screen
      .getAllByTestId("book-card")
      .find((c) => (c.textContent ?? "").includes(title));
    if (!card) {
      throw new Error(`card not found: ${title}`);
    }
    return card as HTMLElement;
  }

  async function renderWith(list: Book[]) {
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks).mockResolvedValue(list);
    render(App);
    await waitFor(() => expect(screen.getAllByTestId("book-card")).toHaveLength(list.length));
  }

  it("selects on click, extends with ctrl-click, and shows the details panel", async () => {
    await renderWith([twoFormat, other]);

    await fireEvent.click(cardByTitle("The Sample Book"));
    expect(screen.getByTestId("selected-count").textContent).toBe("1 selected");
    expect(screen.getByTestId("book-details")).toBeTruthy();
    expect(screen.getByTestId("file-path").textContent).toBe(
      "/home/reader/books/book-1/sample.epub",
    );
    expect(screen.getByText(/EPUB — sample\.epub \(10 KB\)/)).toBeTruthy();
    expect(screen.getByText(/PDF — sample\.pdf \(2\.0 MB\)/)).toBeTruthy();

    await fireEvent.click(cardByTitle("A Mind at Play"), { ctrlKey: true });
    expect(screen.getByTestId("selected-count").textContent).toBe("2 selected");
    expect(screen.queryByTestId("book-details")).toBeNull();
    expect(screen.queryByTestId("details-hint")).toBeNull();
    const sends = screen
      .getAllByText("Send to Kindle")
      .filter((el) => el.tagName === "BUTTON") as HTMLButtonElement[];
    expect(sends.every((b) => b.disabled)).toBe(true);

    await fireEvent.click(cardByTitle("A Mind at Play"), { ctrlKey: true });
    expect(screen.getByTestId("selected-count").textContent).toBe("1 selected");
    expect(screen.getByTestId("book-details")).toBeTruthy();
    const enabledSends = (screen.getAllByText("Send to Kindle") as HTMLButtonElement[]).filter(
      (b) => !b.disabled,
    );
    expect(enabledSends.length).toBeGreaterThan(0);
  });

  it("selects all visible books only, and Esc clears the selection", async () => {
    await renderWith([twoFormat, other]);
    await fireEvent.input(screen.getByLabelText("Search title or author"), {
      target: { value: "mind" },
    });
    await waitFor(() => expect(screen.getAllByTestId("book-card")).toHaveLength(1));

    const toolbar = screen.getByTestId("selection-toolbar");
    await fireEvent.click(within(toolbar).getByText("Select all"));
    expect(screen.getByTestId("selected-count").textContent).toBe("1 selected");

    await fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(screen.queryByTestId("selected-count")).toBeNull());
    expect(screen.getByTestId("details-hint")).toBeTruthy();
  });

  it("removes selected books after confirming", async () => {
    await renderWith([twoFormat, other]);
    vi.mocked(api.deleteBooks).mockResolvedValue([other]);

    await fireEvent.click(cardByTitle("The Sample Book"));
    const toolbar = screen.getByTestId("selection-toolbar");
    await fireEvent.click(within(toolbar).getByText("Remove"));

    const dialog = screen.getByRole("dialog", { name: "Remove books" });
    expect(within(dialog).getByText("Remove 1 book?")).toBeTruthy();
    await fireEvent.click(within(dialog).getByText("Remove"));

    await waitFor(() => expect(api.deleteBooks).toHaveBeenCalledWith(["book-1"]));
    await waitFor(() => expect(screen.getAllByTestId("book-card")).toHaveLength(1));
    await waitFor(() =>
      expect(screen.getByText(/Removed 1 book to the library trash/)).toBeTruthy(),
    );
    expect(screen.queryByTestId("selected-count")).toBeNull();
  });

  it("keeps the selection when removal fails", async () => {
    await renderWith([twoFormat, other]);
    vi.mocked(api.deleteBooks).mockRejectedValue("no such book: book-1");

    await fireEvent.click(cardByTitle("The Sample Book"));
    const toolbar = screen.getByTestId("selection-toolbar");
    await fireEvent.click(within(toolbar).getByText("Remove"));
    const dialog = screen.getByRole("dialog", { name: "Remove books" });
    await fireEvent.click(within(dialog).getByText("Remove"));

    await waitFor(() => expect(screen.getByText(/Remove failed: no such book/)).toBeTruthy());
    expect(screen.getByTestId("selected-count").textContent).toBe("1 selected");
    expect(screen.getAllByTestId("book-card")).toHaveLength(2);
  });

  it("bulk edits the tag across the selection", async () => {
    await renderWith([twoFormat, other]);
    const tagged = (b: Book): Book => ({ ...b, meta: { ...b.meta, tag: "sci-fi" } });
    vi.mocked(api.updateBooks).mockResolvedValue([tagged(twoFormat), tagged(other)]);

    await fireEvent.click(cardByTitle("The Sample Book"));
    await fireEvent.click(cardByTitle("A Mind at Play"), { ctrlKey: true });
    const toolbar = screen.getByTestId("selection-toolbar");
    await fireEvent.click(within(toolbar).getByText("Edit"));

    const dialog = screen.getByRole("dialog", { name: "Edit selected books" });
    expect(within(dialog).getByText("Edit 2 books")).toBeTruthy();
    await fireEvent.change(within(dialog).getByLabelText("Tag action"), {
      target: { value: "set" },
    });
    await fireEvent.input(within(dialog).getByLabelText("New tag"), {
      target: { value: "sci-fi" },
    });
    await fireEvent.click(within(dialog).getByText("Save"));

    await waitFor(() =>
      expect(api.updateBooks).toHaveBeenCalledWith(["book-1", "book-2"], { tag: "sci-fi" }),
    );
    await waitFor(() => expect(screen.getByText(/Updated 2 books/)).toBeTruthy());
  });

  it("filters by format and tag chips and offers clearing empty results", async () => {
    await renderWith([twoFormat, other]);
    const filterBar = screen.getByTestId("sort-filter");

    await fireEvent.click(within(filterBar).getByText("EPUB"));
    await waitFor(() => expect(screen.getAllByTestId("book-card")).toHaveLength(1));
    expect(screen.getByText("The Sample Book")).toBeTruthy();

    await fireEvent.click(within(filterBar).getByText("sci-fi"));
    await waitFor(() => expect(screen.getByTestId("no-results")).toBeTruthy());
    expect(screen.getByText("No books match the current filters.")).toBeTruthy();

    const noResults = screen.getByTestId("no-results");
    await fireEvent.click(within(noResults).getByText("Clear filters"));
    await waitFor(() => expect(screen.getAllByTestId("book-card")).toHaveLength(2));
  });

  it("sorts the grid from the sort control", async () => {
    await renderWith([twoFormat, other]);
    const filterBar = screen.getByTestId("sort-filter");
    await fireEvent.change(within(filterBar).getByLabelText("Sort by"), {
      target: { value: "author" },
    });
    await waitFor(() => {
      const titles = screen
        .getAllByTestId("book-card")
        .map((c) => c.querySelector(".title")?.textContent);
      expect(titles).toEqual(["The Sample Book", "A Mind at Play"]);
    });
  });
});


describe("v0.3 features", () => {
  const other: Book = {
    id: "book-2",
    meta: { title: "A Mind at Play", author: "Jimmy Soni" },
    formats: [{ ext: "pdf", filename: "mind.pdf", bytes: 20 }],
    added_at: "2026-12-28T00:00:00Z",
  };

  async function renderWith(list: Book[]) {
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks).mockResolvedValue(list);
    render(App);
    await waitFor(() => expect(screen.getAllByTestId("book-card")).toHaveLength(list.length));
  }

  function cardByTitle(title: string): HTMLElement {
    const card = screen
      .getAllByTestId("book-card")
      .find((c) => (c.textContent ?? "").includes(title));
    if (!card) {
      throw new Error(`card not found: ${title}`);
    }
    return card as HTMLElement;
  }

  it("offers both onboarding paths, asks once then imports from calibre with a default destination", async () => {
    vi.mocked(api.getLibraryPath).mockResolvedValue(null);
    vi.mocked(dialog.pickDirectory).mockResolvedValueOnce("/home/reader/calibre");
    vi.mocked(api.importCalibre).mockResolvedValue({
      books: [book],
      imported: 1,
      skipped: 0,
      auto_fetched: 0,
    });

    render(App);
    await waitFor(() => expect(screen.getByTestId("setup")).toBeTruthy());
    expect(screen.getByText("Import from Calibre")).toBeTruthy();
    expect(screen.getByText("Start a new library")).toBeTruthy();

    await fireEvent.click(screen.getByTestId("path-calibre"));
    const sheet = await waitFor(() =>
      screen.getByRole("dialog", { name: "Import from Calibre" }),
    );
    expect(dialog.pickDirectory).toHaveBeenCalledTimes(1);
    expect(within(sheet).getByTestId("calibre-source").textContent).toBe("/home/reader/calibre");
    const destInput = within(sheet).getByLabelText("New library folder") as HTMLInputElement;
    expect(destInput.value).toBe("/home/reader/Calibre Lite Library");

    await fireEvent.click(within(sheet).getByText("Import"));
    await waitFor(() =>
      expect(api.importCalibre).toHaveBeenCalledWith(
        "/home/reader/calibre",
        "/home/reader/Calibre Lite Library",
      ),
    );
    await waitFor(() => expect(screen.getByTestId("book-card")).toBeTruthy());
    expect(screen.getByText(/Imported 1 book from calibre/)).toBeTruthy();
  });

  it("lets the user pick a different destination folder before importing", async () => {
    vi.mocked(api.getLibraryPath).mockResolvedValue(null);
    vi.mocked(dialog.pickDirectory)
      .mockResolvedValueOnce("/home/reader/calibre")
      .mockResolvedValueOnce("/Volumes/Books/calibre-lite");
    vi.mocked(api.importCalibre).mockResolvedValue({
      books: [book],
      imported: 0,
      skipped: 0,
      auto_fetched: 0,
    });

    render(App);
    await waitFor(() => expect(screen.getByTestId("setup")).toBeTruthy());
    await fireEvent.click(screen.getByTestId("path-calibre"));
    const sheet = await waitFor(() =>
      screen.getByRole("dialog", { name: "Import from Calibre" }),
    );
    await fireEvent.click(within(sheet).getByText("Choose another folder…"));
    await waitFor(() =>
      expect(
        (within(sheet).getByLabelText("New library folder") as HTMLInputElement).value,
      ).toBe("/Volumes/Books/calibre-lite"),
    );
    await fireEvent.click(within(sheet).getByText("Import"));
    await waitFor(() =>
      expect(api.importCalibre).toHaveBeenCalledWith(
        "/home/reader/calibre",
        "/Volumes/Books/calibre-lite",
      ),
    );
    // Zero imported books is an error shown inside the dialog, which stays open.
    await waitFor(() =>
      expect(within(sheet).getByRole("alert").textContent).toContain("No books were found"),
    );
    expect(screen.queryByTestId("book-card")).toBeNull();
  });

  it("builds a sibling destination from a Windows calibre path", async () => {
    vi.mocked(api.getLibraryPath).mockResolvedValue(null);
    vi.mocked(dialog.pickDirectory).mockResolvedValueOnce(
      "C:\\Users\\reader\\Calibre Library",
    );
    render(App);
    await waitFor(() => expect(screen.getByTestId("setup")).toBeTruthy());
    await fireEvent.click(screen.getByTestId("path-calibre"));
    const sheet = await waitFor(() =>
      screen.getByRole("dialog", { name: "Import from Calibre" }),
    );
    expect(
      (within(sheet).getByLabelText("New library folder") as HTMLInputElement).value,
    ).toBe("C:\\Users\\reader\\Calibre Lite Library");
  });

  it("does nothing when the calibre folder pick is cancelled", async () => {
    vi.mocked(api.getLibraryPath).mockResolvedValue(null);
    vi.mocked(dialog.pickDirectory).mockResolvedValueOnce(null);
    render(App);
    await waitFor(() => expect(screen.getByTestId("setup")).toBeTruthy());
    await fireEvent.click(screen.getByTestId("path-calibre"));
    await waitFor(() => expect(dialog.pickDirectory).toHaveBeenCalledTimes(1));
    expect(screen.queryByRole("dialog", { name: "Import from Calibre" })).toBeNull();
    expect(api.importCalibre).not.toHaveBeenCalled();
  });

  it("shows candidate covers and applies metadata with the replace-cover choice", async () => {
    await renderWith([book]);
    const candidate = {
      title: "The Sample Book",
      author: "Ada Author",
      year: 1921,
      source: "openlibrary",
      cover_url: "https://covers.openlibrary.org/b/id/12345-L.jpg",
      cover_preview: "data:image/png;base64,AAAA",
    };
    vi.mocked(api.fetchMetadata).mockResolvedValue([candidate]);
    const updated = { ...book, meta: { ...book.meta, title: "The Sample Book" } };
    vi.mocked(api.applyCandidate).mockResolvedValue({
      book: updated,
      cover_applied: false,
      cover_error: null,
    });

    await fireEvent.click(cardByTitle("The Sample Book"));
    await fireEvent.click(
      within(screen.getByTestId("book-details")).getByText("Fetch metadata"),
    );
    await waitFor(() => expect(screen.getByText("Use this")).toBeTruthy());
    expect(screen.getByAltText("Cover for The Sample Book").getAttribute("src")).toBe(
      "data:image/png;base64,AAAA",
    );
    const checkbox = screen.getByLabelText("Replace cover") as HTMLInputElement;
    expect(checkbox.checked).toBe(true);
    await fireEvent.click(checkbox);

    await fireEvent.click(screen.getByText("Use this"));
    await waitFor(() =>
      expect(api.applyCandidate).toHaveBeenCalledWith(book.id, candidate, false),
    );
    await waitFor(() => expect(screen.getByText("Metadata updated.")).toBeTruthy());
  });

  it("reports a skipped cover without losing the text update", async () => {
    await renderWith([book]);
    const candidate = {
      title: "Fresh Title",
      author: "Ada Author",
      year: null,
      source: "openlibrary",
      cover_url: "https://covers.openlibrary.org/b/id/1-L.jpg",
    };
    vi.mocked(api.fetchMetadata).mockResolvedValue([candidate]);
    const updated = { ...book, meta: { ...book.meta, title: "Fresh Title" } };
    vi.mocked(api.applyCandidate).mockResolvedValue({
      book: updated,
      cover_applied: false,
      cover_error: "cover data is not a JPEG, PNG, GIF or WebP image",
    });

    await fireEvent.click(cardByTitle("The Sample Book"));
    await fireEvent.click(
      within(screen.getByTestId("book-details")).getByText("Fetch metadata"),
    );
    await waitFor(() => expect(screen.getByText("Use this")).toBeTruthy());
    expect(screen.queryByAltText("Cover for Fresh Title")).toBeNull();
    await fireEvent.click(screen.getByText("Use this"));
    await waitFor(() => expect(screen.getByText(/cover skipped/)).toBeTruthy());
    expect(screen.getAllByText("Fresh Title").length).toBeGreaterThan(0);
  });

  it("settings sheet toggles auto-fetch and sets a watch folder", async () => {
    await renderWith([book]);
    vi.mocked(api.setAutoFetchMetadata).mockResolvedValue(undefined);
    vi.mocked(dialog.pickDirectory).mockResolvedValue("/home/reader/inbox");
    vi.mocked(api.setWatchFolder).mockResolvedValue([book]);

    await fireEvent.click(screen.getByText("Settings"));
    const sheet = await waitFor(() => screen.getByRole("dialog", { name: "Settings" }));
    const toggle = within(sheet).getByRole("switch");
    expect(toggle.getAttribute("aria-checked")).toBe("false");
    await fireEvent.click(toggle);
    await waitFor(() => expect(api.setAutoFetchMetadata).toHaveBeenCalledWith(true));
    expect(toggle.getAttribute("aria-checked")).toBe("true");

    await fireEvent.click(within(sheet).getByText("Choose folder…"));
    await waitFor(() =>
      expect(api.setWatchFolder).toHaveBeenCalledWith("/home/reader/inbox"),
    );
    await waitFor(() =>
      expect(within(sheet).getByTestId("watch-folder").textContent).toBe(
        "/home/reader/inbox",
      ),
    );
  });

  it("finds duplicates and merges them into the chosen book", async () => {
    await renderWith([book, other]);
    vi.mocked(api.findDuplicates)
      .mockResolvedValueOnce([{ reason: "same title", books: [book, other] }])
      .mockResolvedValueOnce([]);
    vi.mocked(api.mergeBooks).mockResolvedValue(book);
    vi.mocked(api.listBooks).mockResolvedValue([book]);

    await fireEvent.click(screen.getByText("Find duplicates"));
    const dupSheet = await waitFor(() =>
      screen.getByRole("dialog", { name: "Find duplicates" }),
    );
    await waitFor(() => expect(within(dupSheet).getByTestId("dup-group")).toBeTruthy());
    await fireEvent.click(within(dupSheet).getByText("Merge into the chosen book"));
    await waitFor(() =>
      expect(api.mergeBooks).toHaveBeenCalledWith(book.id, [other.id]),
    );
    await waitFor(() =>
      expect(within(dupSheet).getByText("No duplicates found.")).toBeTruthy(),
    );
  });

  it("sends via USB and converts EPUB to MOBI from the details panel", async () => {
    await renderWith([book]);
    vi.mocked(api.sendToKindleUsb).mockResolvedValue("/media/joey/Kindle/documents/sample.epub");
    vi.mocked(api.convertToKindle).mockResolvedValue({
      ...book,
      formats: [...book.formats, { ext: "mobi", filename: "sample.mobi", bytes: 100 }],
    });

    await fireEvent.click(cardByTitle("The Sample Book"));
    await fireEvent.click(screen.getByText("Send via USB"));
    await waitFor(() =>
      expect(api.sendToKindleUsb).toHaveBeenCalledWith(book.id, "epub"),
    );
    await waitFor(() => expect(screen.getByText(/Copied “The Sample Book” to your Kindle/)).toBeTruthy());

    await fireEvent.click(screen.getByText("Convert for Kindle (MOBI)"));
    await waitFor(() => expect(api.convertToKindle).toHaveBeenCalledWith(book.id));
    await waitFor(() => expect(screen.getByText(/Converted “The Sample Book” to MOBI/)).toBeTruthy());
  });
});
