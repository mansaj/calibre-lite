<script lang="ts">
  import Dialog from "./Dialog.svelte";

  let {
    count,
    onconfirm,
    oncancel,
  }: {
    count: number;
    onconfirm: () => void;
    oncancel: () => void;
  } = $props();
</script>

<Dialog title={`Remove ${count} book${count === 1 ? "" : "s"}?`} size="sm" onclose={oncancel}>
  <p class="hint">
    Their files move to <code>.calibre-lite/trash</code> inside your library folder and can still
    be recovered by hand.
  </p>
  {#snippet footer()}
    <button onclick={oncancel}>Cancel</button>
    <button class="danger" onclick={onconfirm}>Remove</button>
  {/snippet}
</Dialog>
