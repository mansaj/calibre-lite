<script lang="ts">
  import { bookTags, type Book } from "../filter";
  import { formatBytes, primaryFile } from "../library";
  import { formatPubdate, formatRating } from "../metadata";
  import Icon from "./Icon.svelte";

  let {
    book,
    coverUrl = null,
    libraryPath,
    onclose,
    onopen,
    onedit,
    onfetch,
    onsend,
    onsendusb,
    onconvert,
    onremove,
  }: {
    book: Book;
    coverUrl?: string | null;
    libraryPath: string | null;
    onclose: () => void;
    onopen: (book: Book) => void;
    onedit: (book: Book) => void;
    onfetch: (book: Book) => void;
    onsend: (book: Book, ext: string) => void;
    onsendusb: (book: Book, ext: string) => void;
    onconvert: (book: Book) => void;
    onremove: (ids: string[]) => void;
  } = $props();

  const primary = $derived(primaryFile(book));
  const sendExt = $derived(primary ? (primary.split(".").pop() ?? "") : "");
  const path = $derived(libraryPath && primary ? `${libraryPath}/${book.id}/${primary}` : "—");
  const tags = $derived(bookTags(book));
  const hasEpub = $derived(book.formats.some((f) => f.ext === "epub"));
  const seriesText = $derived(
    book.meta.series
      ? book.meta.series_index != null
        ? `${book.meta.series} #${book.meta.series_index}`
        : book.meta.series
      : "—",
  );
</script>

<aside class="details-drawer" data-testid="details-drawer" aria-label="Book details">
  <div class="drawer-head">
    <span class="hint">Details</span>
    <button class="icon-btn" aria-label="Close details" onclick={onclose}>
      <Icon name="close" size={16} />
    </button>
  </div>

  {#if coverUrl}
    <img class="drawer-cover" src={coverUrl} alt={`Cover of ${book.meta.title}`} />
  {:else}
    <div class="drawer-cover placeholder" aria-hidden="true">
      {(book.meta.title || "?").slice(0, 1).toUpperCase()}
    </div>
  {/if}

  <h2 class="drawer-title">{book.meta.title}</h2>
  <p class="drawer-author">{book.meta.author}</p>

  <dl class="meta-list">
    <dt>Series</dt>
    <dd>{seriesText}</dd>
    <dt>Tags</dt>
    <dd data-testid="drawer-tags">
      {#if tags.length > 0}
        <span class="tag-chips">
          {#each tags as tag (tag)}<span class="chip">{tag}</span>{/each}
        </span>
      {:else}—{/if}
    </dd>
    <dt>Year</dt>
    <dd>{book.meta.year ?? "—"}</dd>
    <dt>Rating</dt>
    <dd>{formatRating(book.meta.rating) || "—"}</dd>
    <dt>Pubdate</dt>
    <dd>{formatPubdate(book.meta.pubdate, book.meta.year) || "—"}</dd>
    <dt>Publisher</dt>
    <dd>{book.meta.publisher ?? "—"}</dd>
    <dt>Language</dt>
    <dd>{book.meta.language ?? "—"}</dd>
    <dt>ISBN</dt>
    <dd>{book.meta.isbn ?? "—"}</dd>
    <dt>Added</dt>
    <dd>{book.added_at.slice(0, 10)}</dd>
    {#if book.meta.comments}
      <dt>Comments</dt>
      <dd>{book.meta.comments.length > 240 ? `${book.meta.comments.slice(0, 240)}…` : book.meta.comments}</dd>
    {/if}
  </dl>

  <div class="drawer-section">
    <h3>Formats</h3>
    <ul class="formats">
      {#each book.formats as fmt (fmt.filename)}
        <li>{fmt.ext.toUpperCase()} — {fmt.filename} ({formatBytes(fmt.bytes)})</li>
      {/each}
    </ul>
    <p class="file-path" data-testid="file-path">{path}</p>
  </div>

  <div class="drawer-section">
    <h3>Read &amp; metadata</h3>
    <div class="action-list">
      <button onclick={() => onopen(book)}><Icon name="open" size={15} /> Open in reader</button>
      <button onclick={() => onedit(book)}><Icon name="edit" size={15} /> Edit metadata</button>
      <button onclick={() => onfetch(book)}><Icon name="fetch" size={15} /> Fetch metadata</button>
    </div>
  </div>

  <div class="drawer-section">
    <h3>Send to Kindle</h3>
    <div class="action-list">
      <button disabled={!sendExt} onclick={() => sendExt && onsend(book, sendExt)}>
        <Icon name="send" size={15} /> Send to Kindle
      </button>
      <button disabled={!sendExt} onclick={() => sendExt && onsendusb(book, sendExt)}>
        <Icon name="usb" size={15} /> Send via USB
      </button>
      <button disabled={!hasEpub} onclick={() => onconvert(book)}>
        <Icon name="refresh" size={15} /> Convert for Kindle (MOBI)
      </button>
    </div>
  </div>

  <div class="drawer-section">
    <div class="action-list">
      <button class="danger" onclick={() => onremove([book.id])}>
        <Icon name="trash" size={15} /> Remove from library
      </button>
    </div>
  </div>
</aside>
