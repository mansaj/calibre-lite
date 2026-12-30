<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "../api";
  import type { Book, TrashEntry } from "../filter";
  import { formatBytes } from "../library";
  import { pushToast } from "../toast.svelte";
  import Dialog from "./Dialog.svelte";
  import Icon from "./Icon.svelte";

  let {
    onrestored,
    onclose,
  }: {
    onrestored: (books: Book[]) => void;
    onclose: () => void;
  } = $props();

  let entries = $state<TrashEntry[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let confirming = $state(false);
  let busy = $state(false);

  onMount(() => {
    void load();
  });

  async function load() {
    loading = true;
    error = null;
    try {
      entries = await api.listTrash();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  async function restore(item: TrashEntry) {
    if (busy) {
      return;
    }
    busy = true;
    error = null;
    try {
      const books = await api.restoreTrash(item.entry);
      entries = entries.filter((e) => e.entry !== item.entry);
      onrestored(books);
      pushToast(`Restored “${item.title}”.`);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  async function emptyTrash() {
    if (busy) {
      return;
    }
    busy = true;
    error = null;
    try {
      const count = await api.emptyTrash();
      entries = [];
      confirming = false;
      pushToast(`Permanently deleted ${count} item${count === 1 ? "" : "s"} from Trash.`);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  function day(unix: number): string {
    if (!unix) {
      return "unknown date";
    }
    return new Date(unix * 1000).toISOString().slice(0, 10);
  }
</script>

<Dialog title="Trash" onclose={onclose}>
  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}
  {#if loading}
    <p class="hint">Loading Trash…</p>
  {:else if confirming}
    <div class="trash-confirm" data-testid="trash-confirm">
      <p>
        <strong>Permanently delete {entries.length} item{entries.length === 1 ? "" : "s"}?</strong>
      </p>
      <p class="hint">
        This cannot be undone — the book files will be removed from disk, not moved anywhere else.
      </p>
      <div class="actions">
        <button disabled={busy} onclick={() => (confirming = false)}>Cancel</button>
        <button class="danger" disabled={busy} onclick={emptyTrash}>
          Delete permanently
        </button>
      </div>
    </div>
  {:else if entries.length === 0}
    <p class="hint" data-testid="trash-empty-state">
      Trash is empty. Removed books and merged duplicates land here so you can restore them.
    </p>
  {:else}
    <p class="hint">
      Removed books stay here until you empty Trash. Restore puts a book back into the library.
    </p>
    <ul class="trash-list">
      {#each entries as item (item.entry)}
        <li class="trash-row" data-testid="trash-row">
          <div class="trash-text">
            <strong>{item.title}</strong>
            <span class="hint">{item.author}</span>
            <span class="hint">
              {item.formats.map((f) => f.toUpperCase()).join(" · ") || "no book files"} ·
              {formatBytes(item.bytes)} · trashed {day(item.trashed_at)}
              {#if item.reason === "merged"}· merged duplicate{/if}
            </span>
          </div>
          <button disabled={busy} data-testid="trash-restore" onclick={() => restore(item)}>
            <span class="btn-icon-label"><Icon name="refresh" size={14} /> Restore</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}

  {#snippet footer()}
    {#if !confirming}
      {#if entries.length > 0}
        <button class="danger" data-testid="trash-empty" disabled={busy} onclick={() => (confirming = true)}>
          Empty trash…
        </button>
        <span class="spacer"></span>
      {/if}
      <button onclick={onclose}>Close</button>
    {/if}
  {/snippet}
</Dialog>
