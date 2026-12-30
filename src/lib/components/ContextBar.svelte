<script lang="ts">
  import type { SortDir, SortKey } from "../library";
  import Icon from "./Icon.svelte";

  let {
    selectedCount = 0,
    totalVisible = 0,
    allSelected = false,
    canSend = false,
    sort = $bindable<SortKey>("title"),
    dir = $bindable<SortDir>("asc"),
    formats = [],
    tags = [],
    selectedFormats = $bindable<string[]>([]),
    selectedTags = $bindable<string[]>([]),
    series = [],
    selectedSeries = $bindable<string[]>([]),
    onedit,
    onfetch,
    onsend,
    onremove,
    onclear,
    onselectall,
  }: {
    selectedCount?: number;
    totalVisible?: number;
    allSelected?: boolean;
    canSend?: boolean;
    sort?: SortKey;
    dir?: SortDir;
    formats?: string[];
    tags?: string[];
    selectedFormats?: string[];
    selectedTags?: string[];
    series?: string[];
    selectedSeries?: string[];
    onedit: () => void;
    onfetch: () => void;
    onsend: () => void;
    onremove: () => void;
    onclear: () => void;
    onselectall: () => void;
  } = $props();

  function toggle(list: string[], value: string): string[] {
    return list.includes(value) ? list.filter((v) => v !== value) : [...list, value];
  }
</script>

<div class="context-bar" data-testid="context-bar">
  {#if selectedCount > 0}
    <span class="selection-count" data-testid="selected-count">{selectedCount} selected</span>
    <button class="primary" onclick={onedit}><span class="btn-icon-label"><Icon name="edit" size={15} /> Edit metadata</span></button>
    <button onclick={onfetch}><span class="btn-icon-label"><Icon name="fetch" size={15} /> Fetch metadata</span></button>
    <button disabled={!canSend} onclick={onsend}><span class="btn-icon-label"><Icon name="send" size={15} /> Send to Kindle</span></button>
    <button class="danger" onclick={onremove}><span class="btn-icon-label"><Icon name="trash" size={15} /> Remove</span></button>
    <button class="ghost" onclick={onclear}>Clear</button>
  {:else}
    <label class="sort-control">
      <span class="hint">Sort</span>
      <select bind:value={sort} aria-label="Sort by">
        <option value="title">Title</option>
        <option value="author">Author</option>
        <option value="added">Recently added</option>
        <option value="series">Series</option>
        <option value="year">Year</option>
      </select>
    </label>
    <button
      class="icon-btn sort-dir"
      aria-label={dir === "asc" ? "Sort direction ascending, click for descending" : "Sort direction descending, click for ascending"}
      title={dir === "asc" ? "Ascending" : "Descending"}
      onclick={() => (dir = dir === "asc" ? "desc" : "asc")}
    >
      <Icon name="sort" size={16} />
      <span class="hint">{dir === "asc" ? "A–Z" : "Z–A"}</span>
    </button>
    <div class="filter-scroll">
    {#if formats.length > 0}
      <div class="filter-group" role="group" aria-label="Filter by format">
        <button
          class="chip"
          aria-pressed={selectedFormats.length === 0}
          onclick={() => (selectedFormats = [])}
        >
          All
        </button>
        {#each formats as fmt (fmt)}
          <button
            class="chip"
            aria-pressed={selectedFormats.includes(fmt)}
            onclick={() => (selectedFormats = toggle(selectedFormats, fmt))}
          >
            {fmt.toUpperCase()}
          </button>
        {/each}
      </div>
    {/if}
    {#if tags.length > 0}
      <div class="filter-group" role="group" aria-label="Filter by tag">
        {#each tags as tag (tag)}
          <button
            class="chip"
            aria-pressed={selectedTags.includes(tag)}
            onclick={() => (selectedTags = toggle(selectedTags, tag))}
          >
            {tag}
          </button>
        {/each}
      </div>
    {/if}
    {#if series.length > 0}
      <div class="filter-group" role="group" aria-label="Filter by series">
        {#each series as item (item)}
          <button
            class="chip"
            aria-pressed={selectedSeries.includes(item)}
            onclick={() => (selectedSeries = toggle(selectedSeries, item))}
          >
            {item}
          </button>
        {/each}
      </div>
    {/if}
    {#if selectedFormats.length > 0 || selectedTags.length > 0 || selectedSeries.length > 0}
      <button
        class="ghost"
        onclick={() => {
          selectedFormats = [];
          selectedTags = [];
          selectedSeries = [];
        }}>Clear filters</button
      >
    {/if}
    </div>
    <span class="spacer"></span>
    <span class="result-count" data-testid="result-count">
      {totalVisible} book{totalVisible === 1 ? "" : "s"}
    </span>
    <button class="ghost select-toggle" onclick={onselectall}>
      <span class="btn-icon-label"><Icon name="check" size={14} /> {allSelected ? "Clear selection" : "Select all"}</span>
    </button>
  {/if}
</div>
