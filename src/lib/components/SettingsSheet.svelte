<script lang="ts">
  import * as api from "../api";
  import { pickDirectory } from "../dialog";

  let {
    onclose,
    onwatch,
  }: {
    onclose: () => void;
    onwatch: (books: import("../filter").Book[] | null) => void;
  } = $props();

  let autoFetch = $state(false);
  let watchFolder = $state<string | null>(null);
  let loading = $state(true);
  let saving = $state(false);
  let error = $state<string | null>(null);
  let message = $state<string | null>(null);

  $effect(() => {
    void load();
  });

  async function load() {
    loading = true;
    error = null;
    try {
      const settings = await api.getSettings();
      autoFetch = Boolean(settings.auto_fetch_metadata);
      watchFolder = settings.watch_folder ?? null;
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  async function toggleAutoFetch() {
    const next = !autoFetch;
    saving = true;
    error = null;
    message = null;
    try {
      await api.setAutoFetchMetadata(next);
      autoFetch = next;
      message = next
        ? "Auto-fetch is on for new imports with unknown authors."
        : "Auto-fetch is off.";
    } catch (e) {
      error = String(e);
    } finally {
      saving = false;
    }
  }

  async function chooseWatchFolder() {
    error = null;
    message = null;
    try {
      const dir = await pickDirectory();
      if (!dir) {
        return;
      }
      const books = await api.setWatchFolder(dir);
      watchFolder = dir;
      onwatch(books);
      message = `Watching ${dir}; books already there were imported.`;
    } catch (e) {
      error = String(e);
    }
  }

  async function stopWatching() {
    error = null;
    message = null;
    try {
      const books = await api.setWatchFolder(null);
      watchFolder = null;
      onwatch(books);
      message = "Stopped watching the folder.";
    } catch (e) {
      error = String(e);
    }
  }
</script>

<div class="overlay" role="dialog" aria-label="Settings">
  <div class="sheet">
    <h2>Settings</h2>
    {#if loading}
      <p>Loading…</p>
    {:else}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      {#if message}<p class="note" role="status">{message}</p>{/if}

      <section class="setting">
        <h3>Metadata</h3>
        <button
          class="toggle"
          role="switch"
          aria-checked={autoFetch}
          disabled={saving}
          onclick={toggleAutoFetch}
        >
          {autoFetch ? "✓ On" : "Off"}
        </button>
        <p class="hint">
          Auto-fetch metadata for books imported without metadata (unknown author). Off by
          default.
        </p>
      </section>

      <section class="setting">
        <h3>Watch folder</h3>
        {#if watchFolder}
          <p class="file-path" data-testid="watch-folder">{watchFolder}</p>
          <button onclick={stopWatching}>Stop watching</button>
        {:else}
          <p class="hint">Import new book files dropped into a folder automatically.</p>
        {/if}
        <button onclick={chooseWatchFolder}>
          {watchFolder ? "Change folder…" : "Choose folder…"}
        </button>
      </section>
    {/if}
    <div class="actions">
      <button onclick={onclose}>Close</button>
    </div>
  </div>
</div>
