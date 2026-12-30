// Auto-fetch runner: fills only empty metadata for eligible imported books, one
// book at a time, so the Activity panel can show progress and per-book errors.
import { identifierMap } from "./metadata";
import type { Book, Candidate, FetchOutcome, MetaPatch } from "./filter";

export interface AutoFetchApi {
  fetchMetadata(id: string): Promise<FetchOutcome>;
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
  if (
    needsAutoFetch(book) &&
    candidate.author.trim() !== "" &&
    candidate.author.trim() !== "Unknown author"
  ) {
    patch.author = candidate.author;
  }
  if (meta.title.trim() === "" && candidate.title.trim() !== "") {
    patch.title = candidate.title;
  }
  if ((meta.series ?? "").trim() === "" && (candidate.series ?? "").trim() !== "") {
    patch.series = candidate.series ?? null;
    if (candidate.series_index != null) {
      patch.series_index = candidate.series_index;
    }
  }
  if ((meta.tags ?? []).length === 0 && (candidate.tags ?? []).length > 0) {
    patch.tags = candidate.tags;
  }
  if (meta.rating == null && candidate.rating != null) {
    patch.rating = candidate.rating;
  }
  if ((meta.publisher ?? "").trim() === "" && (candidate.publisher ?? "").trim() !== "") {
    patch.publisher = candidate.publisher ?? null;
  }
  if ((meta.pubdate ?? "").trim() === "" && (candidate.pubdate ?? "").trim() !== "") {
    patch.pubdate = candidate.pubdate ?? null;
  }
  if (meta.year == null && candidate.year != null) {
    patch.year = candidate.year;
  }
  if ((meta.language ?? "").trim() === "" && (candidate.language ?? "").trim() !== "") {
    patch.language = candidate.language ?? null;
  }
  if ((meta.isbn ?? "").trim() === "" && (candidate.isbn ?? "").trim() !== "") {
    patch.isbn = candidate.isbn ?? null;
  }
  if ((meta.comments ?? "").trim() === "" && (candidate.comments ?? "").trim() !== "") {
    patch.comments = candidate.comments ?? null;
  }
  // Fill missing identifier keys without dropping or overwriting existing ones.
  const current = identifierMap(meta);
  const candidateIds = candidate.identifiers ?? {};
  const missing: Record<string, string> = {};
  for (const [key, value] of Object.entries(candidateIds)) {
    if (!(key in current) && value.trim() !== "") {
      missing[key] = value;
    }
  }
  if (Object.keys(missing).length > 0) {
    patch.identifiers = { ...current, ...missing };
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
      const outcome = await api.fetchMetadata(book.id);
      const top = outcome.candidates[0];
      if (!top) {
        skipped++;
        const detail = outcome.errors.length
          ? `${outcome.errors[0].source}: ${outcome.errors[0].message}`
          : "No candidates found";
        onProgress({ index: i + 1, total, book, outcome: "skipped", message: detail });
        continue;
      }
      const patch = emptyFieldPatch(book, top);
      const coverUrl = book.meta.cover
        ? null
        : (outcome.covers[0]?.url ?? top.cover_url ?? null);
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
          const coverOutcome = await api.applyCoverUrl(book.id, coverUrl);
          updated = coverOutcome.book;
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
