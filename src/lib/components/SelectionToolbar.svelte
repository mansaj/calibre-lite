<script lang="ts">
  let {
    selectedCount,
    onselectall,
    onedit,
    onremove,
    onclear,
  }: {
    selectedCount: number;
    onselectall: () => void;
    onedit: () => void;
    onremove: () => void;
    onclear: () => void;
  } = $props();
</script>

<div class="selection-toolbar" data-testid="selection-toolbar">
  <button onclick={onselectall}>Select all</button>
  {#if selectedCount > 0}
    <span class="count" data-testid="selected-count">{selectedCount} selected</span>
    <button onclick={onedit}>Edit</button>
    <button onclick={onremove}>Remove</button>
    <button onclick={onclear}>Clear</button>
  {/if}
</div>
