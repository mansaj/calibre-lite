<script lang="ts">
  import type { Book, DuplicateGroup } from "../filter";

  let {
    groups,
    loading,
    error,
    onmerge,
    onclose,
  }: {
    groups: DuplicateGroup[];
    loading: boolean;
    error: string | null;
    onmerge: (keepId: string, mergeIds: string[]) => Promise<void> | void;
    onclose: () => void;
  } = $props();

  // Selected "keep" id per group index.
  let keep = $state<Record<number, string>>({});
</script>

<div class="overlay" role="dialog" aria-label="Find duplicates">
  <div class="sheet">
    <h2>Duplicates</h2>
    {#if loading}
      <p>Comparing books…</p>
    {:else if error}
      <p class="error" role="alert">{error}</p>
    {:else if groups.length === 0}
      <p>No duplicates found.</p>
    {:else}
      {#each groups as group, index}
        <section class="dup-group" data-testid="dup-group">
          <h3>
            {group.books.length} entries — {group.reason === "same file" ? "same file" : "same title"}
          </h3>
          <ul class="candidates">
            {#each group.books as book}
              <li>
                <label class="dup-choice">
                  <input
                    type="radio"
                    name={`keep-${index}`}
                    checked={(keep[index] ?? group.books[0].id) === book.id}
                    onchange={() => (keep[index] = book.id)}
                  />
                  <span>
                    <strong>{book.meta.title}</strong> — {book.meta.author} ({book.formats
                      .map((f) => f.ext.toUpperCase())
                      .join(", ")})
                  </span>
                </label>
              </li>
            {/each}
          </ul>
          <button
            class="primary"
            onclick={() => {
              const keepId = keep[index] ?? group.books[0].id;
              const mergeIds = group.books.filter((b: Book) => b.id !== keepId).map((b) => b.id);
              onmerge(keepId, mergeIds);
            }}
          >
            Merge into the chosen book
          </button>
        </section>
      {/each}
    {/if}
    <div class="actions">
      <button onclick={onclose}>Close</button>
    </div>
  </div>
</div>
