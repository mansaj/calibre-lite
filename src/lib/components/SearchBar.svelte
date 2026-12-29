<script lang="ts">
  let { query = $bindable("") }: { query?: string } = $props();
</script>

<input
  class="search"
  type="search"
  placeholder="Search title or author"
  aria-label="Search title or author"
  bind:value={query}
/>
