<script lang="ts">
  import type { SortDir, SortKey } from "../library";

  let {
    sort = $bindable<SortKey>("title"),
    dir = $bindable<SortDir>("asc"),
    formats = [],
    tags = [],
    selectedFormats = $bindable<string[]>([]),
    selectedTags = $bindable<string[]>([]),
  }: {
    sort?: SortKey;
    dir?: SortDir;
    formats?: string[];
    tags?: string[];
    selectedFormats?: string[];
    selectedTags?: string[];
  } = $props();

  function toggle(list: string[], value: string): string[] {
    return list.includes(value) ? list.filter((v) => v !== value) : [...list, value];
  }
</script>

<div class="sort-filter" data-testid="sort-filter">
  <label>
    Sort
    <select bind:value={sort} aria-label="Sort by">
      <option value="title">Title</option>
      <option value="author">Author</option>
      <option value="added">Recently added</option>
      <option value="series">Series</option>
    </select>
  </label>
  <button onclick={() => (dir = dir === "asc" ? "desc" : "asc")} aria-label="Toggle sort direction">
    {dir === "asc" ? "Ascending ↑" : "Descending ↓"}
  </button>
  {#if formats.length > 0}
    <div class="chips" role="group" aria-label="Filter by format">
      {#each formats as fmt (fmt)}
        <button
          class={"chip" + (selectedFormats.includes(fmt) ? " active" : "")}
          aria-pressed={selectedFormats.includes(fmt)}
          onclick={() => (selectedFormats = toggle(selectedFormats, fmt))}
        >
          {fmt.toUpperCase()}
        </button>
      {/each}
    </div>
  {/if}
  {#if tags.length > 0}
    <div class="chips" role="group" aria-label="Filter by tag">
      {#each tags as tag (tag)}
        <button
          class={"chip" + (selectedTags.includes(tag) ? " active" : "")}
          aria-pressed={selectedTags.includes(tag)}
          onclick={() => (selectedTags = toggle(selectedTags, tag))}
        >
          {tag}
        </button>
      {/each}
    </div>
  {/if}
  {#if selectedFormats.length > 0 || selectedTags.length > 0}
    <button
      onclick={() => {
        selectedFormats = [];
        selectedTags = [];
      }}>Clear filters</button
    >
  {/if}
</div>
