<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "../api";
  import {
    bookTags,
    type Book,
    type Candidate,
    type CoverOption,
    type FetchOutcome,
    type MetaPatch,
  } from "../filter";
  import {
    formatIdentifiers,
    identifierMap,
    mergedText,
    parseIdentifiers,
    patchFromRows,
    suggestionRows,
    validatePubdate,
    validateRating,
    type FieldKey,
  } from "../metadata";
  import CoverDialog from "./CoverDialog.svelte";
  import Dialog from "./Dialog.svelte";
  import Icon from "./Icon.svelte";
  import RatingStars from "./RatingStars.svelte";
  import TagInput from "./TagInput.svelte";

  let {
    book,
    initialMode = "edit",
    queue = null,
    onsave,
    onapply,
    onskip,
    onstop,
    onclose,
    oncoverchange,
    onopensettings,
  }: {
    book: Book;
    initialMode?: "edit" | "suggest";
    queue?: { index: number; total: number } | null;
    onsave: (patch: MetaPatch) => Promise<void> | void;
    onapply: (patch: MetaPatch, coverUrl: string | null) => Promise<void> | void;
    onskip?: () => void;
    onstop?: () => void;
    onclose: () => void;
    oncoverchange?: (book: Book, removed?: boolean) => void;
    onopensettings?: () => void;
  } = $props();

  let mode = $state<"edit" | "fetch">(initialMode === "suggest" ? "fetch" : "edit");
  const inQueue = $derived(queue !== null);

  // Edit form state
  let title = $state(book.meta.title);
  let author = $state(book.meta.author);
  let series = $state(book.meta.series ?? "");
  let seriesIndex = $state(book.meta.series_index != null ? String(book.meta.series_index) : "");
  let tags = $state<string[]>([...bookTags(book)]);
  let year = $state(book.meta.year != null ? String(book.meta.year) : "");
  let publisher = $state(book.meta.publisher ?? "");
  let language = $state(book.meta.language ?? "");
  let isbn = $state(book.meta.isbn ?? "");
  let rating = $state(book.meta.rating != null ? String(book.meta.rating) : "");
  let pubdate = $state(book.meta.pubdate ?? "");
  let comments = $state(book.meta.comments ?? "");
  const initialOtherIds = identifierMap(book.meta);
  delete initialOtherIds.isbn;
  let otherIdentifiers = $state(formatIdentifiers(initialOtherIds));
  let fieldErrors = $state<Record<string, string>>({});
  let errorSummary = $state<string | null>(null);
  let formError = $state<string | null>(null);
  let busy = $state(false);
  let currentCover = $state<string | null>(null);
  let coverDialogOpen = $state(false);
  let coverBusy = $state(false);

  // Fetch state
  let outcome = $state<FetchOutcome>({ candidates: [], covers: [], errors: [] });
  let candidateIndex = $state(0);
  let fetchLoading = $state(false);
  let fetchError = $state<string | null>(null);
  let fetchedOnce = $state(false);
  let checked = $state<Set<FieldKey>>(new Set());
  let merged = $state<Set<FieldKey>>(new Set());
  let coverChoice = $state<string>("keep");
  let coversExpanded = $state(true);
  let summary = $state<string | null>(null);

  const ratingValue = $derived.by(() => {
    const trimmed = rating.trim();
    if (trimmed === "") {
      return null;
    }
    const n = Number(trimmed);
    return Number.isFinite(n) ? n : null;
  });
  const candidate = $derived<Candidate | null>(outcome.candidates[candidateIndex] ?? null);
  const suggestions = $derived(candidate ? suggestionRows(book, candidate) : []);
  const covers = $derived<CoverOption[]>(outcome.covers);
  const chosenCoverUrl = $derived.by(() => {
    if (coverChoice.startsWith("new:")) {
      return covers[Number(coverChoice.slice(4))]?.url ?? null;
    }
    return null;
  });
  const coverSelected = $derived(chosenCoverUrl !== null);
  const selectedCount = $derived(
    suggestions.filter((s) => checked.has(s.key)).length + (coverSelected ? 1 : 0),
  );
  const dialogTitle = $derived(
    inQueue
      ? `Metadata review · ${(queue?.index ?? 0) + 1} of ${queue?.total ?? 1}`
      : mode === "fetch"
        ? "Fetch metadata"
        : "Edit metadata",
  );

  onMount(() => {
    const onWindowError = (event: ErrorEvent) => {
      fetchError = `Unexpected error: ${event.message}`;
      fetchLoading = false;
    };
    window.addEventListener("error", onWindowError);
    if (initialMode === "suggest") {
      void loadOutcome();
    }
    if (book.meta.cover) {
      void refreshCover();
    }
    return () => window.removeEventListener("error", onWindowError);
  });

  async function refreshCover() {
    try {
      currentCover = await api.coverThumbUrl(book.id);
    } catch {
      currentCover = null;
    }
  }

  async function coverChanged(updated: Book) {
    currentCover = updated.meta.cover ? await api.coverThumbUrl(updated.id).catch(() => null) : null;
    oncoverchange?.(updated, !updated.meta.cover);
  }

  async function removeCoverFromPanel() {
    if (!book.meta.cover) {
      return;
    }
    coverBusy = true;
    formError = null;
    try {
      const updated = await api.removeCover(book.id);
      await coverChanged(updated);
    } catch (e) {
      formError = e instanceof Error ? e.message : String(e);
    } finally {
      coverBusy = false;
    }
  }

  function resetSelection() {
    const cand = outcome.candidates[candidateIndex];
    const defaults = new Set<FieldKey>();
    if (cand) {
      for (const row of suggestionRows(book, cand)) {
        defaults.add(row.key);
      }
    }
    checked = defaults;
    merged = new Set();
    coverChoice = outcome.covers.length > 0 ? "new:0" : "keep";
  }

  async function loadOutcome() {
    fetchLoading = true;
    fetchError = null;
    try {
      const result = await api.fetchMetadata(book.id);
      outcome = result ?? { candidates: [], covers: [], errors: [] };
      candidateIndex = 0;
      fetchedOnce = true;
      resetSelection();
    } catch (e) {
      fetchError = e instanceof Error ? e.message : String(e);
    } finally {
      fetchLoading = false;
    }
  }

  function pickCandidate(index: number) {
    candidateIndex = index;
    resetSelection();
  }

  function toggleField(key: FieldKey) {
    const next = new Set(checked);
    if (next.has(key)) next.delete(key);
    else next.add(key);
    checked = next;
  }

  function toggleMerge(key: FieldKey) {
    const next = new Set(merged);
    if (next.has(key)) next.delete(key);
    else next.add(key);
    merged = next;
  }

  function setAll(on: boolean) {
    checked = on ? new Set(suggestions.map((s) => s.key)) : new Set();
  }

  function goFetch() {
    mode = "fetch";
    if (!fetchedOnce && !fetchLoading) void loadOutcome();
  }

  function sourceLabel(source: string): string {
    return source === "googlebooks"
      ? "Google Books"
      : source === "openlibrary"
        ? "Open Library"
        : source === "internetarchive"
          ? "Internet Archive"
          : source;
  }

  function publishedText(c: Candidate): string {
    return (c.pubdate ?? (c.year != null ? String(c.year) : "")) || "—";
  }

  function listChips(value: string): string[] {
    return value
      .split(",")
      .map((part) => part.trim())
      .filter((part) => part !== "");
  }

  function displayedValue(row: { key: FieldKey; suggested: string }): string {
    if (merged.has(row.key) && candidate && (row.key === "tags" || row.key === "identifiers" || row.key === "comments")) {
      return mergedText(book, candidate, row.key);
    }
    return row.suggested;
  }

  function buildPatch(): MetaPatch | null {
    const errors: Record<string, string> = {};
    const patch: MetaPatch = {};
    const t = title.trim();
    if (t === "") errors.title = "Title is required";
    else if (t !== book.meta.title) patch.title = t;
    const a = author.trim();
    if (a !== book.meta.author) patch.author = a;
    const s = series.trim();
    if (s !== (book.meta.series ?? "")) patch.series = s === "" ? null : s;
    const si = seriesIndex.trim();
    if (si !== "") {
      const n = Number(si);
      if (!Number.isFinite(n) || n < 0) {
        errors.series_index = "Series index must be a non-negative number";
      } else if (book.meta.series_index == null || Math.abs(n - book.meta.series_index) > 1e-9) {
        patch.series_index = n;
      }
    } else if (book.meta.series_index != null) {
      patch.series_index = null;
    }
    const tagList = tags.map((x) => x.trim()).filter((x) => x !== "");
    if (JSON.stringify(tagList) !== JSON.stringify(bookTags(book))) patch.tags = tagList;
    const y = year.trim();
    if (y !== "") {
      if (!/^\d{4}$/.test(y) || Number(y) < 1000 || Number(y) > 2100) {
        errors.year = "Year must be a 4-digit year between 1000 and 2100";
      } else if (book.meta.year !== Number(y)) {
        patch.year = Number(y);
      }
    } else if (book.meta.year != null) {
      patch.year = null;
    }
    const pub = publisher.trim();
    if (pub !== (book.meta.publisher ?? "")) patch.publisher = pub === "" ? null : pub;
    const lang = language.trim();
    if (lang !== (book.meta.language ?? "")) patch.language = lang === "" ? null : lang;
    const ratingError = validateRating(rating);
    if (ratingError) errors.rating = ratingError;
    else if (rating.trim() === "") {
      if (book.meta.rating != null) patch.rating = null;
    } else if (book.meta.rating == null || Math.abs(Number(rating) - book.meta.rating) > 1e-9) {
      patch.rating = Number(rating);
    }
    const pd = pubdate.trim();
    const pubdateError = validatePubdate(pd);
    if (pubdateError) errors.pubdate = pubdateError;
    else if (pd !== (book.meta.pubdate ?? "")) patch.pubdate = pd === "" ? null : pd;
    const com = comments.trim();
    if (com !== (book.meta.comments ?? "").trim()) patch.comments = com === "" ? null : com;
    const parsedIds = parseIdentifiers(otherIdentifiers);
    if (parsedIds.error) errors.identifiers = parsedIds.error;
    const code = isbn.trim().replace(/[- ]/g, "");
    const initialIds = identifierMap(book.meta);
    const nextIds: Record<string, string> = { ...parsedIds.map };
    if (code !== "") nextIds.isbn = code;
    const idsChanged =
      JSON.stringify(Object.keys(nextIds).sort().map((k) => [k, nextIds[k]])) !==
      JSON.stringify(Object.keys(initialIds).sort().map((k) => [k, initialIds[k]]));
    if (idsChanged && !parsedIds.error) patch.identifiers = nextIds;
    else if (code !== (book.meta.isbn ?? "")) patch.isbn = code === "" ? null : code;
    fieldErrors = errors;
    if (Object.keys(errors).length > 0) {
      errorSummary = "Fix the highlighted fields to save.";
      return null;
    }
    errorSummary = null;
    return patch;
  }

  async function save() {
    formError = null;
    const patch = buildPatch();
    if (!patch) return;
    if (Object.keys(patch).length === 0) {
      onclose();
      return;
    }
    busy = true;
    try {
      await onsave(patch);
    } catch (e) {
      formError = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  async function applySuggestions() {
    summary = null;
    const cand = candidate;
    if (!cand) return;
    const patch = patchFromRows(book, suggestions, checked, merged, cand);
    const coverUrl = chosenCoverUrl;
    if (Object.keys(patch).length === 0 && !coverUrl) return;
    busy = true;
    try {
      await onapply(patch, coverUrl);
    } catch (e) {
      summary = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog title={dialogTitle} size="xl" fixedBody onclose={onclose}>
  <div class="meta-topline">
    <p class="dialog-book-line"><strong>{book.meta.title}</strong> — {book.meta.author}</p>
    {#if !inQueue}
      <div class="candidate-tabs" role="tablist" aria-label="Metadata mode">
        <button class:active={mode === "edit"} role="tab" aria-selected={mode === "edit"} onclick={() => (mode = "edit")}>
          Edit metadata
        </button>
        <button class:active={mode === "fetch"} role="tab" aria-selected={mode === "fetch"} onclick={goFetch}>
          <span class="btn-icon-label"><Icon name="fetch" size={14} /> Fetch metadata</span>
        </button>
      </div>
    {/if}
  </div>

  {#if mode === "edit"}
    {#if errorSummary}<p class="error-summary" role="alert">{errorSummary}</p>{/if}
    <div class="edit-layout">
      <aside class="edit-cover" aria-label="Cover">
        {#if currentCover}
          <img src={currentCover} alt="Current cover" />
        {:else}
          <div class="cover-placeholder">No cover</div>
        {/if}
        <button disabled={coverBusy || busy} onclick={() => (coverDialogOpen = true)}>
          <span class="btn-icon-label"><Icon name="image" size={14} /> Change cover…</span>
        </button>
        {#if book.meta.cover}
          <button class="ghost" disabled={coverBusy || busy} onclick={removeCoverFromPanel}>
            Remove cover
          </button>
        {/if}
      </aside>

      <div class="edit-fields">
        <label class="field">
          <span class="field-label">Title</span>
          <input bind:value={title} aria-label="Title" data-autofocus aria-invalid={Boolean(fieldErrors.title)} />
          {#if fieldErrors.title}<span class="field-error">{fieldErrors.title}</span>{/if}
        </label>
        <label class="field">
          <span class="field-label">Authors</span>
          <input bind:value={author} aria-label="Author" />
        </label>
        <div class="edit-row">
          <label class="field">
            <span class="field-label">Series</span>
            <input bind:value={series} aria-label="Series" />
          </label>
          <label class="field">
            <span class="field-label">Series index</span>
            <input bind:value={seriesIndex} aria-label="Series index" inputmode="decimal" />
            {#if fieldErrors.series_index}<span class="field-error">{fieldErrors.series_index}</span>{/if}
          </label>
        </div>
        <div class="field">
          <span class="field-label">Rating</span>
          <div class="rating-row">
            <RatingStars value={ratingValue} disabled={busy} onchange={(v) => (rating = v == null ? "" : String(v))} />
            <input
              class="rating-input"
              bind:value={rating}
              aria-label="Rating"
              placeholder="0–5"
              inputmode="decimal"
              aria-invalid={Boolean(fieldErrors.rating)}
            />
            <button type="button" class="ghost small" aria-label="Clear rating" disabled={busy || rating === ""} onclick={() => (rating = "")}>
              Clear
            </button>
          </div>
          {#if fieldErrors.rating}<span class="field-error">{fieldErrors.rating}</span>{/if}
        </div>
        <div class="field">
          <div class="field-head">
            <span class="field-label">Tags</span>
            <button type="button" class="ghost small" disabled={busy || tags.length === 0} onclick={() => (tags = [])}>
              Clear tags
            </button>
          </div>
          <TagInput bind:tags showLabel={false} />
        </div>
        <div class="edit-row">
          <label class="field">
            <span class="field-label">Publisher</span>
            <div class="field-inline">
              <input bind:value={publisher} aria-label="Publisher" />
              <button type="button" class="ghost small" aria-label="Clear publisher" disabled={busy || publisher === ""} onclick={() => (publisher = "")}>
                Clear
              </button>
            </div>
          </label>
          <label class="field">
            <span class="field-label">Language</span>
            <input bind:value={language} aria-label="Language" placeholder="en" />
          </label>
        </div>
        <div class="edit-row">
          <label class="field">
            <span class="field-label">Pubdate</span>
            <div class="field-inline">
              <input bind:value={pubdate} aria-label="Pubdate" placeholder="YYYY-MM-DD" aria-invalid={Boolean(fieldErrors.pubdate)} />
              <button type="button" class="ghost small" aria-label="Clear pubdate" disabled={busy || pubdate === ""} onclick={() => (pubdate = "")}>
                Clear
              </button>
            </div>
            {#if fieldErrors.pubdate}<span class="field-error">{fieldErrors.pubdate}</span>{/if}
          </label>
          <label class="field">
            <span class="field-label">Year</span>
            <input bind:value={year} aria-label="Year" inputmode="numeric" aria-invalid={Boolean(fieldErrors.year)} />
            {#if fieldErrors.year}<span class="field-error">{fieldErrors.year}</span>{/if}
          </label>
        </div>
        <div class="edit-row">
          <label class="field">
            <span class="field-label">ISBN</span>
            <input bind:value={isbn} aria-label="ISBN" />
          </label>
          <label class="field">
            <span class="field-label">Other identifiers</span>
            <div class="field-inline">
              <input
                bind:value={otherIdentifiers}
                aria-label="Identifiers"
                placeholder="google: abc123, openlibrary: OL1W"
                aria-invalid={Boolean(fieldErrors.identifiers)}
              />
              <button
                type="button"
                class="ghost small"
                aria-label="Clear identifiers"
                disabled={busy || (otherIdentifiers === "" && isbn === "")}
                onclick={() => {
                  otherIdentifiers = "";
                  isbn = "";
                }}
              >
                Clear
              </button>
            </div>
            {#if fieldErrors.identifiers}<span class="field-error">{fieldErrors.identifiers}</span>{/if}
          </label>
        </div>
      </div>

      <aside class="edit-comments">
        <label class="field">
          <span class="field-label">Comments</span>
          <textarea bind:value={comments} aria-label="Comments"></textarea>
        </label>
      </aside>
    </div>
    {#if formError}<p class="error" role="alert">{formError}</p>{/if}
  {:else if fetchLoading}
    <div class="fetch-layout">
      <aside class="results-pane">
        <div class="pane-title">Results</div>
        <p class="hint">Searching the enabled metadata sources…</p>
      </aside>
      <section class="compare-pane">
        {#if fetchError}<p class="error" role="alert">{fetchError}</p>{/if}
        <div class="loading-row" role="status">
          <span class="spinner" aria-hidden="true"></span>
          <span>Searching Google Books, Open Library and Internet Archive…</span>
        </div>
      </section>
    </div>
  {:else if fetchError}
    <p class="error" role="alert">{fetchError}</p>
    <div class="actions"><button onclick={loadOutcome}>Retry</button></div>
  {:else}
    <div class="fetch-layout">
      <aside class="results-pane">
        <div class="pane-title">Results</div>
        {#if outcome.candidates.length === 0}
          <p class="hint">No candidates found. Try editing the fields by hand.</p>
        {:else}
          <div class="results-list" role="listbox" aria-label="Metadata results">
            {#each outcome.candidates as c, index (index)}
              <button
                type="button"
                class="result-row"
                class:active={index === candidateIndex}
                role="option"
                aria-selected={index === candidateIndex}
                onclick={() => pickCandidate(index)}
              >
                <span class="result-main">
                  <strong>{c.title}</strong>
                  <span class="result-author">{c.author}</span>
                </span>
                <span class="result-meta">
                  <span>{publishedText(c)}</span>
                  <span class="result-source">{(c.sources ?? [sourceLabel(c.source)]).join(" + ")}</span>
                </span>
                <span class="result-flags">
                  <span class="flag" class:yes={c.has_cover}>Has cover {c.has_cover ? "✓" : "–"}</span>
                  <span class="flag" class:yes={c.has_summary}>Has summary {c.has_summary ? "✓" : "–"}</span>
                </span>
              </button>
            {/each}
          </div>
        {/if}
        {#if outcome.errors.length > 0}
          <div class="source-alert-list">
            {#each outcome.errors as err, errIndex (errIndex)}
              <div class="error source-alert" role="alert">
                <Icon name="alert" size={14} />
                <span>{err.message.startsWith(err.source) ? err.message : `${err.source}: ${err.message}`}</span>
                <div class="source-alert-actions">
                  {#if onopensettings && /api key/i.test(err.message)}
                    <button type="button" class="ghost small" onclick={onopensettings}>Settings</button>
                  {/if}
                  <button type="button" class="ghost small" onclick={loadOutcome}>Retry</button>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </aside>

      <section class="compare-pane">
        {#if candidate}
          {#if coversExpanded && (currentCover || covers.length > 0)}
            <div class="cover-picker" role="radiogroup" aria-label="Choose cover">
              <div class="cover-options">
                <button
                  type="button"
                  class="cover-option"
                  class:active={coverChoice === "keep"}
                  role="radio"
                  aria-label="Keep current"
                  aria-checked={coverChoice === "keep"}
                  title="Keep current cover"
                  onclick={() => (coverChoice = "keep")}
                >
                  {#if currentCover}
                    <img src={currentCover} alt="Current cover" />
                  {:else}
                    <span class="cover-placeholder">No cover</span>
                  {/if}
                  <span class="cover-caption">Keep current</span>
                </button>
                {#each covers as option, index (option.url)}
                  <button
                    type="button"
                    class="cover-option"
                    class:active={coverChoice === `new:${index}`}
                    role="radio"
                    aria-label={`${option.label} ${option.width}×${option.height}`}
                    aria-checked={coverChoice === `new:${index}`}
                    title={`${option.label} — ${option.width}×${option.height}`}
                    onclick={() => (coverChoice = `new:${index}`)}
                  >
                    <img src={option.preview} alt={`${option.label} cover`} />
                    <span class="cover-caption">{option.label}</span>
                    <span class="cover-dim">{option.width}×{option.height}</span>
                  </button>
                {/each}
              </div>
            </div>
          {/if}

          {#if suggestions.length === 0}
            <p class="hint">No changes suggested — this book already matches.</p>
          {:else}
            <div class="diff-toolbar">
              <span class="hint">{checked.size} of {suggestions.length} fields{coverSelected ? " + 1 cover" : ""} selected</span>
              {#if currentCover || covers.length > 0}
                <button
                  class="ghost small"
                  aria-expanded={coversExpanded}
                  onclick={() => (coversExpanded = !coversExpanded)}
                >
                  {coversExpanded ? "Hide covers" : `Show covers (${covers.length})`}
                </button>
              {/if}
              <button class="ghost small" onclick={() => setAll(true)}>Select all</button>
              <button class="ghost small" onclick={() => setAll(false)}>Clear</button>
            </div>
            <div class="diff-scroll">
              <table class="suggestion-table">
                <thead>
                  <tr><th></th><th>Field</th><th>Current</th><th>Suggested</th><th>Source</th></tr>
                </thead>
                <tbody>
                  {#each suggestions as s (s.key)}
                    <tr>
                      <td class="check">
                        <input type="checkbox" checked={checked.has(s.key)} aria-label={`Use suggested ${s.label}`} onchange={() => toggleField(s.key)} />
                      </td>
                      <td class="field-cell">
                        <strong>{s.label}</strong>
                        {#if s.mergeable}
                          <button
                            type="button"
                            class="merge-btn"
                            class:active={merged.has(s.key)}
                            aria-pressed={merged.has(s.key)}
                            onclick={() => toggleMerge(s.key)}
                          >
                            {merged.has(s.key) ? "Merged" : "Merge"}
                          </button>
                        {/if}
                      </td>
                      <td class="current">
                        {#if s.key === "tags" && s.current !== ""}
                          <span class="diff-tags-text" title={s.current}>{s.current}</span>
                        {:else}
                          {s.current || "—"}
                        {/if}
                      </td>
                      <td class="suggested">
                        {#if s.key === "tags"}
                          <span class="diff-tags-text" title={displayedValue(s)}>{displayedValue(s)}</span>
                        {:else if s.key === "comments"}
                          <span class="diff-comments" title={displayedValue(s)}>{displayedValue(s)}</span>
                        {:else}
                          {displayedValue(s)}
                        {/if}
                      </td>
                      <td><span class="source-badge">{s.source}</span></td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
          {/if}
          {#if summary}<p class="error" role="alert">{summary}</p>{/if}
        {/if}
      </section>
    </div>
  {/if}

  {#snippet footer()}
    {#if inQueue}
      <button onclick={() => onstop?.()}>Stop</button>
      <button onclick={() => onskip?.()}>Skip</button>
      <button class="primary" disabled={busy || selectedCount === 0} onclick={applySuggestions}>
        {busy ? "Applying…" : "Apply & next"}
      </button>
    {:else if mode === "edit"}
      <button onclick={onclose}>Cancel</button>
      <button class="primary" disabled={busy} onclick={save}>{busy ? "Saving…" : "Save"}</button>
    {:else}
      <button onclick={onclose}>Close</button>
      <button class="primary" disabled={busy || selectedCount === 0} onclick={applySuggestions}>
        {busy ? "Applying…" : `Apply selected (${selectedCount})`}
      </button>
    {/if}
  {/snippet}
</Dialog>

{#if coverDialogOpen}
  <CoverDialog
    {book}
    currentCoverUrl={currentCover}
    onupdated={coverChanged}
    onclose={() => (coverDialogOpen = false)}
  />
{/if}
