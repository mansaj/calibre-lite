import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { within } from "@testing-library/dom";
import App from "./App.svelte";
import * as api from "./lib/api";
import * as dialog from "./lib/dialog";
import * as events from "./lib/events";
import type { Book, KindleSettingsView } from "./lib/filter";
import { resetActivity } from "./lib/activity.svelte";
import { clearToasts } from "./lib/toast.svelte";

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
  applyCoverUrl: vi.fn(),
  getSettings: vi.fn(),
  setAutoFetchMetadata: vi.fn(),
  setWatchFolder: vi.fn(),
  importCalibre: vi.fn(),
  findDuplicates: vi.fn(),
  mergeBooks: vi.fn(),
  sendToKindleUsb: vi.fn(),
  convertToKindle: vi.fn(),
  fetchMetadata: vi.fn(),
  coverThumbUrl: vi.fn(),
  listTrash: vi.fn(),
  restoreTrash: vi.fn(),
  emptyTrash: vi.fn(),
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
  onWatchError: vi.fn(),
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
  vi.resetAllMocks();
  resetActivity();
  clearToasts();
  vi.mocked(api.coverThumbUrl).mockResolvedValue(null);
  vi.mocked(events.onFileDrop).mockResolvedValue(() => {});
  vi.mocked(events.onLibraryChanged).mockResolvedValue(() => {});
  vi.mocked(events.onWatchError).mockResolvedValue(() => {});
  vi.mocked(api.getSettings).mockResolvedValue({
    auto_fetch_metadata: false,
    watch_folder: null,
  });
  vi.mocked(api.getKindleSettings).mockResolvedValue(emptySettings);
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

    await fireEvent.input(screen.getByLabelText("Search title, author, tags, series, ISBN"), {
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
    await fireEvent.click(screen.getByLabelText("Send The Sample Book to Kindle"));

    await waitFor(() => expect(screen.getByRole("dialog", { name: "Settings" })).toBeTruthy());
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
    await fireEvent.click(screen.getByLabelText("Send The Sample Book to Kindle"));
    await waitFor(() => expect(screen.getByRole("dialog", { name: "Settings" })).toBeTruthy());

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

    await fireEvent.click(screen.getByText("Save Kindle settings"));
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
    await fireEvent.click(screen.getByLabelText("Send The Sample Book to Kindle"));
    await waitFor(() => expect(api.sendToKindle).toHaveBeenCalledWith("book-1", "epub"));
  });

  it("shows the send error and leaves the book unsent", async () => {
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks).mockResolvedValue([book]);
    vi.mocked(api.getKindleSettings).mockResolvedValue(readySettings);
    vi.mocked(api.sendToKindle).mockRejectedValue("SMTP authentication failed");

    render(App);
    await waitFor(() => expect(screen.getByTestId("book-card")).toBeTruthy());
    await fireEvent.click(screen.getByLabelText("Send The Sample Book to Kindle"));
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
    await fireEvent.click(screen.getByLabelText("Send The Sample Book to Kindle"));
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
    meta: { title: "A Mind at Play", author: "Jimmy Soni", tags: ["sci-fi"] },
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
    expect(screen.getByTestId("details-drawer")).toBeTruthy();
    expect(screen.getByTestId("file-path").textContent).toBe(
      "/home/reader/books/book-1/sample.epub",
    );
    expect(screen.getByText(/EPUB — sample\.epub \(10 KB\)/)).toBeTruthy();
    expect(screen.getByText(/PDF — sample\.pdf \(2\.0 MB\)/)).toBeTruthy();

    await fireEvent.click(cardByTitle("A Mind at Play"), { ctrlKey: true });
    expect(screen.getByTestId("selected-count").textContent).toBe("2 selected");
    expect(screen.queryByTestId("details-drawer")).toBeNull();
    expect(screen.queryByTestId("details-drawer")).toBeNull();
    const sends = screen
      .getAllByText("Send to Kindle")
      .filter((el) => el.tagName === "BUTTON") as HTMLButtonElement[];
    expect(sends.every((b) => b.disabled)).toBe(true);

    await fireEvent.click(cardByTitle("A Mind at Play"), { ctrlKey: true });
    expect(screen.getByTestId("selected-count").textContent).toBe("1 selected");
    expect(screen.getByTestId("details-drawer")).toBeTruthy();
    const enabledSends = (screen.getAllByText("Send to Kindle") as HTMLButtonElement[]).filter(
      (b) => !b.disabled,
    );
    expect(enabledSends.length).toBeGreaterThan(0);
  });

  it("selects all visible books only, and Esc clears the selection", async () => {
    await renderWith([twoFormat, other]);
    await fireEvent.input(screen.getByLabelText("Search title, author, tags, series, ISBN"), {
      target: { value: "mind" },
    });
    await waitFor(() => expect(screen.getAllByTestId("book-card")).toHaveLength(1));

    const toolbar = screen.getByTestId("context-bar");
    await fireEvent.click(within(toolbar).getByText("Select all"));
    expect(screen.getByTestId("selected-count").textContent).toBe("1 selected");

    await fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(screen.queryByTestId("selected-count")).toBeNull());
    expect(screen.queryByTestId("details-drawer")).toBeNull();
  });

  it("removes selected books after confirming", async () => {
    await renderWith([twoFormat, other]);
    vi.mocked(api.deleteBooks).mockResolvedValue([other]);

    await fireEvent.click(cardByTitle("The Sample Book"));
    const toolbar = screen.getByTestId("context-bar");
    await fireEvent.click(within(toolbar).getByText("Remove"));

    const dialog = screen.getByRole("dialog", { name: "Remove 1 book?" });
    expect(within(dialog).getByText("Remove 1 book?")).toBeTruthy();
    await fireEvent.click(within(dialog).getByText("Remove"));

    await waitFor(() => expect(api.deleteBooks).toHaveBeenCalledWith(["book-1"]));
    await waitFor(() => expect(screen.getAllByTestId("book-card")).toHaveLength(1));
    await waitFor(() =>
      expect(screen.getByText(/Removed 1 book to Trash/)).toBeTruthy(),
    );
    expect(screen.queryByTestId("selected-count")).toBeNull();
  });

  it("keeps the selection when removal fails", async () => {
    await renderWith([twoFormat, other]);
    vi.mocked(api.deleteBooks).mockRejectedValue("no such book: book-1");

    await fireEvent.click(cardByTitle("The Sample Book"));
    const toolbar = screen.getByTestId("context-bar");
    await fireEvent.click(within(toolbar).getByText("Remove"));
    const dialog = screen.getByRole("dialog", { name: "Remove 1 book?" });
    await fireEvent.click(within(dialog).getByText("Remove"));

    await waitFor(() => expect(screen.getByText(/Remove failed: no such book/)).toBeTruthy());
    expect(screen.getByTestId("selected-count").textContent).toBe("1 selected");
    expect(screen.getAllByTestId("book-card")).toHaveLength(2);
  });

  it("bulk edits the tag across the selection", async () => {
    await renderWith([twoFormat, other]);
    const tagged = (b: Book): Book => ({ ...b, meta: { ...b.meta, tags: ["sci-fi"] } });
    vi.mocked(api.updateBooks).mockResolvedValue([tagged(twoFormat), tagged(other)]);

    await fireEvent.click(cardByTitle("The Sample Book"));
    await fireEvent.click(cardByTitle("A Mind at Play"), { ctrlKey: true });
    const toolbar = screen.getByTestId("context-bar");
    await fireEvent.click(within(toolbar).getByText("Edit metadata"));

    const dialog = screen.getByRole("dialog", { name: "Edit 2 books" });
    expect(within(dialog).getByText("Edit 2 books")).toBeTruthy();
    await fireEvent.change(within(dialog).getByLabelText("Tag action"), {
      target: { value: "set" },
    });
    await fireEvent.input(within(dialog).getByLabelText("New tag"), {
      target: { value: "sci-fi" },
    });
    await fireEvent.click(within(dialog).getByText("Save"));

    await waitFor(() =>
      expect(api.updateBooks).toHaveBeenCalledWith(["book-1", "book-2"], { tags: ["sci-fi"] }),
    );
    await waitFor(() => expect(screen.getByText(/Updated 2 books/)).toBeTruthy());
  });

  it("filters by format and tag chips and offers clearing empty results", async () => {
    await renderWith([twoFormat, other]);
    const filterBar = screen.getByTestId("context-bar");

    await fireEvent.click(within(filterBar).getByText("EPUB"));
    await waitFor(() => expect(screen.getAllByTestId("book-card")).toHaveLength(1));
    expect(screen.getByText("The Sample Book")).toBeTruthy();

    await fireEvent.click(within(filterBar).getByText("sci-fi"));
    await waitFor(() => expect(screen.getByTestId("no-results")).toBeTruthy());
    expect(screen.getByText("No books match the current filters.")).toBeTruthy();

    const noResults = screen.getByTestId("no-results");
    await fireEvent.click(within(noResults).getByText("Clear search and filters"));
    await waitFor(() => expect(screen.getAllByTestId("book-card")).toHaveLength(2));
  });

  it("sorts the grid from the sort control", async () => {
    await renderWith([twoFormat, other]);
    const filterBar = screen.getByTestId("context-bar");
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

  it("applies only the metadata fields and cover the user ticks", async () => {
    await renderWith([book]);
    const candidate = {
      title: "The Sample Book",
      author: "Ada Author",
      year: 1921,
      source: "openlibrary",
      tags: ["Fiction"],
      publisher: "Acme Press",
      language: "en",
      isbn: "9783161484100",
      cover_url: "https://covers.openlibrary.org/b/id/12345-L.jpg",
      cover_preview: "data:image/png;base64,AAAA",
    };
    vi.mocked(api.fetchMetadata).mockResolvedValue({
      candidates: [{ ...candidate, identifiers: { isbn: candidate.isbn }, has_cover: true, has_summary: true }],
      covers: [
        {
          source: "openlibrary",
          label: "Open Library",
          url: candidate.cover_url,
          width: 600,
          height: 900,
          preview: candidate.cover_preview,
        },
      ],
      errors: [],
    });
    const updated: Book = {
      ...book,
      meta: { ...book.meta, year: 1921, tags: ["Fiction"], language: "en", isbn: "9783161484100" },
    };
    vi.mocked(api.updateBook).mockResolvedValue(updated);
    vi.mocked(api.applyCoverUrl).mockResolvedValue({
      book: { ...updated, meta: { ...updated.meta, cover: "cover.jpg" } },
      cover_applied: true,
      cover_error: null,
    });

    await fireEvent.click(screen.getByLabelText("Fetch metadata for The Sample Book"));
    const sheet = await waitFor(() => screen.getByRole("dialog", { name: "Fetch metadata" }));
    await waitFor(() => expect(within(sheet).getByText("Acme Press")).toBeTruthy());
    const publisherBox = within(sheet).getByLabelText("Use suggested Publisher") as HTMLInputElement;
    expect(publisherBox.checked).toBe(true);
    await fireEvent.click(publisherBox);
    const tagsBox = within(sheet).getByLabelText("Use suggested Tags") as HTMLInputElement;
    expect(tagsBox.checked).toBe(true);
    expect(
      (within(sheet).getByAltText("Open Library cover") as HTMLImageElement).getAttribute("src"),
    ).toBe("data:image/png;base64,AAAA");

    await fireEvent.click(within(sheet).getByRole("button", { name: /Apply selected/ }));
    await waitFor(() =>
      expect(api.updateBook).toHaveBeenCalledWith(book.id, {
        tags: ["Fiction"],
        year: 1921,
        language: "en",
        identifiers: { isbn: "9783161484100" },
      }),
    );
    await waitFor(() =>
      expect(api.applyCoverUrl).toHaveBeenCalledWith(book.id, candidate.cover_url),
    );
    await waitFor(() => expect(screen.getByText("Metadata and cover updated.")).toBeTruthy());
  });

  it("requires ticking an existing field and reports a skipped cover", async () => {
    await renderWith([book]);
    const candidate = {
      title: "Fresh Title",
      author: "Ada Author",
      year: null,
      source: "openlibrary",
      cover_url: "https://covers.openlibrary.org/b/id/1-L.jpg",
    };
    vi.mocked(api.fetchMetadata).mockResolvedValue({
      candidates: [{ ...candidate, has_cover: true, sources: ["Open Library"] }],
      covers: [
        {
          source: "openlibrary",
          label: "Open Library",
          url: "https://covers.openlibrary.org/b/id/1-L.jpg",
          width: 100,
          height: 150,
          preview: "data:image/jpeg;base64,AAAA",
        },
      ],
      errors: [],
    });
    const updated: Book = { ...book, meta: { ...book.meta, title: "Fresh Title" } };
    vi.mocked(api.updateBook).mockResolvedValue(updated);
    vi.mocked(api.applyCoverUrl).mockResolvedValue({
      book: updated,
      cover_applied: false,
      cover_error: "cover data is not a JPEG, PNG, GIF or WebP image",
    });

    await fireEvent.click(screen.getByLabelText("Fetch metadata for The Sample Book"));
    const sheet = await waitFor(() => screen.getByRole("dialog", { name: "Fetch metadata" }));
    const titleBox = (await waitFor(() =>
      within(sheet).getByLabelText("Use suggested Title"),
    )) as HTMLInputElement;
    expect(titleBox.checked).toBe(true);
    await fireEvent.click(within(sheet).getByRole("button", { name: /Apply selected/ }));
    await waitFor(() => expect(api.updateBook).toHaveBeenCalledWith(book.id, { title: "Fresh Title" }));
    await waitFor(() => expect(screen.getByText(/cover skipped/)).toBeTruthy());
    expect(screen.getAllByText("Fresh Title").length).toBeGreaterThan(0);
  });

  it("settings sheet toggles auto-fetch and sets a watch folder", async () => {
    await renderWith([book]);
    vi.mocked(api.setAutoFetchMetadata).mockResolvedValue(undefined);
    vi.mocked(dialog.pickDirectory).mockResolvedValue("/home/reader/inbox");
    vi.mocked(api.setWatchFolder).mockResolvedValue([book]);

    await fireEvent.click(screen.getByRole("button", { name: "More actions" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Settings" }));
    const sheet = await waitFor(() => screen.getByRole("dialog", { name: "Settings" }));
    const toggle = within(sheet).getByRole("switch", { name: "Auto-fetch metadata for new imports" });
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

    await fireEvent.click(screen.getByRole("button", { name: "More actions" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Find duplicates" }));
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

describe("v0.4 studio", () => {
  const bookOne: Book = {
    id: "book-1",
    meta: { title: "Book One", author: "Ada Author" },
    formats: [{ ext: "epub", filename: "one.epub", bytes: 10 }],
    added_at: "2026-12-29T00:00:00Z",
  };
  const bookTwo: Book = {
    id: "book-2",
    meta: { title: "Book Two", author: "Grace Writer" },
    formats: [{ ext: "pdf", filename: "two.pdf", bytes: 20 }],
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

  it("handles keyboard shortcuts: /, ?, Ctrl+A, Ctrl+E, and Esc", async () => {
    await renderWith([bookOne, bookTwo]);

    await fireEvent.keyDown(window, { key: "/" });
    expect(document.activeElement).toBe(screen.getByLabelText("Search title, author, tags, series, ISBN"));
    (document.activeElement as HTMLElement).blur();

    await fireEvent.keyDown(window, { key: "?" });
    await waitFor(() =>
      expect(screen.getByRole("dialog", { name: "Keyboard shortcuts" })).toBeTruthy(),
    );
    await fireEvent.keyDown(document.activeElement!, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

    await fireEvent.keyDown(window, { key: "a", ctrlKey: true });
    await waitFor(() => expect(screen.getByTestId("selected-count").textContent).toBe("2 selected"));

    await fireEvent.keyDown(window, { key: "e", ctrlKey: true });
    expect(screen.queryByRole("dialog")).toBeNull();

    await fireEvent.click(cardByTitle("Book One"));
    await fireEvent.keyDown(window, { key: "e", ctrlKey: true });
    await waitFor(() => expect(screen.getByRole("dialog", { name: "Edit metadata" })).toBeTruthy());
    await fireEvent.keyDown(document.activeElement!, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(screen.getByTestId("selected-count").textContent).toBe("1 selected");
  });

  it("reviews suggestions book by book for a multi-book selection", async () => {
    await renderWith([bookOne, bookTwo]);
    const candidate = {
      title: "Book One",
      author: "Ada Author",
      year: 1999,
      source: "openlibrary",
    };
    vi.mocked(api.fetchMetadata)
      .mockResolvedValueOnce({ candidates: [{ ...candidate, sources: ["Open Library"] }], covers: [], errors: [] })
      .mockResolvedValueOnce({ candidates: [], covers: [], errors: [] });
    vi.mocked(api.updateBook).mockResolvedValue({
      ...bookOne,
      meta: { ...bookOne.meta, year: 1999 },
    });

    await fireEvent.click(cardByTitle("Book One"));
    await fireEvent.click(cardByTitle("Book Two"), { ctrlKey: true });
    await fireEvent.click(
      within(screen.getByTestId("context-bar")).getByText("Fetch metadata"),
    );

    const first = await waitFor(() =>
      screen.getByRole("dialog", { name: "Metadata review · 1 of 2" }),
    );
    await waitFor(() => expect(within(first).getByLabelText("Use suggested Pubdate")).toBeTruthy());
    await fireEvent.click(within(first).getByRole("button", { name: /Apply & next/ }));
    await waitFor(() =>
      expect(api.updateBook).toHaveBeenCalledWith("book-1", { year: 1999 }),
    );

    const second = await waitFor(() =>
      screen.getByRole("dialog", { name: "Metadata review · 2 of 2" }),
    );
    await waitFor(() =>
      expect(within(second).getByText(/No candidates found/)).toBeTruthy(),
    );
    await fireEvent.click(within(second).getByText("Skip"));
    await waitFor(() => expect(screen.getByText("Applied to 1 book, skipped 1.")).toBeTruthy());
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

describe("v0.5 background jobs, trash and search", () => {
  const bookOne: Book = {
    id: "book-1",
    meta: { title: "Book One", author: "Ada Author" },
    formats: [{ ext: "epub", filename: "one.epub", bytes: 10 }],
    added_at: "2026-12-29T00:00:00Z",
  };
  const unknownBook: Book = {
    id: "book-2",
    meta: { title: "Plain Import", author: "Unknown author" },
    formats: [{ ext: "epub", filename: "plain.epub", bytes: 12 }],
    added_at: "2026-12-29T00:00:00Z",
  };

  async function renderWith(list: Book[]) {
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks).mockResolvedValue(list);
    render(App);
    await waitFor(() => expect(screen.getAllByTestId("book-card")).toHaveLength(list.length));
  }

  it("shows a blocking import overlay and ignores a second import start", async () => {
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks).mockResolvedValue([]);
    vi.mocked(dialog.pickFiles).mockResolvedValue(["/tmp/a.epub"]);
    let finish!: (value: { books: Book[]; auto_fetched: number }) => void;
    vi.mocked(api.importFiles).mockReturnValue(
      new Promise((resolve) => {
        finish = resolve;
      }),
    );
    render(App);
    await waitFor(() => expect(screen.getByTestId("empty-state")).toBeTruthy());
    await fireEvent.click(screen.getByText("Import books"));

    const overlay = await waitFor(() => screen.getByTestId("import-overlay"));
    expect(overlay.textContent).toContain("Importing 1 file…");
    const addButton = screen.getByRole("button", { name: /Working…/ }) as HTMLButtonElement;
    expect(addButton.disabled).toBe(true);
    // Clicking the import button again while the first import is running is a no-op.
    await fireEvent.click(screen.getByText("Import books"));
    expect(dialog.pickFiles).toHaveBeenCalledTimes(1);
    expect(api.importFiles).toHaveBeenCalledTimes(1);

    finish({ books: [bookOne], auto_fetched: 0 });
    await waitFor(() => expect(screen.getByTestId("book-card")).toBeTruthy());
    expect(screen.queryByTestId("import-overlay")).toBeNull();
  });

  it("runs auto-fetch as a visible background job with progress and errors", async () => {
    vi.mocked(api.getSettings).mockResolvedValue({ auto_fetch_metadata: true, watch_folder: null });
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks)
      .mockResolvedValueOnce([])
      .mockResolvedValueOnce([unknownBook]);
    vi.mocked(dialog.pickFiles).mockResolvedValue(["/tmp/plain.epub"]);
    vi.mocked(api.importFiles).mockResolvedValue({ books: [unknownBook], auto_fetched: 0 });
    vi.mocked(api.fetchMetadata)
      .mockResolvedValueOnce({
        candidates: [
          {
            title: "Plain Import",
            author: "Ada Author",
            year: 1921,
            source: "openlibrary",
            publisher: "Acme Press",
            cover_url: "https://example.test/c.jpg",
          },
        ],
        covers: [],
        errors: [],
      })
      .mockRejectedValueOnce(new Error("Open Library is rate limiting requests"));
    vi.mocked(api.updateBook).mockResolvedValue({
      ...unknownBook,
      meta: { ...unknownBook.meta, author: "Ada Author", year: 1921, publisher: "Acme Press" },
    });
    vi.mocked(api.applyCoverUrl).mockResolvedValue({
      book: unknownBook,
      cover_applied: false,
      cover_error: null,
    });
    vi.mocked(events.onFileDrop).mockImplementation(async (cb) => {
      (globalThis as { __drop?: (p: string[]) => void }).__drop = cb;
      return () => {};
    });

    render(App);
    await waitFor(() => expect(screen.getByTestId("empty-state")).toBeTruthy());
    await fireEvent.click(screen.getByText("Import books"));
    await waitFor(() => expect(api.fetchMetadata).toHaveBeenCalledWith("book-2"));

    await fireEvent.click(screen.getByRole("button", { name: /Activity/ }));
    const panel = await waitFor(() => screen.getByTestId("activity-panel"));
    await waitFor(() => expect(within(panel).getByText(/Filled 1 of 1 book/)).toBeTruthy());
    expect(within(panel).getByText("Auto-fetching metadata")).toBeTruthy();
    expect(api.updateBook).toHaveBeenCalledWith("book-2", {
      author: "Ada Author",
      year: 1921,
      publisher: "Acme Press",
    });
  });

  it("reports a failed auto-fetch item in the Activity panel", async () => {
    vi.mocked(api.getSettings).mockResolvedValue({ auto_fetch_metadata: true, watch_folder: null });
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks).mockResolvedValue([]);
    vi.mocked(dialog.pickFiles).mockResolvedValue(["/tmp/plain.epub"]);
    vi.mocked(api.importFiles).mockResolvedValue({ books: [unknownBook], auto_fetched: 0 });
    vi.mocked(api.fetchMetadata).mockRejectedValue(
      new Error("Open Library is rate limiting requests"),
    );

    render(App);
    await waitFor(() => expect(screen.getByTestId("empty-state")).toBeTruthy());
    await fireEvent.click(screen.getByText("Import books"));
    await fireEvent.click(screen.getByRole("button", { name: /Activity/ }));
    const panel = await waitFor(() => screen.getByTestId("activity-panel"));
    await waitFor(() =>
      expect(within(panel).getByText(/rate limiting requests/)).toBeTruthy(),
    );
    expect(within(panel).getByText("Needs attention")).toBeTruthy();
  });

  it("shows watch-folder imports and deduplicates repeated watch errors", async () => {
    let changed!: (payload: unknown) => void;
    let failed!: (message: string) => void;
    vi.mocked(events.onLibraryChanged).mockImplementation(async (cb) => {
      changed = cb;
      return () => {};
    });
    vi.mocked(events.onWatchError).mockImplementation(async (cb) => {
      failed = cb;
      return () => {};
    });
    await renderWith([bookOne]);

    changed([bookOne, unknownBook]);
    await waitFor(() =>
      expect(screen.getByText(/Watch folder imported 1 book/)).toBeTruthy(),
    );
    failed("could not read metadata: bad.epub");
    failed("could not read metadata: bad.epub");
    await fireEvent.click(screen.getByRole("button", { name: /Activity/ }));
    const panel = await waitFor(() => screen.getByTestId("activity-panel"));
    expect(within(panel).getByText("Watch folder import")).toBeTruthy();
    expect(within(panel).getByText(/Plain Import/)).toBeTruthy();
    expect(within(panel).getByText("Watch folder import failed")).toBeTruthy();
    expect(within(panel).getByText(/could not read metadata: bad\.epub/)).toBeTruthy();
    expect(within(panel).getByText(/Still failing/)).toBeTruthy();
  });

  it("restores a book from Trash and permanently empties Trash after confirmation", async () => {
    const entry = {
      entry: "book-1-1700000000",
      book_id: "book-1",
      title: "Book One",
      author: "Ada Author",
      formats: ["epub"],
      bytes: 1024,
      trashed_at: 1700000000,
      reason: "removed",
    };
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks).mockResolvedValue([]);
    vi.mocked(api.listTrash)
      .mockResolvedValueOnce([entry])
      .mockResolvedValueOnce([entry]);
    vi.mocked(api.restoreTrash).mockResolvedValue([bookOne]);
    vi.mocked(api.emptyTrash).mockResolvedValue(1);
    render(App);
    await waitFor(() => expect(screen.getByTestId("empty-state")).toBeTruthy());

    await fireEvent.click(screen.getByRole("button", { name: "More actions" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Trash…" }));
    const sheet = await waitFor(() => screen.getByRole("dialog", { name: "Trash" }));
    await waitFor(() => expect(within(sheet).getByText("Book One")).toBeTruthy());
    await fireEvent.click(within(sheet).getByTestId("trash-restore"));
    await waitFor(() => expect(api.restoreTrash).toHaveBeenCalledWith(entry.entry));
    await waitFor(() => expect(screen.getByTestId("book-card")).toBeTruthy());
    await waitFor(() => expect(within(sheet).getByTestId("trash-empty-state")).toBeTruthy());

    // Reopen with one entry and empty Trash through the confirmation step.
    await fireEvent.click(within(sheet).getByText("Close"));
    await fireEvent.click(screen.getByRole("button", { name: "More actions" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Trash…" }));
    const sheet2 = await waitFor(() => screen.getByRole("dialog", { name: "Trash" }));
    await fireEvent.click(within(sheet2).getByTestId("trash-empty"));
    expect(within(sheet2).getByTestId("trash-confirm").textContent).toContain("Permanently delete 1 item");
    await fireEvent.click(within(sheet2).getByText("Delete permanently"));
    await waitFor(() => expect(api.emptyTrash).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(within(sheet2).getByTestId("trash-empty-state")).toBeTruthy());
  });

  it("filters with search operators from the search box", async () => {
    await renderWith([bookOne, unknownBook]);
    const search = screen.getByLabelText("Search title, author, tags, series, ISBN");
    await fireEvent.input(search, { target: { value: "is:no-cover" } });
    await waitFor(() => expect(screen.getAllByTestId("book-card")).toHaveLength(2));
    await fireEvent.input(search, { target: { value: "author:ada" } });
    await waitFor(() => expect(screen.getAllByTestId("book-card")).toHaveLength(1));
    expect(screen.getByText("Book One")).toBeTruthy();
    await fireEvent.input(search, { target: { value: "zzz" } });
    await waitFor(() => expect(screen.getByTestId("no-results").textContent).toContain("zzz"));
  });
});
