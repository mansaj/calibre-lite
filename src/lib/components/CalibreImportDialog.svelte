<script lang="ts">
  import { pickDirectory } from "../dialog";
  import Dialog from "./Dialog.svelte";

  let {
    source,
    defaultDestination,
    onimport,
    onclose,
  }: {
    source: string;
    defaultDestination: string;
    onimport: (source: string, destination: string) => Promise<void>;
    onclose: () => void;
  } = $props();

  let destination = $state(defaultDestination);
  let error = $state<string | null>(null);
  let busy = $state(false);

  const ready = $derived(destination.trim() !== "" && !busy);

  async function chooseFolder() {
    error = null;
    const dir = await pickDirectory("Choose where to create the Calibre Lite library");
    if (dir) {
      destination = dir;
    }
  }

  async function run() {
    error = null;
    busy = true;
    try {
      await onimport(source, destination.trim());
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog title="Import from Calibre" onclose={onclose}>
  <dl class="ci-paths">
    <dt>Calibre library</dt>
    <dd data-testid="calibre-source">{source}</dd>
    <dt>New library folder</dt>
    <dd>
      <input
        class="ci-dest"
        bind:value={destination}
        aria-label="New library folder"
        placeholder="/path/to/new library"
      />
      <button onclick={chooseFolder}>Choose another folder…</button>
    </dd>
  </dl>
  <p class="hint">
    Books, covers, series and tags are copied out of your calibre library into a new Calibre Lite
    library; your calibre folder is left untouched.
  </p>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#snippet footer()}
    <button onclick={onclose}>Cancel</button>
    <button class="primary" disabled={!ready} onclick={run}>
      {busy ? "Importing…" : "Import"}
    </button>
  {/snippet}
</Dialog>
