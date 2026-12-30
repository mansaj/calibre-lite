<script lang="ts">
  import type { Book } from "../filter";
  import BookCard from "./BookCard.svelte";

  let {
    books,
    totalBooks = null,
    covers,
    selected,
    sendingId = null,
    loading = false,
    viewKey = "",
    batchSize = 60,
    onopen,
    onsend,
    onedit,
    onfetch,
    onselect,
    oncheck,
  }: {
    books: Book[];
    totalBooks?: number | null;
    covers: Record<string, string>;
    selected: Set<string>;
    sendingId?: string | null;
    loading?: boolean;
    viewKey?: string;
    batchSize?: number;
    onopen: (book: Book) => void;
    onsend: (book: Book, ext: string) => void;
    onedit: (book: Book) => void;
    onfetch: (book: Book) => void;
    onselect: (book: Book, event: { metaKey: boolean; ctrlKey: boolean }) => void;
    oncheck: (book: Book) => void;
  } = $props();

  const multiSelected = $derived(selected.size > 1);
  let visibleCount = $state(batchSize);
  let sentinel: HTMLDivElement | undefined = $state();
  const shown = $derived(Math.min(visibleCount, books.length));
  const visible = $derived(books.slice(0, shown));
  const remaining = $derived(books.length - shown);

  // A new view (query, filters, sort) starts again from the first batch.
  $effect(() => {
    viewKey;
    visibleCount = batchSize;
  });

  function loadMore() {
    visibleCount = Math.min(books.length, visibleCount + batchSize);
  }

  $effect(() => {
    if (typeof IntersectionObserver === "undefined" || !sentinel || remaining <= 0) {
      return;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          loadMore();
        }
      },
      { rootMargin: "600px 0px" },
    );
    observer.observe(sentinel);
    return () => observer.disconnect();
  });
</script>

{#if loading}
  <section class="grid" aria-label="Loading library" aria-busy="true">
    {#each Array(8) as _, i (i)}
      <div class="skeleton-card" data-testid="skeleton-card">
        <div class="skeleton-cover"></div>
        <div class="skeleton-line"></div>
        <div class="skeleton-line short"></div>
      </div>
    {/each}
  </section>
{:else}
  <section class="grid" aria-label="Library" role="listbox" aria-multiselectable="true">
    {#each visible as book (book.id)}
      <BookCard
        {book}
        coverUrl={covers[book.id] ?? null}
        sending={sendingId === book.id}
        selected={selected.has(book.id)}
        actionsDisabled={multiSelected}
        onopen={onopen}
        onsend={onsend}
        onedit={onedit}
        onfetch={onfetch}
        onselect={onselect}
        oncheck={oncheck}
      />
    {/each}
  </section>
  {#if books.length > 0}
    {@const libraryTotal = totalBooks ?? books.length}
    <div class="grid-foot">
      {#if remaining > 0 || books.length < libraryTotal || libraryTotal > batchSize}
        <p class="hint" data-testid="grid-status" aria-live="polite">
          Showing {shown} of {libraryTotal}
        </p>
      {/if}
      {#if remaining > 0}
        <button data-testid="show-more" onclick={loadMore}>
          Show more books ({remaining} left)
        </button>
      {/if}
      <div class="grid-sentinel" bind:this={sentinel} aria-hidden="true"></div>
    </div>
  {/if}
{/if}
