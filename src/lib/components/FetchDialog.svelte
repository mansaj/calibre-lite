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
    onapply: (candidate: Candidate, replaceCover: boolean) => Promise<void> | void;
    onclose: () => void;
  } = $props();

  let replaceCover = $state(true);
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
      <label class="replace-cover">
        <input type="checkbox" bind:checked={replaceCover} />
        Replace cover
      </label>
      <ul class="candidates">
        {#each candidates as candidate}
          <li>
            {#if candidate.cover_preview}
              <img
                class="candidate-cover"
                src={candidate.cover_preview}
                alt="Cover for {candidate.title}"
              />
            {:else}
              <div class="candidate-cover placeholder" aria-hidden="true"></div>
            {/if}
            <div class="candidate-text">
              <strong>{candidate.title}</strong>
              <span>
                {candidate.author}{candidate.year ? ` · ${candidate.year}` : ""} · {candidate.source}
              </span>
            </div>
            <button class="primary" onclick={() => onapply(candidate, replaceCover)}>Use this</button>
          </li>
        {/each}
      </ul>
    {/if}
    <div class="actions">
      <button onclick={onclose}>Close</button>
    </div>
  </div>
</div>
