<script lang="ts">
  import type { Book } from "../filter";
  import { formatBytes, primaryFile } from "../library";

  let {
    book,
    libraryPath,
    onopen,
    onedit,
    onfetch,
    onsend,
    onsendusb,
    onconvert,
    onremove,
  }: {
    book: Book;
    libraryPath: string | null;
    onopen: (book: Book) => void;
    onedit: (book: Book) => void;
    onfetch: (book: Book) => void;
    onsend: (book: Book, ext: string) => void;
    onsendusb: (book: Book, ext: string) => void;
    onconvert: (book: Book) => void;
    onremove: (ids: string[]) => void;
  } = $props();

  const primary = $derived(primaryFile(book));
  const path = $derived(
    libraryPath && primary ? `${libraryPath}/${book.id}/${primary}` : "—",
  );
  const sendExt = $derived(primary ? primary.split(".").pop() ?? "" : "");
</script>

<section class="book-details" data-testid="book-details">
  <h2 class="detail-title">{book.meta.title}</h2>
  <dl>
    <dt>Author</dt>
    <dd>{book.meta.author}</dd>
    <dt>Series</dt>
    <dd>{book.meta.series ?? "—"}</dd>
    <dt>Tag</dt>
    <dd>{book.meta.tag ?? "—"}</dd>
    <dt>Added</dt>
    <dd>{book.added_at.slice(0, 10)}</dd>
  </dl>
  <h3>Formats</h3>
  <ul class="formats">
    {#each book.formats as fmt (fmt.filename)}
      <li>{fmt.ext.toUpperCase()} — {fmt.filename} ({formatBytes(fmt.bytes)})</li>
    {/each}
  </ul>
  <h3>File</h3>
  <p class="file-path" data-testid="file-path">{path}</p>
  <div class="actions">
    <button onclick={() => onopen(book)}>Open</button>
    <button onclick={() => onedit(book)}>Edit</button>
    <button onclick={() => onfetch(book)}>Fetch metadata</button>
    <button class="primary" onclick={() => onsend(book, sendExt)}>Send to Kindle</button>
    <button disabled={!sendExt} onclick={() => sendExt && onsendusb(book, sendExt)}>
      Send via USB
    </button>
    <button disabled={!book.formats.some((f) => f.ext === "epub")} onclick={() => onconvert(book)}>
      Convert for Kindle (MOBI)
    </button>
    <button onclick={() => onremove([book.id])}>Remove</button>
  </div>
</section>
