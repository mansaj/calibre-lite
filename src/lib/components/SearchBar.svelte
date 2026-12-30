<script lang="ts">
  import Icon from "./Icon.svelte";

  let { query = $bindable("") }: { query?: string } = $props();
  let input: HTMLInputElement | undefined = $state();

  export function focus() {
    input?.focus();
    input?.select();
  }
</script>

<div class="search-wrap">
  <Icon name="search" size={16} />
  <input
    bind:this={input}
    type="search"
    placeholder="Search title, author, tags, series, ISBN…"
    aria-label="Search title, author, tags, series, ISBN"
    bind:value={query}
  />
  {#if query === ""}
    <kbd class="search-hint">/</kbd>
  {/if}
</div>
