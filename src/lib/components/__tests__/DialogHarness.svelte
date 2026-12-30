<script lang="ts">
  import Dialog from "../Dialog.svelte";

  let { onclose = () => {}, dismissible = true }: { onclose?: () => void; dismissible?: boolean } = $props();
  let open = $state(true);

  function close() {
    open = false;
    onclose();
  }
</script>

<button>Opener</button>
{#if open}
  <Dialog title="Test dialog" onclose={close} {dismissible}>
    <button data-autofocus>First</button>
    <button>Last</button>
  </Dialog>
{/if}
