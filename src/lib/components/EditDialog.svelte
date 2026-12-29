<script lang="ts">
  import type { Book, MetaPatch } from "../filter";

  let {
    book,
    onsaved,
    onclose,
  }: {
    book: Book;
    onsaved: (patch: MetaPatch) => Promise<void> | void;
    onclose: () => void;
  } = $props();

  let title = $state(book.meta.title);
  let author = $state(book.meta.author);
  let series = $state(book.meta.series ?? "");
  let tag = $state(book.meta.tag ?? "");
  let error = $state<string | null>(null);
  let saving = $state(false);

  async function save() {
    error = null;
    saving = true;
    try {
      await onsaved({
        title: title.trim(),
        author: author.trim(),
        series: series.trim() === "" ? null : series.trim(),
        tag: tag.trim() === "" ? null : tag.trim(),
      });
    } catch (e) {
      error = String(e);
    } finally {
      saving = false;
    }
  }
</script>

<div class="overlay" role="dialog" aria-label="Edit metadata">
  <div class="sheet">
    <h2>Edit metadata</h2>
    <label>Title <input bind:value={title} /></label>
    <label>Author <input bind:value={author} /></label>
    <label>Series <input bind:value={series} /></label>
    <label>Tag <input bind:value={tag} /></label>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="actions">
      <button onclick={onclose}>Cancel</button>
      <button class="primary" disabled={saving} onclick={save}>Save</button>
    </div>
  </div>
</div>
