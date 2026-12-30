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

  // Selected "keep" id keyed by the group's book ids: a merge that shifts the
  // groups list cannot carry a stale choice into another group.
  const groupKey = (group: DuplicateGroup) => group.books.map((b) => b.id).join("|");
  let keep = $state<Record<string, string>>({});
  let merging = $state(false);

  async function merge(group: DuplicateGroup) {
    if (merging) {
      return;
    }
    const key = groupKey(group);
    const keepId = keep[key] ?? group.books[0].id;
    const mergeIds = group.books.filter((b: Book) => b.id !== keepId).map((b) => b.id);
    merging = true;
    try {
      await onmerge(keepId, mergeIds);
    } finally {
      merging = false;
    }
  }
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
      {#each groups as group (groupKey(group))}
        <section class="dup-group" data-testid="dup-group">
          <h3>
            {group.books.length} entries — {group.reason === "same file" ? "same file" : "same title"}
          </h3>
          <ul class="candidates">
            {#each group.books as book (book.id)}
              <li>
                <label class="dup-choice">
                  <input
                    type="radio"
                    name={`keep-${groupKey(group)}`}
                    checked={(keep[groupKey(group)] ?? group.books[0].id) === book.id}
                    onchange={() => (keep[groupKey(group)] = book.id)}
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
          <button class="primary" disabled={merging} onclick={() => merge(group)}>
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
