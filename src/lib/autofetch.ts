// Auto-fetch runner: fills only empty metadata for eligible imported books, one
// book at a time, so the Activity panel can show progress and per-book errors.
import type { Book, Candidate, MetaPatch } from "./filter";

export interface AutoFetchApi {
  fetchMetadata(id: string): Promise<Candidate[]>;
  updateBook(id: string, patch: MetaPatch): Promise<Book>;
  applyCoverUrl(
    id: string,
    url: string,
  ): Promise<{ book: Book; cover_applied: boolean; cover_error: string | null }>;
}

export interface AutoFetchProgress {
  index: number;
  total: number;
  book: Book;
  outcome: "filled" | "skipped" | "error";
  message?: string;
}

export interface AutoFetchSummary {
  filled: number;
  skipped: number;
  failed: number;
}

export function needsAutoFetch(book: Book): boolean {
  const author = (book.meta.author ?? "").trim().toLowerCase();
  return author === "" || author === "unknown author";
}

// Only fields that are empty right now; existing values are never overwritten.
export function emptyFieldPatch(book: Book, candidate: Candidate): MetaPatch {
  const meta = book.meta;
  const patch: MetaPatch = {};
  if (needsAutoFetch(book) && candidate.author.trim() !== "" && candidate.author.trim() !== "Unknown author") {
    patch.author = candidate.author;
  }
  if (meta.title.trim() === "" && candidate.title.trim() !== "") {
    patch.title = candidate.title;
  }
  if ((meta.tags ?? []).length === 0 && (candidate.tags ?? []).length > 0) {
    patch.tags = candidate.tags;
  }
  if (meta.year == null && candidate.year != null) {
    patch.year = candidate.year;
  }
  if ((meta.publisher ?? "").trim() === "" && (candidate.publisher ?? "").trim() !== "") {
    patch.publisher = candidate.publisher ?? null;
  }
  if ((meta.language ?? "").trim() === "" && (candidate.language ?? "").trim() !== "") {
    patch.language = candidate.language ?? null;
  }
  if ((meta.isbn ?? "").trim() === "" && (candidate.isbn ?? "").trim() !== "") {
    patch.isbn = candidate.isbn ?? null;
  }
  return patch;
}

export async function runAutoFetch(
  books: Book[],
  api: AutoFetchApi,
  onProgress: (progress: AutoFetchProgress) => void,
): Promise<AutoFetchSummary> {
  const eligible = books.filter(needsAutoFetch);
  const total = eligible.length;
  let filled = 0;
  let skipped = 0;
  let failed = 0;
  for (let i = 0; i < eligible.length; i++) {
    const book = eligible[i];
    try {
      const candidates = await api.fetchMetadata(book.id);
      const top = candidates[0];
      if (!top) {
        skipped++;
        onProgress({ index: i + 1, total, book, outcome: "skipped", message: "No candidates found" });
        continue;
      }
      const patch = emptyFieldPatch(book, top);
      const coverUrl = book.meta.cover ? null : (top.cover_url ?? null);
      if (Object.keys(patch).length === 0 && !coverUrl) {
        skipped++;
        onProgress({ index: i + 1, total, book, outcome: "skipped", message: "Already complete" });
        continue;
      }
      let updated = book;
      if (Object.keys(patch).length > 0) {
        updated = await api.updateBook(book.id, patch);
      }
      if (coverUrl) {
        try {
          const outcome = await api.applyCoverUrl(book.id, coverUrl);
          updated = outcome.book;
        } catch {
          // A failed cover must not discard the text fields that were filled.
        }
      }
      filled++;
      onProgress({ index: i + 1, total, book: updated, outcome: "filled" });
    } catch (e) {
      failed++;
      onProgress({
        index: i + 1,
        total,
        book,
        outcome: "error",
        message: e instanceof Error ? e.message : String(e),
      });
    }
  }
  return { filled, skipped, failed };
}
