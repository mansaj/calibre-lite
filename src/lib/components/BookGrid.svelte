<script lang="ts">
  import type { Book } from "../filter";
  import BookCard from "./BookCard.svelte";

  let {
    books,
    covers,
    selected,
    sendingId = null,
    loading = false,
    onopen,
    onsend,
    onedit,
    onfetch,
    onselect,
    oncheck,
  }: {
    books: Book[];
    covers: Record<string, string>;
    selected: Set<string>;
    sendingId?: string | null;
    loading?: boolean;
    onopen: (book: Book) => void;
    onsend: (book: Book, ext: string) => void;
    onedit: (book: Book) => void;
    onfetch: (book: Book) => void;
    onselect: (book: Book, event: { metaKey: boolean; ctrlKey: boolean }) => void;
    oncheck: (book: Book) => void;
  } = $props();

  const multiSelected = $derived(selected.size > 1);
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
    {#each books as book (book.id)}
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
{/if}
