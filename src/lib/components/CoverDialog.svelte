<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "../api";
  import { pickImageFile } from "../dialog";
  import type { Book, CoverOption } from "../filter";
  import Dialog from "./Dialog.svelte";
  import Icon from "./Icon.svelte";

  let {
    book,
    currentCoverUrl = null,
    onupdated,
    onclose,
  }: {
    book: Book;
    currentCoverUrl?: string | null;
    onupdated: (book: Book) => Promise<void> | void;
    onclose: () => void;
  } = $props();

  let loading = $state(true);
  let covers = $state<CoverOption[]>([]);
  let errors = $state<{ source: string; message: string }[]>([]);
  let fetchError = $state<string | null>(null);
  let chosen = $state<string | null>(null);
  let chosenFile = $state<string | null>(null);
  let busy = $state(false);
  let actionError = $state<string | null>(null);

  onMount(() => {
    void loadCovers();
  });

  async function loadCovers() {
    loading = true;
    fetchError = null;
    try {
      const outcome = await api.fetchCovers(book.id);
      covers = outcome.covers ?? [];
      errors = outcome.errors ?? [];
    } catch (e) {
      fetchError = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  function pickOption(index: number) {
    chosen = `option:${index}`;
    chosenFile = null;
    actionError = null;
  }

  async function chooseFile() {
    actionError = null;
    try {
      const path = await pickImageFile();
      if (!path) {
        return;
      }
      chosenFile = path;
      chosen = "file";
    } catch (e) {
      actionError = e instanceof Error ? e.message : String(e);
    }
  }

  async function useCover() {
    if (!chosen) {
      return;
    }
    busy = true;
    actionError = null;
    try {
      if (chosen === "file" && chosenFile) {
        const updated = await api.applyCoverFile(book.id, chosenFile);
        await onupdated(updated);
        onclose();
        return;
      }
      if (chosen.startsWith("option:")) {
        const option = covers[Number(chosen.slice(7))];
        if (!option) {
          return;
        }
        const outcome = await api.applyCoverUrl(book.id, option.url);
        if (!outcome.cover_applied) {
          actionError = outcome.cover_error ?? "The cover could not be applied.";
          return;
        }
        await onupdated(outcome.book);
        onclose();
      }
    } catch (e) {
      actionError = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  async function removeCover() {
    busy = true;
    actionError = null;
    try {
      const updated = await api.removeCover(book.id);
      await onupdated(updated);
      onclose();
    } catch (e) {
      actionError = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog title="Change cover" size="lg" onclose={onclose}>
  <p class="hint"><strong>{book.meta.title}</strong> — {book.meta.author}</p>
  {#if fetchError}
    <p class="error" role="alert">{fetchError}</p>
    <div class="actions"><button onclick={loadCovers}>Retry</button></div>
  {:else if loading}
    <div class="loading-row" role="status">
      <span class="spinner" aria-hidden="true"></span>
      <span>Downloading covers from the enabled metadata sources…</span>
    </div>
  {:else}
    {#each errors as err (err.source + err.message)}
      <p class="error source-alert" role="alert">
        <Icon name="alert" size={14} /> {err.source}: {err.message}
      </p>
    {/each}
    {#if covers.length === 0 && !currentCoverUrl}
      <p class="hint">No covers found. Choose an image file or close this dialog.</p>
    {:else}
      <div class="cover-grid" role="radiogroup" aria-label="Choose a cover">
        {#if currentCoverUrl}
          <div class="cover-tile current" data-testid="current-cover-tile">
            <img src={currentCoverUrl} alt="Current cover" />
            <span class="cover-caption">Current cover</span>
          </div>
        {/if}
        {#each covers as option, index (option.url)}
          <button
            type="button"
            class="cover-tile"
            class:active={chosen === `option:${index}`}
            role="radio"
            aria-checked={chosen === `option:${index}`}
            aria-label={`${option.label} cover ${option.width} by ${option.height}`}
            onclick={() => pickOption(index)}
          >
            <img src={option.preview} alt={`${option.label} cover`} />
            <span class="cover-caption">{option.label}</span>
            <span class="cover-dim">{option.width}×{option.height}</span>
          </button>
        {/each}
      </div>
    {/if}
    {#if chosen === "file" && chosenFile}
      <p class="hint" data-testid="chosen-file">Selected file: {chosenFile}</p>
    {/if}
    {#if actionError}<p class="error" role="alert">{actionError}</p>{/if}
  {/if}

  {#snippet footer()}
    <button disabled={busy} onclick={chooseFile}>
      <span class="btn-icon-label"><Icon name="image" size={14} /> Choose file…</span>
    </button>
    {#if book.meta.cover}
      <button class="danger" disabled={busy} onclick={removeCover}>Remove cover</button>
    {/if}
    <button onclick={onclose}>Close</button>
    <button class="primary" disabled={busy || loading || !chosen} onclick={useCover}>
      {busy ? "Applying…" : "Use cover"}
    </button>
  {/snippet}
</Dialog>
