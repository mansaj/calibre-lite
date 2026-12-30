<script lang="ts">
  import { searchTips } from "../search";
  import Dialog from "./Dialog.svelte";

  let { onclose }: { onclose: () => void } = $props();
  const shortcuts: [string, string][] = [
    ["/", "Focus search"],
    ["Esc", "Close dialog, then clear selection"],
    ["⌘/Ctrl+A", "Select all visible books"],
    ["⌘/Ctrl+E", "Edit metadata of the selected book"],
    ["⌘/Ctrl+O", "Add books"],
    ["?", "Show this shortcut list"],
  ];
</script>

<Dialog title="Keyboard shortcuts" size="sm" onclose={onclose}>
  <dl class="shortcut-list">
    {#each shortcuts as [keys, description]}
      <dt><kbd>{keys}</kbd></dt>
      <dd>{description}</dd>
    {/each}
  </dl>
  <h3 class="form-section-title">Search tips</h3>
  <dl class="shortcut-list">
    {#each searchTips() as tip}
      <dt><kbd>{tip.example}</kbd></dt>
      <dd>{tip.note}</dd>
    {/each}
  </dl>
</Dialog>
