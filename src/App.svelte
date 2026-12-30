<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "./lib/api";
  import {
    type Book,
    type Candidate,
    type DuplicateGroup,
    type KindleSettings,
    type KindleSettingsView,
    type MetaPatch,
  } from "./lib/filter";
  import { applyView, availableFacets, type SortDir, type SortKey } from "./lib/library";
  import { pickDirectory, pickFiles } from "./lib/dialog";
  import { onFileDrop, onLibraryChanged } from "./lib/events";
  import BookCard from "./lib/components/BookCard.svelte";
  import SearchBar from "./lib/components/SearchBar.svelte";
  import EmptyState from "./lib/components/EmptyState.svelte";
  import EditDialog from "./lib/components/EditDialog.svelte";
  import FetchDialog from "./lib/components/FetchDialog.svelte";
  import KindleSettingsSheet from "./lib/components/KindleSettingsSheet.svelte";
  import SettingsSheet from "./lib/components/SettingsSheet.svelte";
  import DuplicatesDialog from "./lib/components/DuplicatesDialog.svelte";
  import SelectionToolbar from "./lib/components/SelectionToolbar.svelte";
  import SortFilterBar from "./lib/components/SortFilterBar.svelte";
  import ConfirmRemoveDialog from "./lib/components/ConfirmRemoveDialog.svelte";
  import BulkEditDialog from "./lib/components/BulkEditDialog.svelte";
  import BookDetails from "./lib/components/BookDetails.svelte";
  import CalibreImportDialog from "./lib/components/CalibreImportDialog.svelte";

  const SENDABLE_FORMATS = ["epub", "pdf", "docx", "txt"];

  let books = $state<Book[]>([]);
  let libraryPath = $state<string | null>(null);
  let query = $state("");
  let loading = $state(true);
  let error = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let covers = $state<Record<string, string>>({});
  let editing = $state<Book | null>(null);
  let fetching = $state<Book | null>(null);
  let candidates = $state<Candidate[]>([]);
  let fetchLoading = $state(false);
  let fetchError = $state<string | null>(null);
  let settingsView = $state<KindleSettingsView | null>(null);
  let showSettings = $state(false);
  let showAppSettings = $state(false);
  let showDuplicates = $state(false);
  let duplicateGroups = $state<DuplicateGroup[]>([]);
  let duplicateLoading = $state(false);
  let duplicateError = $state<string | null>(null);
  let sendingId = $state<string | null>(null);
  let pendingSend = $state<{ book: Book; ext: string } | null>(null);

  let selected = $state<Set<string>>(new Set());
  let sortKey = $state<SortKey>("title");
  let sortDir = $state<SortDir>("asc");
  let selectedFormats = $state<string[]>([]);
  let selectedTags = $state<string[]>([]);
  let bulkEditing = $state(false);
  let removingIds = $state<string[] | null>(null);
  let calibreSource = $state<string | null>(null);
  let calibreDestination = $state("");

  const facets = $derived(availableFacets(books));
  const visibleBooks = $derived(
    applyView(books, {
      query,
      formats: selectedFormats,
      tags: selectedTags,
      sort: sortKey,
      dir: sortDir,
    }),
  );
  const selectedBooks = $derived(books.filter((b) => selected.has(b.id)));

  onMount(() => {
    void load();
    let unlistenDrop: (() => void) | undefined;
    let unlistenWatch: (() => void) | undefined;
    void onFileDrop((paths) => {
      void importPaths(paths);
    }).then((u) => {
      unlistenDrop = u;
    });
    void onLibraryChanged((payload) => {
      if (Array.isArray(payload)) {
        replaceBooks(payload as Book[]);
        void loadCovers();
        notice = "New books arrived from the watch folder.";
      }
    }).then((u) => {
      unlistenWatch = u;
    });
    return () => {
      unlistenDrop?.();
      unlistenWatch?.();
    };
  });

  function replaceBooks(next: Book[]) {
    books = next;
    const ids = new Set(next.map((b) => b.id));
    selected = new Set([...selected].filter((id) => ids.has(id)));
  }

  async function load() {
    loading = true;
    error = null;
    try {
      libraryPath = await api.getLibraryPath();
      if (libraryPath) {
        replaceBooks(await api.listBooks());
        loading = false;
        void loadCovers();
      }
    } catch (e) {
      error = `Could not load the library: ${String(e)}`;
    } finally {
      loading = false;
    }
  }

  async function loadCovers() {
    const pending = books.filter((book) => book.meta.cover && !covers[book.id]);
    if (pending.length === 0) {
      return;
    }
    const next = { ...covers };
    let i = 0;
    async function worker() {
      while (i < pending.length) {
        const book = pending[i++];
        try {
          const url = await api.coverDataUrl(book.id);
          if (url) {
            next[book.id] = url;
          }
        } catch {
          // A missing cover is not worth an error banner; the placeholder stands in.
        }
      }
    }
    await Promise.all(
      Array.from({ length: Math.min(6, pending.length) }, () => worker()),
    );
    covers = next;
  }

  async function refreshBooks() {
    try {
      replaceBooks(await api.listBooks());
      await loadCovers();
    } catch {
      // Keep the previous list when the refresh itself fails.
    }
  }

  async function startNewLibrary() {
    error = null;
    notice = null;
    try {
      const dir = await pickDirectory();
      if (!dir) {
        return;
      }
      libraryPath = dir;
      replaceBooks(await api.setLibrary(dir));
      await loadCovers();
    } catch (e) {
      error = String(e);
    }
  }

  // Default new library next to the chosen calibre folder, e.g. ~/Calibre Lite Library.
  function defaultCalibreDestination(source: string): string {
    const sep = source.includes("\\") ? "\\" : "/";
    const trimmed = source.replace(/[\\/]+$/, "");
    const idx = Math.max(trimmed.lastIndexOf("/"), trimmed.lastIndexOf("\\"));
    let parent: string;
    if (idx > 0) {
      parent = trimmed.slice(0, idx);
    } else if (idx === 0) {
      parent = "/";
    } else if (/^[A-Za-z]:$/.test(trimmed)) {
      parent = trimmed + sep; // drive root, e.g. C:\
    } else {
      parent = trimmed;
    }
    return parent.endsWith(sep)
      ? `${parent}Calibre Lite Library`
      : `${parent}${sep}Calibre Lite Library`;
  }

  async function importFromCalibre() {
    error = null;
    notice = null;
    const source = await pickDirectory("Choose your calibre library folder");
    if (!source) {
      return;
    }
    calibreSource = source;
    calibreDestination = defaultCalibreDestination(source);
  }

  async function runCalibreImport(source: string, destination: string) {
    const outcome = await api.importCalibre(source, destination);
    if (outcome.imported === 0) {
      throw new Error(
        outcome.skipped > 0
          ? `No books could be imported from that calibre folder (${outcome.skipped} skipped).`
          : "No books were found in that calibre folder — is it your calibre library?",
      );
    }
    libraryPath = destination;
    replaceBooks(outcome.books);
    await loadCovers();
    const parts = [
      `Imported ${outcome.imported} book${outcome.imported === 1 ? "" : "s"} from calibre`,
    ];
    if (outcome.auto_fetched > 0) {
      parts.push(`filled in metadata for ${outcome.auto_fetched}`);
    }
    if (outcome.skipped > 0) {
      parts.push(`${outcome.skipped} skipped`);
    }
    notice = `${parts.join(", ")}.`;
    calibreSource = null;
  }

  function importNotice(prefix: string, fileCount: number, autoFetched: number) {
    let text = `${prefix} ${fileCount} file${fileCount === 1 ? "" : "s"}.`;
    if (autoFetched > 0) {
      text += ` Filled in metadata for ${autoFetched} book${autoFetched === 1 ? "" : "s"}.`;
    }
    return text;
  }

  async function importPaths(paths: string[]) {
    error = null;
    notice = null;
    if (paths.length === 0) {
      return;
    }
    try {
      const outcome = await api.importFiles(paths);
      replaceBooks(outcome.books);
      await loadCovers();
      notice = importNotice("Imported", paths.length, outcome.auto_fetched);
    } catch (e) {
      // A failed file can still leave earlier files imported; refresh then report.
      await refreshBooks();
      error = String(e);
    }
  }

  async function importBooks() {
    error = null;
    notice = null;
    try {
      const paths = await pickFiles();
      await importPaths(paths);
    } catch (e) {
      error = String(e);
    }
  }

  async function importFolder() {
    error = null;
    notice = null;
    try {
      const dir = await pickDirectory();
      if (!dir) {
        return;
      }
      const outcome = await api.importFolder(dir);
      replaceBooks(outcome.books);
      await loadCovers();
      notice = `Imported books from the folder.${
        outcome.auto_fetched > 0
          ? ` Filled in metadata for ${outcome.auto_fetched} book${outcome.auto_fetched === 1 ? "" : "s"}.`
          : ""
      }`;
    } catch (e) {
      await refreshBooks();
      error = String(e);
    }
  }

  function onSelect(book: Book, event: { metaKey: boolean; ctrlKey: boolean }) {
    if (event.metaKey || event.ctrlKey) {
      const next = new Set(selected);
      if (next.has(book.id)) {
        next.delete(book.id);
      } else {
        next.add(book.id);
      }
      selected = next;
    } else {
      selected = new Set([book.id]);
    }
  }

  function selectAllVisible() {
    selected = new Set(visibleBooks.map((b) => b.id));
  }

  function clearSelection() {
    selected = new Set();
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== "Escape") {
      return;
    }
    if (editing || fetching || showSettings || bulkEditing || removingIds) {
      return;
    }
    clearSelection();
  }

  function clearFilters() {
    query = "";
    selectedFormats = [];
    selectedTags = [];
  }

  function openRemove(ids: string[]) {
    if (ids.length > 0) {
      removingIds = ids;
    }
  }

  async function confirmRemove() {
    const ids = removingIds ?? [];
    removingIds = null;
    if (ids.length === 0) {
      return;
    }
    error = null;
    notice = null;
    try {
      replaceBooks(await api.deleteBooks(ids));
      notice = `Removed ${ids.length} book${ids.length === 1 ? "" : "s"} to the library trash.`;
    } catch (e) {
      error = `Remove failed: ${String(e)}`;
    }
  }

  async function saveBulkEdit(patch: MetaPatch) {
    const ids = [...selected];
    const updated = await api.updateBooks(ids, patch);
    replaceBooks(updated);
    bulkEditing = false;
    notice = `Updated ${ids.length} book${ids.length === 1 ? "" : "s"}.`;
  }

  async function openBook(book: Book) {
    error = null;
    try {
      await api.openBook(book.id);
    } catch (e) {
      error = String(e);
    }
  }

  async function saveEdit(patch: MetaPatch) {
    if (!editing) {
      return;
    }
    const updated = await api.updateBook(editing.id, patch);
    replaceBooks(books.map((b) => (b.id === updated.id ? updated : b)));
    editing = null;
  }

  async function startFetch(book: Book) {
    fetching = book;
    candidates = [];
    fetchError = null;
    fetchLoading = true;
    try {
      candidates = await api.fetchMetadata(book.id);
    } catch (e) {
      fetchError = String(e);
    } finally {
      fetchLoading = false;
    }
  }

  async function applyCandidate(candidate: Candidate, replaceCover: boolean) {
    if (!fetching) {
      return;
    }
    const id = fetching.id;
    try {
      const outcome = await api.applyCandidate(id, candidate, replaceCover);
      replaceBooks(books.map((b) => (b.id === outcome.book.id ? outcome.book : b)));
      try {
        const url = await api.coverDataUrl(id);
        if (url) {
          covers = { ...covers, [id]: url };
        } else {
          const next = { ...covers };
          delete next[id];
          covers = next;
        }
      } catch {
        // Cover refresh failure is not fatal.
      }
      if (outcome.cover_error) {
        notice = `Metadata updated; cover skipped (${outcome.cover_error})`;
      } else {
        notice = outcome.cover_applied
          ? "Metadata and cover updated."
          : "Metadata updated.";
      }
      fetching = null;
    } catch (e) {
      fetchError = String(e);
    }
  }

  async function beginSend(book: Book, ext: string) {
    error = null;
    notice = null;
    if (!SENDABLE_FORMATS.includes(ext)) {
      error = `Kindle accepts EPUB, PDF, DOCX and TXT files; .${ext} is not supported`;
      return;
    }
    try {
      const view = await api.getKindleSettings();
      settingsView = view;
      const ready =
        view.has_password &&
        view.settings.kindle_address.toLowerCase().endsWith("@kindle.com") &&
        view.settings.smtp_host.trim() !== "" &&
        view.settings.smtp_user.trim() !== "";
      if (!ready) {
        pendingSend = { book, ext };
        showSettings = true;
        return;
      }
      await sendNow(book, ext);
    } catch (e) {
      error = String(e);
    }
  }

  async function sendNow(book: Book, ext: string) {
    sendingId = book.id;
    error = null;
    try {
      await api.sendToKindle(book.id, ext);
      notice = `Sent “${book.meta.title}” to your Kindle.`;
      pendingSend = null;
      showSettings = false;
    } catch (e) {
      error = `Send failed: ${String(e)}`;
    } finally {
      sendingId = null;
    }
  }

  async function sendUsb(book: Book, ext: string) {
    error = null;
    notice = null;
    try {
      const dest = await api.sendToKindleUsb(book.id, ext);
      notice = `Copied “${book.meta.title}” to your Kindle (${dest}).`;
    } catch (e) {
      error = `USB send failed: ${String(e)}`;
    }
  }

  async function convertKindle(book: Book) {
    error = null;
    notice = null;
    try {
      const updated = await api.convertToKindle(book.id);
      replaceBooks(books.map((b) => (b.id === updated.id ? updated : b)));
      notice = `Converted “${book.meta.title}” to MOBI.`;
    } catch (e) {
      error = `Conversion failed: ${String(e)}`;
    }
  }

  async function openDuplicates() {
    showDuplicates = true;
    duplicateLoading = true;
    duplicateError = null;
    duplicateGroups = [];
    try {
      duplicateGroups = await api.findDuplicates();
    } catch (e) {
      duplicateError = String(e);
    } finally {
      duplicateLoading = false;
    }
  }

  async function mergeDuplicates(keepId: string, mergeIds: string[]) {
    duplicateError = null;
    try {
      await api.mergeBooks(keepId, mergeIds);
      replaceBooks(await api.listBooks());
      duplicateGroups = await api.findDuplicates();
      notice = "Merged duplicate entries.";
    } catch (e) {
      duplicateError = String(e);
    }
  }

  async function saveKindleSettings(settings: KindleSettings, password: string | null) {
    await api.saveKindleSettings(settings, password);
    settingsView = await api.getKindleSettings();
    if (pendingSend) {
      const { book, ext } = pendingSend;
      await sendNow(book, ext);
    }
  }

  async function testConnection(settings: KindleSettings, password: string | null) {
    await api.testSmtp(settings, password);
  }

  function closeSettings() {
    showSettings = false;
    pendingSend = null;
  }

  function onWatchChange(nextBooks: Book[] | null) {
    if (nextBooks) {
      replaceBooks(nextBooks);
      void loadCovers();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<main>
  <header>
    <h1>Calibre Lite</h1>
    {#if libraryPath}
      <SearchBar bind:query />
      <button onclick={importBooks}>Import books</button>
      <button onclick={importFolder}>Import folder</button>
      <button onclick={openDuplicates}>Find duplicates</button>
      <button onclick={() => (showAppSettings = true)}>Settings</button>
    {/if}
  </header>

  {#if error}
    <p class="error banner" role="alert">{error}</p>
  {/if}
  {#if notice}
    <p class="note banner" role="status">{notice}</p>
  {/if}

  {#if loading}
    <p class="loading">Opening your library…</p>
  {:else if !libraryPath}
    <section class="setup" data-testid="setup">
      <h2>Set up your library</h2>
      <p class="hint">Two ways to begin. Both keep your books as ordinary files on disk.</p>
      <div class="setup-paths">
        <button class="path-card" data-testid="path-calibre" onclick={importFromCalibre}>
          <h3>Import from Calibre</h3>
          <p>
            Choose your existing calibre library folder. Books, covers, series and tags are
            copied into a new Calibre Lite library.
          </p>
        </button>
        <button class="path-card" data-testid="path-new" onclick={startNewLibrary}>
          <h3>Start a new library</h3>
          <p>Choose an empty folder and add books as you go.</p>
        </button>
      </div>
    </section>
  {:else if books.length === 0}
    <EmptyState onImport={importBooks} onImportFolder={importFolder} />
  {:else}
    <SelectionToolbar
      selectedCount={selected.size}
      onselectall={selectAllVisible}
      onedit={() => (bulkEditing = true)}
      onremove={() => openRemove([...selected])}
      onclear={clearSelection}
    />
    <SortFilterBar
      bind:sort={sortKey}
      bind:dir={sortDir}
      formats={facets.formats}
      tags={facets.tags}
      bind:selectedFormats
      bind:selectedTags
    />
    {#if visibleBooks.length === 0}
      <div class="no-results" data-testid="no-results">
        <p>No books match the current filters.</p>
        <button onclick={clearFilters}>Clear filters</button>
      </div>
    {:else}
      <div class="library-layout">
        <section class="grid" aria-label="Library" role="listbox" aria-multiselectable="true">
          {#each visibleBooks as book (book.id)}
            <BookCard
              {book}
              coverUrl={covers[book.id] ?? null}
              sending={sendingId === book.id}
              selected={selected.has(book.id)}
              actionsDisabled={selected.size > 1}
              onopen={openBook}
              onsend={beginSend}
              onedit={(b) => (editing = b)}
              onfetch={startFetch}
              onselect={onSelect}
            />
          {/each}
        </section>
        {#if selectedBooks.length === 0}
          <aside class="details-panel" data-testid="details-hint">
            <p class="hint">Select a book to see its details.</p>
          </aside>
        {:else if selectedBooks.length === 1}
          <aside class="details-panel">
            <BookDetails
              book={selectedBooks[0]}
              {libraryPath}
              onopen={openBook}
              onedit={(b) => (editing = b)}
              onfetch={startFetch}
              onsend={beginSend}
              onsendusb={sendUsb}
              onconvert={convertKindle}
              onremove={(ids) => openRemove(ids)}
            />
          </aside>
        {/if}
      </div>
    {/if}
  {/if}

  {#if editing}
    <EditDialog book={editing} onsaved={saveEdit} onclose={() => (editing = null)} />
  {/if}
  {#if fetching}
    <FetchDialog
      book={fetching}
      {candidates}
      loading={fetchLoading}
      error={fetchError}
      onapply={applyCandidate}
      onclose={() => (fetching = null)}
    />
  {/if}
  {#if showSettings}
    <KindleSettingsSheet
      view={settingsView}
      onsave={saveKindleSettings}
      ontest={testConnection}
      onclose={closeSettings}
    />
  {/if}
  {#if showAppSettings}
    <SettingsSheet onclose={() => (showAppSettings = false)} onwatch={onWatchChange} />
  {/if}
  {#if showDuplicates}
    <DuplicatesDialog
      groups={duplicateGroups}
      loading={duplicateLoading}
      error={duplicateError}
      onmerge={mergeDuplicates}
      onclose={() => (showDuplicates = false)}
    />
  {/if}
  {#if removingIds}
    <ConfirmRemoveDialog
      count={removingIds.length}
      onconfirm={confirmRemove}
      oncancel={() => (removingIds = null)}
    />
  {/if}
  {#if calibreSource}
    <CalibreImportDialog
      source={calibreSource}
      defaultDestination={calibreDestination}
      onimport={runCalibreImport}
      onclose={() => (calibreSource = null)}
    />
  {/if}
  {#if bulkEditing && selectedBooks.length > 0}
    <BulkEditDialog
      count={selectedBooks.length}
      onsave={saveBulkEdit}
      onclose={() => (bulkEditing = false)}
    />
  {/if}
</main>
