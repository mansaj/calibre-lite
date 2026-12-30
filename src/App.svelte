<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "./lib/api";
  import type {
    Book,
    DuplicateGroup,
    KindleSettings,
    KindleSettingsView,
    MetaPatch,
  } from "./lib/filter";
  import { applyView, availableFacets, type SortDir, type SortKey } from "./lib/library";
  import { pickDirectory, pickFiles } from "./lib/dialog";
  import { onFileDrop, onLibraryChanged } from "./lib/events";
  import { pushToast } from "./lib/toast.svelte";
  import AppBar from "./lib/components/AppBar.svelte";
  import ContextBar from "./lib/components/ContextBar.svelte";
  import BookGrid from "./lib/components/BookGrid.svelte";
  import DetailsDrawer from "./lib/components/DetailsDrawer.svelte";
  import EmptyState from "./lib/components/EmptyState.svelte";
  import MetadataDialog from "./lib/components/MetadataDialog.svelte";
  import SettingsSheet from "./lib/components/SettingsSheet.svelte";
  import DuplicatesDialog from "./lib/components/DuplicatesDialog.svelte";
  import ConfirmRemoveDialog from "./lib/components/ConfirmRemoveDialog.svelte";
  import BulkEditDialog from "./lib/components/BulkEditDialog.svelte";
  import CalibreImportDialog from "./lib/components/CalibreImportDialog.svelte";
  import ShortcutSheet from "./lib/components/ShortcutSheet.svelte";
  import ToastHost from "./lib/components/ToastHost.svelte";
  import Icon from "./lib/components/Icon.svelte";
  import type SearchBar from "./lib/components/SearchBar.svelte";

  const SENDABLE_FORMATS = ["epub", "pdf", "docx", "txt"];

  interface MetaDialogState {
    bookId: string;
    mode: "edit" | "suggest";
    queue?: { ids: string[]; index: number };
  }

  let books = $state<Book[]>([]);
  let libraryPath = $state<string | null>(null);
  let query = $state("");
  let loading = $state(true);
  let covers = $state<Record<string, string>>({});

  let selected = $state<Set<string>>(new Set());
  let sortKey = $state<SortKey>("title");
  let sortDir = $state<SortDir>("asc");
  let selectedFormats = $state<string[]>([]);
  let selectedTags = $state<string[]>([]);

  let metaDialog = $state<MetaDialogState | null>(null);
  let queueStats = $state({ applied: 0, skipped: 0 });
  let settingsTab = $state<"general" | "kindle" | null>(null);
  let settingsView = $state<KindleSettingsView | null>(null);
  let pendingSend = $state<{ book: Book; ext: string } | null>(null);
  let sendingId = $state<string | null>(null);

  let showDuplicates = $state(false);
  let duplicateGroups = $state<DuplicateGroup[]>([]);
  let duplicateLoading = $state(false);
  let duplicateError = $state<string | null>(null);
  let removingIds = $state<string[] | null>(null);
  let bulkEditing = $state(false);
  let calibreSource = $state<string | null>(null);
  let calibreDestination = $state("");
  let shortcutsOpen = $state(false);
  let searchbar = $state<SearchBar | undefined>();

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
  const drawerBook = $derived(selectedBooks.length === 1 ? selectedBooks[0] : null);
  const metaBook = $derived.by(() => {
    const d = metaDialog;
    if (!d) {
      return null;
    }
    return books.find((b) => b.id === d.bookId) ?? null;
  });
  const metaQueue = $derived(
    metaDialog?.queue
      ? { index: metaDialog.queue.index, total: metaDialog.queue.ids.length }
      : null,
  );
  const dialogOpen = $derived(
    metaDialog !== null ||
      settingsTab !== null ||
      showDuplicates ||
      removingIds !== null ||
      bulkEditing ||
      calibreSource !== null ||
      shortcutsOpen,
  );

  function notify(message: string) {
    pushToast(message, "success");
  }

  function fail(message: string) {
    pushToast(message, "error");
  }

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
        notify("New books arrived from the watch folder.");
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
    try {
      libraryPath = await api.getLibraryPath();
      if (libraryPath) {
        replaceBooks(await api.listBooks());
        loading = false;
        void loadCovers();
      }
    } catch (e) {
      fail(`Could not load the library: ${String(e)}`);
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
          // A missing cover is not worth an error; the placeholder stands in.
        }
      }
    }
    await Promise.all(
      Array.from({ length: Math.min(6, pending.length) }, () => worker()),
    );
    covers = next;
  }

  async function refreshCover(id: string) {
    try {
      const url = await api.coverDataUrl(id);
      const next = { ...covers };
      if (url) {
        next[id] = url;
      } else {
        delete next[id];
      }
      covers = next;
    } catch {
      // Cover refresh failure is not fatal.
    }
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
    try {
      const dir = await pickDirectory();
      if (!dir) {
        return;
      }
      libraryPath = dir;
      replaceBooks(await api.setLibrary(dir));
      await loadCovers();
    } catch (e) {
      fail(String(e));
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
      parent = trimmed + sep; // drive root, e.g. C:\\
    } else {
      parent = trimmed;
    }
    return parent.endsWith(sep)
      ? `${parent}Calibre Lite Library`
      : `${parent}${sep}Calibre Lite Library`;
  }

  async function importFromCalibre() {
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
    notify(`${parts.join(", ")}.`);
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
    if (paths.length === 0) {
      return;
    }
    try {
      const outcome = await api.importFiles(paths);
      replaceBooks(outcome.books);
      await loadCovers();
      notify(importNotice("Imported", paths.length, outcome.auto_fetched));
    } catch (e) {
      // A failed file can still leave earlier files imported; refresh then report.
      await refreshBooks();
      fail(String(e));
    }
  }

  async function importBooks() {
    try {
      const paths = await pickFiles();
      await importPaths(paths);
    } catch (e) {
      fail(String(e));
    }
  }

  async function importFolder() {
    try {
      const dir = await pickDirectory();
      if (!dir) {
        return;
      }
      const outcome = await api.importFolder(dir);
      replaceBooks(outcome.books);
      await loadCovers();
      notify(
        `Imported books from the folder.${
          outcome.auto_fetched > 0
            ? ` Filled in metadata for ${outcome.auto_fetched} book${outcome.auto_fetched === 1 ? "" : "s"}.`
            : ""
        }`,
      );
    } catch (e) {
      await refreshBooks();
      fail(String(e));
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

  function toggleCheck(book: Book) {
    const next = new Set(selected);
    if (next.has(book.id)) {
      next.delete(book.id);
    } else {
      next.add(book.id);
    }
    selected = next;
  }

  function selectAllVisible() {
    selected = new Set(visibleBooks.map((b) => b.id));
  }

  function clearSelection() {
    selected = new Set();
  }

  function isTyping(target: EventTarget | null): boolean {
    const el = target as HTMLElement | null;
    if (!el || !el.tagName) {
      return false;
    }
    const tag = el.tagName;
    return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || el.isContentEditable;
  }

  function onKeydown(event: KeyboardEvent) {
    const mod = event.metaKey || event.ctrlKey;
    if (event.key === "Escape") {
      if (dialogOpen) {
        return;
      }
      if (selected.size > 0) {
        clearSelection();
      }
      return;
    }
    if (isTyping(event.target) || dialogOpen) {
      return;
    }
    if (event.key === "/") {
      event.preventDefault();
      searchbar?.focus();
      return;
    }
    if (event.key === "?") {
      event.preventDefault();
      shortcutsOpen = true;
      return;
    }
    if (mod && (event.key === "a" || event.key === "A")) {
      if (libraryPath && visibleBooks.length > 0) {
        event.preventDefault();
        selectAllVisible();
      }
      return;
    }
    if (mod && (event.key === "e" || event.key === "E")) {
      if (selectedBooks.length === 1) {
        event.preventDefault();
        openEdit(selectedBooks[0]);
      }
      return;
    }
    if (mod && (event.key === "o" || event.key === "O")) {
      if (libraryPath) {
        event.preventDefault();
        void importBooks();
      }
    }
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
    try {
      replaceBooks(await api.deleteBooks(ids));
      notify(`Removed ${ids.length} book${ids.length === 1 ? "" : "s"} to the library trash.`);
    } catch (e) {
      fail(`Remove failed: ${String(e)}`);
    }
  }

  async function saveBulkEdit(patch: MetaPatch) {
    const ids = [...selected];
    const updated = await api.updateBooks(ids, patch);
    replaceBooks(updated);
    bulkEditing = false;
    notify(`Updated ${ids.length} book${ids.length === 1 ? "" : "s"}.`);
  }

  async function openBook(book: Book) {
    try {
      await api.openBook(book.id);
    } catch (e) {
      fail(String(e));
    }
  }

  function openEdit(book: Book) {
    metaDialog = { bookId: book.id, mode: "edit" };
  }

  function openFetch(book: Book) {
    queueStats = { applied: 0, skipped: 0 };
    metaDialog = { bookId: book.id, mode: "suggest" };
  }

  function startContextEdit() {
    if (selectedBooks.length === 1) {
      openEdit(selectedBooks[0]);
    } else if (selectedBooks.length > 1) {
      bulkEditing = true;
    }
  }

  function startContextFetch() {
    if (selectedBooks.length === 1) {
      openFetch(selectedBooks[0]);
    } else if (selectedBooks.length > 1) {
      queueStats = { applied: 0, skipped: 0 };
      const ids = selectedBooks.map((b) => b.id);
      metaDialog = { bookId: ids[0], mode: "suggest", queue: { ids, index: 0 } };
    }
  }

  async function saveEdit(patch: MetaPatch) {
    const d = metaDialog;
    if (!d) {
      return;
    }
    const updated = await api.updateBook(d.bookId, patch);
    replaceBooks(books.map((b) => (b.id === updated.id ? updated : b)));
    metaDialog = null;
    notify("Saved.");
  }

  function advanceQueue(appliedDelta: number, skippedDelta: number) {
    const d = metaDialog;
    const q = d?.queue;
    if (!d || !q) {
      return;
    }
    queueStats = {
      applied: queueStats.applied + appliedDelta,
      skipped: queueStats.skipped + skippedDelta,
    };
    let next = q.index + 1;
    const known = new Set(books.map((b) => b.id));
    while (next < q.ids.length && !known.has(q.ids[next])) {
      next++;
    }
    if (next >= q.ids.length) {
      notify(
        `Applied to ${queueStats.applied} book${queueStats.applied === 1 ? "" : "s"}, skipped ${queueStats.skipped}.`,
      );
      metaDialog = null;
      return;
    }
    metaDialog = { bookId: q.ids[next], mode: "suggest", queue: { ids: q.ids, index: next } };
  }

  function stopQueue() {
    if (metaDialog?.queue) {
      notify(
        `Stopped review — applied to ${queueStats.applied} book${queueStats.applied === 1 ? "" : "s"}, skipped ${queueStats.skipped}.`,
      );
    }
    metaDialog = null;
  }

  function closeMetaDialog() {
    if (metaDialog?.queue) {
      stopQueue();
    } else {
      metaDialog = null;
    }
  }

  async function applyMetadata(patch: MetaPatch, coverUrl: string | null) {
    const d = metaDialog;
    if (!d) {
      return;
    }
    const id = d.bookId;
    const book = books.find((b) => b.id === id);
    if (!book) {
      fail("That book is no longer in the library.");
      return;
    }
    let updated = book;
    if (Object.keys(patch).length > 0) {
      updated = await api.updateBook(id, patch);
    }
    let coverApplied = false;
    let coverError: string | null = null;
    if (coverUrl) {
      const outcome = await api.applyCoverUrl(id, coverUrl);
      updated = outcome.book;
      coverApplied = outcome.cover_applied;
      coverError = outcome.cover_error ?? null;
    }
    replaceBooks(books.map((b) => (b.id === updated.id ? updated : b)));
    if (coverUrl && coverApplied) {
      await refreshCover(id);
    }
    if (d.queue) {
      if (coverError) {
        fail(`Cover skipped for “${book.meta.title}” (${coverError})`);
      }
      advanceQueue(1, 0);
      return;
    }
    if (coverError) {
      fail(`Metadata updated; cover skipped (${coverError})`);
    } else if (coverApplied) {
      notify("Metadata and cover updated.");
    } else {
      notify("Metadata updated.");
    }
    metaDialog = null;
  }

  function skipQueue() {
    advanceQueue(0, 1);
  }

  async function beginSend(book: Book, ext: string) {
    if (!SENDABLE_FORMATS.includes(ext)) {
      fail(`Kindle accepts EPUB, PDF, DOCX and TXT files; .${ext} is not supported`);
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
        settingsTab = "kindle";
        return;
      }
      await sendNow(book, ext);
    } catch (e) {
      fail(String(e));
    }
  }

  async function sendNow(book: Book, ext: string) {
    sendingId = book.id;
    try {
      await api.sendToKindle(book.id, ext);
      notify(`Sent “${book.meta.title}” to your Kindle.`);
      pendingSend = null;
      settingsTab = null;
    } catch (e) {
      fail(`Send failed: ${String(e)}`);
    } finally {
      sendingId = null;
    }
  }

  async function sendUsb(book: Book, ext: string) {
    try {
      const dest = await api.sendToKindleUsb(book.id, ext);
      notify(`Copied “${book.meta.title}” to your Kindle (${dest}).`);
    } catch (e) {
      fail(`USB send failed: ${String(e)}`);
    }
  }

  async function convertKindle(book: Book) {
    try {
      const updated = await api.convertToKindle(book.id);
      replaceBooks(books.map((b) => (b.id === updated.id ? updated : b)));
      notify(`Converted “${book.meta.title}” to MOBI.`);
    } catch (e) {
      fail(`Conversion failed: ${String(e)}`);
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
      notify("Merged duplicate entries.");
    } catch (e) {
      duplicateError = String(e);
    }
  }

  async function openSettings(tab: "general" | "kindle") {
    try {
      settingsView = await api.getKindleSettings();
    } catch {
      settingsView = null;
    }
    settingsTab = tab;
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
    settingsTab = null;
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

<a class="skip-link" href="#library">Skip to library</a>

<main>
  <AppBar
    bind:query
    bind:searchbar
    showActions={Boolean(libraryPath) && !loading}
    onaddfiles={importBooks}
    onaddfolder={importFolder}
    oncalibre={() => void importFromCalibre()}
    onduplicates={() => void openDuplicates()}
    onsettings={() => void openSettings("general")}
  />

  {#if loading}
    <div id="library">
      <BookGrid
        books={[]}
        covers={{}}
        selected={new Set()}
        loading={true}
        onopen={() => {}}
        onsend={() => {}}
        onedit={() => {}}
        onfetch={() => {}}
        onselect={() => {}}
        oncheck={() => {}}
      />
    </div>
  {:else if !libraryPath}
    <section class="setup" data-testid="setup">
      <h2>Set up your library</h2>
      <p class="setup-lead">
        Two ways to begin. Both keep your books as ordinary files on disk — nothing is locked in.
      </p>
      <div class="setup-paths">
        <button class="path-card" data-testid="path-calibre" onclick={importFromCalibre}>
          <h3><Icon name="download" size={19} /> Import from Calibre</h3>
          <p>
            Choose your existing calibre library folder. Books, covers, series and tags are
            copied into a new Calibre Lite library; your calibre folder stays untouched.
          </p>
        </button>
        <button class="path-card" data-testid="path-new" onclick={startNewLibrary}>
          <h3><Icon name="plus" size={19} /> Start a new library</h3>
          <p>Pick a folder for a fresh library and add books as you go.</p>
        </button>
      </div>
    </section>
  {:else if books.length === 0}
    <div id="library">
      <EmptyState onImport={importBooks} onImportFolder={importFolder} />
    </div>
  {:else}
    <ContextBar
      selectedCount={selected.size}
      totalVisible={visibleBooks.length}
      canSend={selectedBooks.length === 1 && SENDABLE_FORMATS.includes(selectedBooks[0]?.formats[0]?.ext ?? "")}
      bind:sort={sortKey}
      bind:dir={sortDir}
      formats={facets.formats}
      tags={facets.tags}
      bind:selectedFormats
      bind:selectedTags
      onedit={startContextEdit}
      onfetch={startContextFetch}
      onsend={() => {
        const b = selectedBooks[0];
        if (b) {
          const ext = b.formats[0]?.ext ?? "";
          void beginSend(b, ext);
        }
      }}
      onremove={() => openRemove([...selected])}
      onclear={clearSelection}
      onselectall={selectAllVisible}
    />
    {#if visibleBooks.length === 0}
      <div class="no-results" data-testid="no-results">
        <p>No books match the current filters.</p>
        <button onclick={clearFilters}>Clear filters</button>
      </div>
    {:else}
      <div class="library-layout">
        <div class="library-content" id="library">
          <BookGrid
            books={visibleBooks}
            {covers}
            {selected}
            sendingId={sendingId}
            onopen={openBook}
            onsend={beginSend}
            onedit={openEdit}
            onfetch={openFetch}
            onselect={onSelect}
            oncheck={toggleCheck}
          />
        </div>
        {#if drawerBook}
          <DetailsDrawer
            book={drawerBook}
            coverUrl={covers[drawerBook.id] ?? null}
            {libraryPath}
            onclose={clearSelection}
            onopen={openBook}
            onedit={openEdit}
            onfetch={openFetch}
            onsend={beginSend}
            onsendusb={sendUsb}
            onconvert={convertKindle}
            onremove={openRemove}
          />
        {/if}
      </div>
    {/if}
  {/if}

  {#if metaDialog && metaBook}
    {#key `${metaDialog.bookId}-${metaDialog.mode}-${metaDialog.queue?.index ?? "single"}`}
      <MetadataDialog
        book={metaBook}
        initialMode={metaDialog.mode}
        queue={metaQueue}
        onsave={saveEdit}
        onapply={applyMetadata}
        onskip={skipQueue}
        onstop={stopQueue}
        onclose={closeMetaDialog}
      />
    {/key}
  {/if}
  {#if settingsTab}
    {#key settingsTab}
      <SettingsSheet
        view={settingsView}
        initialTab={settingsTab}
        onsavekindle={saveKindleSettings}
        ontestkindle={testConnection}
        onwatch={onWatchChange}
        onclose={closeSettings}
      />
    {/key}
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
  {#if shortcutsOpen}
    <ShortcutSheet onclose={() => (shortcutsOpen = false)} />
  {/if}
</main>

<ToastHost />
