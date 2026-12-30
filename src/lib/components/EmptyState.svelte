<script lang="ts">
  import Icon from "./Icon.svelte";

  let {
    onImport,
    onImportFolder,
  }: { onImport: () => void; onImportFolder?: () => void } = $props();
</script>

<section class="empty-state" data-testid="empty-state">
  <h2>Your library is empty</h2>
  <p>Add EPUB, PDF, DOCX or TXT files — or drop them straight onto this window.</p>
  <div class="actions center">
    <button class="primary" onclick={onImport}><span class="btn-icon-label"><Icon name="plus" size={15} /> Import books</span></button>
    {#if onImportFolder}<button onclick={onImportFolder}><span class="btn-icon-label"><Icon name="folder" size={15} /> Import folder</span></button>{/if}
  </div>
  <p class="hint">Tip: press <kbd>/</kbd> to search, <kbd>?</kbd> for all shortcuts.</p>
</section>
