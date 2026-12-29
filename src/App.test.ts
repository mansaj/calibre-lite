import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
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
});

describe("App", () => {
  it("shows the setup screen when no library is configured and lists books after choosing one", async () => {
    vi.mocked(api.getLibraryPath).mockResolvedValue(null);
    vi.mocked(dialog.pickDirectory).mockResolvedValue("/home/reader/books");
    vi.mocked(api.setLibrary).mockResolvedValue([book]);

    render(App);
    await waitFor(() => expect(screen.getByText("Choose your library folder")).toBeTruthy());
    expect(screen.queryByTestId("book-card")).toBeNull();

    await fireEvent.click(screen.getByText("Choose library folder"));
    await waitFor(() => expect(screen.getByTestId("book-card")).toBeTruthy());
    expect(api.setLibrary).toHaveBeenCalledWith("/home/reader/books");
    expect(screen.getByText("The Sample Book")).toBeTruthy();
  });

  it("shows the empty state for an empty library and imports files", async () => {
    vi.mocked(api.getLibraryPath).mockResolvedValue("/home/reader/books");
    vi.mocked(api.listBooks).mockResolvedValue([]);
    vi.mocked(dialog.pickFiles).mockResolvedValue(["/tmp/a.epub"]);
    vi.mocked(api.importFiles).mockResolvedValue([book]);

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
    vi.mocked(api.importFolder).mockResolvedValue([book]);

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
    vi.mocked(api.importFiles).mockResolvedValue([book]);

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
