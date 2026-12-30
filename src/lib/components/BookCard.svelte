<script lang="ts">
  import type { Book } from "../filter";
  import { formatBadges, preferredFormat } from "../filter";

  let {
    book,
    coverUrl = null,
    sending = false,
    selected = false,
    actionsDisabled = false,
    onopen,
    onsend,
    onedit,
    onfetch,
    onselect = () => {},
  }: {
    book: Book;
    coverUrl?: string | null;
    sending?: boolean;
    selected?: boolean;
    actionsDisabled?: boolean;
    onopen: (book: Book) => void;
    onsend: (book: Book, ext: string) => void;
    onedit: (book: Book) => void;
    onfetch: (book: Book) => void;
    onselect?: (book: Book, event: { metaKey: boolean; ctrlKey: boolean }) => void;
  } = $props();

  const badges = $derived(formatBadges(book));
  const ext = $derived(preferredFormat(book));
</script>

<div
  class="card {selected ? 'selected' : ''}"
  role="option"
  aria-selected={selected}
  tabindex="0"
  data-testid="book-card"
  onclick={(e) => onselect(book, e)}
  onkeydown={(e) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      onselect(book, e);
    }
  }}
>
  <button
    class="cover"
    ondblclick={() => onopen(book)}
    title="Double-click to open in your reader"
    aria-label={`Cover of ${book.meta.title}`}
  >
    {#if coverUrl}
      <img src={coverUrl} alt={`Cover of ${book.meta.title}`} />
    {:else}
      <span class="placeholder" aria-hidden="true">{book.meta.title.slice(0, 1).toUpperCase()}</span>
    {/if}
  </button>
  <div class="meta">
    <h3 class="title" title={book.meta.title}>{book.meta.title}</h3>
    <p class="author">{book.meta.author}</p>
    <div class="badges">
      {#each badges as badge}<span class="badge">{badge}</span>{/each}
    </div>
    <div class="actions">
      <button disabled={actionsDisabled} onclick={() => onedit(book)}>Edit</button>
      <button disabled={actionsDisabled} onclick={() => onfetch(book)}>Fetch metadata</button>
      <button
        class="primary"
        disabled={actionsDisabled || sending || !ext}
        onclick={() => ext && onsend(book, ext)}
      >
        {sending ? "Sending…" : "Send to Kindle"}
      </button>
    </div>
  </div>
</div>
