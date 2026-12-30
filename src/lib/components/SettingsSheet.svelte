<script lang="ts">
  import * as api from "../api";
  import type { Book, KindleSettings, KindleSettingsView, MetadataSources } from "../filter";
  import { pickDirectory } from "../dialog";
  import Dialog from "./Dialog.svelte";
  import Icon from "./Icon.svelte";

  let {
    view = null,
    initialTab = "general",
    onsavekindle,
    ontestkindle,
    onwatch,
    onclose,
  }: {
    view?: KindleSettingsView | null;
    initialTab?: "general" | "kindle";
    onsavekindle: (settings: KindleSettings, password: string | null) => Promise<void> | void;
    ontestkindle: (settings: KindleSettings, password: string | null) => Promise<void> | void;
    onwatch: (books: Book[] | null) => void;
    onclose: () => void;
  } = $props();

  let tab = $state<"general" | "kindle">(initialTab);

  let autoFetch = $state(false);
  let watchFolder = $state<string | null>(null);
  let metadataSources = $state<MetadataSources>({
    google_books: true,
    open_library: true,
    internet_archive: true,
  });
  let googleKeySaved = $state(false);
  let googleApiKeyInput = $state("");
  let loading = $state(true);
  let saving = $state(false);
  let error = $state<string | null>(null);
  let message = $state<string | null>(null);

  // Kindle form
  let kindleAddress = $state(view?.settings.kindle_address ?? "");
  let smtpHost = $state(view?.settings.smtp_host ?? "");
  let smtpPort = $state(view?.settings.smtp_port ?? 465);
  let smtpUser = $state(view?.settings.smtp_user ?? "");
  let password = $state("");
  let kindleError = $state<string | null>(null);
  let kindleNote = $state<string | null>(null);
  let kindleBusy = $state(false);

  $effect(() => {
    void loadGeneral();
  });

  async function loadGeneral() {
    loading = true;
    error = null;
    try {
      const s = await api.getSettings();
      autoFetch = Boolean(s.auto_fetch_metadata);
      watchFolder = s.watch_folder ?? null;
      metadataSources = s.metadata_sources ?? {
        google_books: true,
        open_library: true,
        internet_archive: true,
      };
      googleKeySaved = Boolean(s.google_api_key);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  async function toggleSource(key: keyof MetadataSources) {
    const next = { ...metadataSources, [key]: !metadataSources[key] };
    saving = true;
    error = null;
    message = null;
    try {
      await api.setMetadataSources(next);
      metadataSources = next;
      const label =
        key === "google_books"
          ? "Google Books"
          : key === "open_library"
            ? "Open Library"
            : "Internet Archive";
      message = `${label} metadata source ${next[key] ? "enabled" : "disabled"}.`;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  async function saveGoogleKey() {
    if (googleApiKeyInput.trim() === "") {
      return;
    }
    saving = true;
    error = null;
    message = null;
    try {
      await api.setGoogleApiKey(googleApiKeyInput.trim());
      googleApiKeyInput = "";
      googleKeySaved = true;
      message = "Google Books API key saved.";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  async function clearGoogleKey() {
    saving = true;
    error = null;
    message = null;
    try {
      await api.setGoogleApiKey(null);
      googleApiKeyInput = "";
      googleKeySaved = false;
      message = "Google Books API key cleared.";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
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
        ? "Auto-fetch is on for new imports with missing metadata."
        : "Auto-fetch is off.";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  async function chooseWatchFolder() {
    error = null;
    message = null;
    try {
      const dir = await pickDirectory("Choose a folder to watch for new books");
      if (!dir) {
        return;
      }
      const books = await api.setWatchFolder(dir);
      watchFolder = dir;
      onwatch(books);
      message = "Watching the folder; books already there were imported.";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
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
      error = e instanceof Error ? e.message : String(e);
    }
  }

  function draft(): KindleSettings | null {
    kindleError = null;
    kindleNote = null;
    if (!kindleAddress.trim().toLowerCase().endsWith("@kindle.com")) {
      kindleError = "Kindle address must end in @kindle.com";
      return null;
    }
    if (!smtpHost.trim() || !smtpUser.trim() || !Number(smtpPort)) {
      kindleError = "SMTP host, port and username are required";
      return null;
    }
    return {
      kindle_address: kindleAddress.trim(),
      smtp_host: smtpHost.trim(),
      smtp_port: Number(smtpPort),
      smtp_user: smtpUser.trim(),
    };
  }

  async function saveKindle() {
    const settings = draft();
    if (!settings) {
      return;
    }
    kindleBusy = true;
    try {
      await onsavekindle(settings, password.trim() === "" ? null : password);
      password = "";
      kindleNote = "Saved";
    } catch (e) {
      kindleError = e instanceof Error ? e.message : String(e);
    } finally {
      kindleBusy = false;
    }
  }

  async function testKindle() {
    const settings = draft();
    if (!settings) {
      return;
    }
    kindleBusy = true;
    try {
      await ontestkindle(settings, password.trim() === "" ? null : password);
      kindleNote = "SMTP connection succeeded";
    } catch (e) {
      kindleError = e instanceof Error ? e.message : String(e);
    } finally {
      kindleBusy = false;
    }
  }
</script>

<Dialog title="Settings" onclose={onclose}>
  <div class="settings-tabs" role="tablist" aria-label="Settings sections">
    <button class:active={tab === "general"} role="tab" aria-selected={tab === "general"} onclick={() => (tab = "general")}>General</button>
    <button class:active={tab === "kindle"} role="tab" aria-selected={tab === "kindle"} onclick={() => (tab = "kindle")}>Kindle</button>
  </div>

  {#if tab === "general"}
    {#if loading}
      <p class="hint">Loading…</p>
    {:else}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      {#if message}<p class="hint" role="status">{message}</p>{/if}
      <section class="field">
        <div class="toggle-row">
          <span class="field-label">Auto-fetch missing metadata</span>
          <button
            class="toggle"
            role="switch"
            aria-checked={autoFetch}
            aria-label="Auto-fetch metadata for new imports"
            disabled={saving}
            onclick={toggleAutoFetch}
          >
            {autoFetch ? "On" : "Off"}
          </button>
        </div>
        <p class="hint">
          Runs in the background for newly imported books with no author, one book at a time.
          Empty fields are filled from the top candidate; existing values are never overwritten.
          Open the Activity panel in the app bar to follow progress and errors.
        </p>
      </section>
      <section class="field">
        <span class="field-label">Metadata sources</span>
        <div class="toggle-row">
          <span>Google Books</span>
          <button
            class="toggle"
            role="switch"
            aria-checked={metadataSources.google_books}
            aria-label="Google Books metadata source"
            disabled={saving}
            onclick={() => toggleSource("google_books")}
          >
            {metadataSources.google_books ? "On" : "Off"}
          </button>
        </div>
        <div class="toggle-row">
          <span>Open Library</span>
          <button
            class="toggle"
            role="switch"
            aria-checked={metadataSources.open_library}
            aria-label="Open Library metadata source"
            disabled={saving}
            onclick={() => toggleSource("open_library")}
          >
            {metadataSources.open_library ? "On" : "Off"}
          </button>
        </div>
        <div class="toggle-row">
          <span>Internet Archive</span>
          <button
            class="toggle"
            role="switch"
            aria-checked={metadataSources.internet_archive}
            aria-label="Internet Archive metadata source"
            disabled={saving}
            onclick={() => toggleSource("internet_archive")}
          >
            {metadataSources.internet_archive ? "On" : "Off"}
          </button>
        </div>
        <div class="field">
          <label class="field-label" for="google-api-key">Google Books API key (optional)</label>
          <div class="key-row">
            <input
              id="google-api-key"
              type="password"
              autocomplete="off"
              aria-label="Google Books API key"
              placeholder={googleKeySaved
                ? "API key saved — enter a new key to replace"
                : "Paste Google Books API key"}
              bind:value={googleApiKeyInput}
            />
            <button disabled={saving || googleApiKeyInput.trim() === ""} onclick={saveGoogleKey}>Save key</button>
            {#if googleKeySaved}
              <button disabled={saving} onclick={clearGoogleKey}>Clear</button>
            {/if}
          </div>
          <p class="hint">
            Raises Google Books' anonymous daily quota. A saved key is never shown again; Clear
            removes it.
          </p>
        </div>
        <p class="hint">
          Fetch metadata searches every enabled source, then merges the best fields and ranks each
          source's covers. Disable a source if it is rate limiting or you prefer the other's data.
        </p>
      </section>
      <section class="field">
        <span class="field-label">Watch folder</span>
        {#if watchFolder}
          <p class="file-path" data-testid="watch-folder">{watchFolder}</p>
          <div class="actions" style="justify-content: flex-start">
            <button onclick={chooseWatchFolder}>Change folder…</button>
            <button onclick={stopWatching}>Stop watching</button>
          </div>
        {:else}
          <p class="hint">
            Import new book files dropped into a folder automatically. Imports and errors appear
            in the Activity panel in the app bar.
          </p>
          <div class="actions" style="justify-content: flex-start">
            <button onclick={chooseWatchFolder}><span class="btn-icon-label"><Icon name="folder" size={14} /> Choose folder…</span></button>
          </div>
        {/if}
      </section>
    {/if}
  {:else}
    <p class="hint">Uses your own mail account to email books to your Kindle address.</p>
    <div class="form-grid">
      <label class="field span-2">
        <span class="field-label">Kindle address</span>
        <input bind:value={kindleAddress} aria-label="Kindle address" placeholder="you@kindle.com" />
      </label>
      <label class="field">
        <span class="field-label">SMTP host</span>
        <input bind:value={smtpHost} aria-label="SMTP host" placeholder="smtp.gmail.com" />
      </label>
      <label class="field">
        <span class="field-label">SMTP port</span>
        <input type="number" bind:value={smtpPort} aria-label="SMTP port" />
      </label>
      <label class="field span-2">
        <span class="field-label">SMTP username</span>
        <input bind:value={smtpUser} aria-label="SMTP username" placeholder="you@example.com" />
      </label>
      <label class="field span-2">
        <span class="field-label">SMTP password {#if view?.has_password}(saved — leave blank to keep){/if}</span>
        <input type="password" bind:value={password} aria-label="SMTP password" autocomplete="off" />
      </label>
    </div>
    {#if kindleError}<p class="error" role="alert">{kindleError}</p>{/if}
    {#if kindleNote}<p class="hint" role="status">{kindleNote}</p>{/if}
    <div class="actions" style="justify-content: flex-start">
      <button disabled={kindleBusy} onclick={testKindle}>Test connection</button>
      <button class="primary" disabled={kindleBusy} onclick={saveKindle}>Save Kindle settings</button>
    </div>
  {/if}
</Dialog>
