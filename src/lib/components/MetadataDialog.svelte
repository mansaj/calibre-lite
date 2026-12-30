<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "../api";
  import { bookTags, type Book, type Candidate, type MetaPatch } from "../filter";
  import { patchFromSuggestions, suggestionsFor, type FieldKey } from "../metadata";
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
  let fieldErrors = $state<Record<string, string>>({});
  let errorSummary = $state<string | null>(null);
  let formError = $state<string | null>(null);
  let busy = $state(false);

  let candidates = $state<Candidate[]>([]);
  let candidateIndex = $state(0);
  let fetchLoading = $state(false);
  let fetchError = $state<string | null>(null);
  let fetchedOnce = $state(false);
  let checked = $state<Set<FieldKey>>(new Set());
  let coverChecked = $state(!book.meta.cover);
  let summary = $state<string | null>(null);

  const candidate = $derived(candidates[candidateIndex] ?? null);
  const suggestions = $derived(candidate ? suggestionsFor(book, candidate) : []);
  const coverAvailable = $derived(Boolean(candidate?.cover_url));
  const selectedCount = $derived(
    suggestions.filter((s) => checked.has(s.key)).length +
      (coverAvailable && coverChecked ? 1 : 0),
  );

  const dialogTitle = $derived(
    inQueue
      ? `Metadata review · ${(queue?.index ?? 0) + 1} of ${queue?.total ?? 1}`
      : mode === "suggest"
        ? "Fetch metadata"
        : "Edit metadata",
  );

  onMount(() => {
    if (initialMode === "suggest") {
      void loadCandidates();
    }
  });

  function sourceLabel(source: string): string {
    return source === "googlebooks" ? "Google Books" : "Open Library";
  }

  function resetChecked() {
    const cand = candidates[candidateIndex];
    const defaults = new Set<FieldKey>();
    if (cand) {
      for (const s of suggestionsFor(book, cand)) {
        if (s.checked) {
          defaults.add(s.key);
        }
      }
    }
    checked = defaults;
    coverChecked = !book.meta.cover && Boolean(cand?.cover_url);
  }

  async function loadCandidates() {
    fetchLoading = true;
    fetchError = null;
    try {
      candidates = await api.fetchMetadata(book.id);
      candidateIndex = 0;
      fetchedOnce = true;
      resetChecked();
    } catch (e) {
      fetchError = e instanceof Error ? e.message : String(e);
    } finally {
      fetchLoading = false;
    }
  }

  function pickCandidate(index: number) {
    candidateIndex = index;
    resetChecked();
  }

  function toggleField(key: FieldKey) {
    const next = new Set(checked);
    if (next.has(key)) {
      next.delete(key);
    } else {
      next.add(key);
    }
    checked = next;
  }

  function setAll(on: boolean) {
    checked = on ? new Set(suggestions.map((s) => s.key)) : new Set();
  }

  function goSuggest() {
    mode = "suggest";
    if (!fetchedOnce && !fetchLoading) {
      void loadCandidates();
    }
  }

  function buildPatch(): MetaPatch | null {
    const errors: Record<string, string> = {};
    const patch: MetaPatch = {};
    const t = title.trim();
    if (t === "") {
      errors.title = "Title is required";
    } else if (t !== book.meta.title) {
      patch.title = t;
    }
    const a = author.trim();
    if (a !== book.meta.author) {
      patch.author = a;
    }
    const s = series.trim();
    if (s !== (book.meta.series ?? "")) {
      patch.series = s === "" ? null : s;
    }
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
    if (JSON.stringify(tagList) !== JSON.stringify(bookTags(book))) {
      patch.tags = tagList;
    }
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
    if (pub !== (book.meta.publisher ?? "")) {
      patch.publisher = pub === "" ? null : pub;
    }
    const lang = language.trim();
    if (lang !== (book.meta.language ?? "")) {
      patch.language = lang === "" ? null : lang;
    }
    const code = isbn.trim().replace(/[- ]/g, "");
    if (code !== (book.meta.isbn ?? "")) {
      patch.isbn = code === "" ? null : code;
    }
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
    if (!patch) {
      return;
    }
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
    if (!cand) {
      return;
    }
    const patch = patchFromSuggestions(suggestions, checked, cand);
    const coverUrl = coverAvailable && coverChecked ? (cand.cover_url ?? null) : null;
    if (Object.keys(patch).length === 0 && !coverUrl) {
      return;
    }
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
    {#if errorSummary}
      <p class="error-summary" role="alert">{errorSummary}</p>
    {/if}
    <div class="form-grid">
      <label class="field span-2">
        <span class="field-label">Title</span>
        <input bind:value={title} aria-label="Title" data-autofocus aria-invalid={Boolean(fieldErrors.title)} />
        {#if fieldErrors.title}<span class="field-error">{fieldErrors.title}</span>{/if}
      </label>
      <label class="field span-2">
        <span class="field-label">Author</span>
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
      <div class="span-2">
        <TagInput bind:tags />
      </div>
      <label class="field">
        <span class="field-label">Year</span>
        <input bind:value={year} aria-label="Year" inputmode="numeric" aria-invalid={Boolean(fieldErrors.year)} />
        {#if fieldErrors.year}<span class="field-error">{fieldErrors.year}</span>{/if}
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
    </div>
    {#if formError}<p class="error" role="alert">{formError}</p>{/if}
  {:else if fetchLoading}
    <p class="hint">Searching Open Library…</p>
  {:else if fetchError}
    <p class="error" role="alert">{fetchError}</p>
    <div class="actions"><button onclick={loadCandidates}>Retry</button></div>
  {:else if candidates.length === 0}
    <p class="hint">No candidates found. Try editing the fields by hand.</p>
  {:else}
    <div class="candidate-tabs" role="tablist" aria-label="Metadata source">
      {#each candidates as c, index (index)}
        <button class:active={index === candidateIndex} role="tab" aria-selected={index === candidateIndex} onclick={() => pickCandidate(index)}>
          {sourceLabel(c.source)}{c.year ? ` · ${c.year}` : ""}
        </button>
      {/each}
    </div>

    {#if suggestions.length === 0 && !coverAvailable}
      <p class="hint">No changes suggested — this book already matches.</p>
    {:else}
      {#if suggestions.length > 0}
        <div class="actions" style="justify-content: flex-start">
          <button class="ghost" onclick={() => setAll(true)}>Select all</button>
          <button class="ghost" onclick={() => setAll(false)}>Clear</button>
        </div>
        <table class="suggestion-table">
          <thead>
            <tr><th></th><th>Field</th><th>Current</th><th>Suggested</th></tr>
          </thead>
          <tbody>
            {#each suggestions as s (s.key)}
              <tr>
                <td class="check">
                  <input
                    type="checkbox"
                    checked={checked.has(s.key)}
                    aria-label={`Use suggested ${s.label}`}
                    onchange={() => toggleField(s.key)}
                  />
                </td>
                <td><strong>{s.label}</strong></td>
                <td class="current">{s.current || "—"}</td>
                <td class="suggested">{s.suggested}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
      {#if coverAvailable}
        <div class="cover-row">
          <input type="checkbox" id="replace-cover" bind:checked={coverChecked} />
          <label for="replace-cover">Replace cover</label>
          {#if candidate?.cover_preview}
            <img src={candidate.cover_preview} alt="Suggested cover" />
          {:else}
            <span class="hint">cover available</span>
          {/if}
        </div>
      {/if}
    {/if}
    {#if summary}<p class="error" role="alert">{summary}</p>{/if}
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
