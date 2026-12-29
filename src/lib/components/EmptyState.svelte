<script lang="ts">
  let { onImport }: { onImport: () => void } = $props();
</script>

<section class="empty-state" data-testid="empty-state">
  <h2>Your library is empty</h2>
  <p>Drop EPUB, PDF, DOCX or TXT files here, or import them from a folder.</p>
  <button class="primary" onclick={onImport}>Import books</button>
</section>
