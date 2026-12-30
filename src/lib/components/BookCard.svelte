<script lang="ts">
  import { formatBadges, preferredFormat, type Book } from "../filter";
  import Icon from "./Icon.svelte";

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
    oncheck = () => {},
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
    oncheck?: (book: Book) => void;
  } = $props();

  const badges = $derived(formatBadges(book));
  const ext = $derived(preferredFormat(book));
  const initial = $derived((book.meta.title || "?").slice(0, 1).toUpperCase());
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="card {selected ? 'selected' : ''}"
  role="option"
  aria-selected={selected}
  tabindex="0"
  data-testid="book-card"
  onclick={(e) => onselect(book, e)}
  onkeydown={(e) => {
    if (e.target !== e.currentTarget) {
      return;
    }
    if (e.key === " " || e.key === "Spacebar") {
      e.preventDefault();
      oncheck(book);
    } else if (e.key === "Enter") {
      e.preventDefault();
      onopen(book);
    }
  }}
>
  <button
    class="cover"
    ondblclick={(e) => {
      e.stopPropagation();
      onopen(book);
    }}
    title="Double-click to open in your reader"
    aria-label={`Cover of ${book.meta.title}`}
    tabindex="-1"
  >
    {#if coverUrl}
      <img src={coverUrl} alt="" loading="lazy" />
    {:else}
      <span class="cover-placeholder" aria-hidden="true">{initial}</span>
    {/if}
  </button>
  <button
    class="select-check"
    aria-label={selected ? `Deselect ${book.meta.title}` : `Select ${book.meta.title}`}
    aria-pressed={selected}
    onclick={(e) => {
      e.stopPropagation();
      oncheck(book);
    }}
  >
    <Icon name="check" size={14} />
  </button>
  <div class="quick-actions">
    <button
      class="icon-btn"
      aria-label={`Edit metadata for ${book.meta.title}`}
      disabled={actionsDisabled}
      onclick={(e) => {
        e.stopPropagation();
        onedit(book);
      }}
    >
      <Icon name="edit" size={15} />
    </button>
    <button
      class="icon-btn"
      aria-label={`Fetch metadata for ${book.meta.title}`}
      disabled={actionsDisabled}
      onclick={(e) => {
        e.stopPropagation();
        onfetch(book);
      }}
    >
      <Icon name="fetch" size={15} />
    </button>
    <button
      class="icon-btn"
      aria-label={`Send ${book.meta.title} to Kindle`}
      disabled={actionsDisabled || sending || !ext}
      onclick={(e) => {
        e.stopPropagation();
        if (ext) {
          onsend(book, ext);
        }
      }}
    >
      <Icon name="send" size={15} />
    </button>
  </div>
  <div class="meta">
    <h3 class="title" title={book.meta.title}>{book.meta.title}</h3>
    <p class="author">{book.meta.author}</p>
    <div class="badges">
      {#each badges as badge}<span class="badge">{badge}</span>{/each}
    </div>
  </div>
</div>
