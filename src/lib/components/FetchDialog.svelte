<script lang="ts">
  import type { Book, Candidate } from "../filter";

  let {
    book,
    candidates,
    loading,
    error,
    onapply,
    onclose,
  }: {
    book: Book;
    candidates: Candidate[];
    loading: boolean;
    error: string | null;
    onapply: (candidate: Candidate) => Promise<void> | void;
    onclose: () => void;
  } = $props();
</script>

<div class="overlay" role="dialog" aria-label="Fetch metadata">
  <div class="sheet">
    <h2>Metadata for “{book.meta.title}”</h2>
    {#if loading}
      <p>Searching Open Library…</p>
    {:else if error}
      <p class="error" role="alert">{error}</p>
    {:else if candidates.length === 0}
      <p>No candidates found. Try editing the fields by hand.</p>
    {:else}
      <ul class="candidates">
        {#each candidates as candidate}
          <li>
            <div>
              <strong>{candidate.title}</strong>
              <span>{candidate.author}{candidate.year ? ` · ${candidate.year}` : ""}</span>
            </div>
            <button class="primary" onclick={() => onapply(candidate)}>Use this</button>
          </li>
        {/each}
      </ul>
    {/if}
    <div class="actions">
      <button onclick={onclose}>Close</button>
    </div>
  </div>
</div>
