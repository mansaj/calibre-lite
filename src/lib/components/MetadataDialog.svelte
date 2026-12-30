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
  import Dialog from "./Dialog.svelte";
  import Icon from "./Icon.svelte";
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
  }: {
    book: Book;
    initialMode?: "edit" | "suggest";
    queue?: { index: number; total: number } | null;
    onsave: (patch: MetaPatch) => Promise<void> | void;
    onapply: (patch: MetaPatch, coverUrl: string | null) => Promise<void> | void;
    onskip?: () => void;
    onstop?: () => void;
    onclose: () => void;
  } = $props();

  let mode = $state<"edit" | "suggest">(initialMode);
  const inQueue = $derived(queue !== null);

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

  let outcome = $state<FetchOutcome>({ candidates: [], covers: [], errors: [] });
  let candidateIndex = $state(0);
  let fetchLoading = $state(false);
  let fetchError = $state<string | null>(null);
  let fetchedOnce = $state(false);
  let checked = $state<Set<FieldKey>>(new Set());
  let merged = $state<Set<FieldKey>>(new Set());
  let coverChoice = $state<string>("keep");
  let currentCover = $state<string | null>(null);
  let summary = $state<string | null>(null);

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
      : mode === "suggest"
        ? "Fetch metadata"
        : "Edit metadata",
  );

  onMount(() => {
    if (book.meta.cover) {
      void api
        .coverThumbUrl(book.id)
        .then((url) => (currentCover = url))
        .catch(() => {});
    }
    if (initialMode === "suggest") {
      void loadOutcome();
    }
  });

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

  function goSuggest() {
    mode = "suggest";
    if (!fetchedOnce && !fetchLoading) void loadOutcome();
  }

  function sourceLabel(source: string): string {
    return source === "googlebooks" ? "Google Books" : source === "openlibrary" ? "Open Library" : source;
  }

  function publishedText(c: Candidate): string {
    return (c.pubdate ?? (c.year != null ? String(c.year) : "")) || "—";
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

<Dialog title={dialogTitle} size="lg" onclose={onclose}>
  <p class="hint"><strong>{book.meta.title}</strong> — {book.meta.author}</p>

  {#if !inQueue}
    <div class="candidate-tabs" role="tablist" aria-label="Metadata mode">
      <button class:active={mode === "edit"} role="tab" aria-selected={mode === "edit"} onclick={() => (mode = "edit")}>
        Edit fields
      </button>
      <button class:active={mode === "suggest"} role="tab" aria-selected={mode === "suggest"} onclick={goSuggest}>
        <span class="btn-icon-label"><Icon name="fetch" size={14} /> Suggestions</span>
      </button>
    </div>
  {/if}

  {#if mode === "edit"}
    {#if errorSummary}<p class="error-summary" role="alert">{errorSummary}</p>{/if}
    <div class="form-grid">
      <label class="field span-2">
        <span class="field-label">Title</span>
        <input bind:value={title} aria-label="Title" data-autofocus aria-invalid={Boolean(fieldErrors.title)} />
        {#if fieldErrors.title}<span class="field-error">{fieldErrors.title}</span>{/if}
      </label>
      <label class="field span-2">
        <span class="field-label">Authors</span>
        <input bind:value={author} aria-label="Author" />
      </label>
      <label class="field">
        <span class="field-label">Series</span>
        <input bind:value={series} aria-label="Series" />
      </label>
      <label class="field">
        <span class="field-label">Series index</span>
        <input bind:value={seriesIndex} aria-label="Series index" inputmode="decimal" />
        {#if fieldErrors.series_index}<span class="field-error">{fieldErrors.series_index}</span>{/if}
      </label>
      <div class="span-2"><TagInput bind:tags /></div>
      <label class="field">
        <span class="field-label">Year</span>
        <input bind:value={year} aria-label="Year" inputmode="numeric" aria-invalid={Boolean(fieldErrors.year)} />
        {#if fieldErrors.year}<span class="field-error">{fieldErrors.year}</span>{/if}
      </label>
      <label class="field">
        <span class="field-label">Rating</span>
        <input bind:value={rating} aria-label="Rating" placeholder="0–5" inputmode="decimal" aria-invalid={Boolean(fieldErrors.rating)} />
        {#if fieldErrors.rating}<span class="field-error">{fieldErrors.rating}</span>{/if}
      </label>
      <label class="field">
        <span class="field-label">Pubdate</span>
        <input bind:value={pubdate} aria-label="Pubdate" placeholder="YYYY-MM-DD" aria-invalid={Boolean(fieldErrors.pubdate)} />
        {#if fieldErrors.pubdate}<span class="field-error">{fieldErrors.pubdate}</span>{/if}
      </label>
      <label class="field">
        <span class="field-label">Language</span>
        <input bind:value={language} aria-label="Language" placeholder="en" />
      </label>
      <label class="field span-2">
        <span class="field-label">Publisher</span>
        <input bind:value={publisher} aria-label="Publisher" />
      </label>
      <label class="field span-2">
        <span class="field-label">ISBN</span>
        <input bind:value={isbn} aria-label="ISBN" />
      </label>
      <label class="field span-2">
        <span class="field-label">Identifiers</span>
        <input bind:value={otherIdentifiers} aria-label="Identifiers" placeholder="google: abc123, openlibrary: OL1W" aria-invalid={Boolean(fieldErrors.identifiers)} />
        {#if fieldErrors.identifiers}<span class="field-error">{fieldErrors.identifiers}</span>{/if}
      </label>
      <label class="field span-2">
        <span class="field-label">Comments</span>
        <textarea bind:value={comments} aria-label="Comments" rows="4"></textarea>
      </label>
    </div>
    {#if formError}<p class="error" role="alert">{formError}</p>{/if}
  {:else if fetchLoading}
    <p class="hint" role="status">Searching Google Books and Open Library…</p>
  {:else if fetchError}
    <p class="error" role="alert">{fetchError}</p>
    <div class="actions"><button onclick={loadOutcome}>Retry</button></div>
  {:else}
    {#each outcome.errors as err (err.source + err.message)}
      <p class="error source-alert" role="alert">{err.source}: {err.message}</p>
    {/each}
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
              <span class="hint">{c.author}</span>
            </span>
            <span class="result-published">{publishedText(c)}</span>
            <span class="result-source">{(c.sources ?? [sourceLabel(c.source)]).join(" + ")}</span>
            <span class="result-flag" title="Has cover">Has cover {c.has_cover ? "✓" : "–"}</span>
            <span class="result-flag" title="Has summary">Has summary {c.has_summary ? "✓" : "–"}</span>
          </button>
        {/each}
      </div>

      {#if suggestions.length === 0}
        <p class="hint">No changes suggested — this book already matches.</p>
      {:else}
        <div class="actions" style="justify-content: flex-start">
          <button class="ghost" onclick={() => setAll(true)}>Select all</button>
          <button class="ghost" onclick={() => setAll(false)}>Clear</button>
        </div>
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
                <td>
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
                <td class="current">{s.current || "—"}</td>
                <td class="suggested">
                  {#if merged.has(s.key) && candidate && s.mergeable}
                    {mergedText(book, candidate, s.key)}
                  {:else}
                    {s.suggested}
                  {/if}
                </td>
                <td><span class="source-badge">{s.source}</span></td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}

      {#if currentCover || covers.length > 0}
        <div class="cover-picker" role="radiogroup" aria-label="Choose cover">
          <div class="cover-label">Cover</div>
          <div class="cover-options">
            <button
              type="button"
              class="cover-option"
              class:active={coverChoice === "keep"}
              role="radio"
              aria-checked={coverChoice === "keep"}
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
                aria-checked={coverChoice === `new:${index}`}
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
      {#if summary}<p class="error" role="alert">{summary}</p>{/if}
    {/if}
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
      <button onclick={() => (mode = "edit")}>Back to edit</button>
      <button onclick={onclose}>Close</button>
      <button class="primary" disabled={busy || selectedCount === 0} onclick={applySuggestions}>
        {busy ? "Applying…" : `Apply selected (${selectedCount})`}
      </button>
    {/if}
  {/snippet}
</Dialog>
