<script lang="ts">
  import type { MetaPatch } from "../filter";

  let {
    count,
    onsave,
    onclose,
  }: {
    count: number;
    onsave: (patch: MetaPatch) => Promise<void> | void;
    onclose: () => void;
  } = $props();

  type Mode = "keep" | "set" | "clear";
  let seriesMode = $state<Mode>("keep");
  let seriesValue = $state("");
  let tagMode = $state<Mode>("keep");
  let tagValue = $state("");
  let error = $state<string | null>(null);
  let saving = $state(false);

  const dirty = $derived(seriesMode !== "keep" || tagMode !== "keep");

  function field(mode: Mode, value: string): string | null | undefined {
    if (mode === "keep") {
      return undefined;
    }
    if (mode === "clear") {
      return null;
    }
    const trimmed = value.trim();
    return trimmed === "" ? null : trimmed;
  }

  async function save() {
    if (!dirty) {
      return;
    }
    error = null;
    const patch: MetaPatch = {};
    if (seriesMode !== "keep") {
      patch.series = field(seriesMode, seriesValue) ?? null;
    }
    if (tagMode !== "keep") {
      patch.tag = field(tagMode, tagValue) ?? null;
    }
    saving = true;
    try {
      await onsave(patch);
    } catch (e) {
      error = String(e);
    } finally {
      saving = false;
    }
  }
</script>

<div class="overlay" role="dialog" aria-label="Edit selected books">
  <div class="sheet">
    <h2>Edit {count} book{count === 1 ? "" : "s"}</h2>
    <p class="hint">Title and author are edited one book at a time.</p>
    <label>
      Series
      <select bind:value={seriesMode} aria-label="Series action">
        <option value="keep">Keep</option>
        <option value="set">Set to…</option>
        <option value="clear">Clear</option>
      </select>
    </label>
    {#if seriesMode === "set"}
      <label>New series <input bind:value={seriesValue} /></label>
    {/if}
    <label>
      Tag
      <select bind:value={tagMode} aria-label="Tag action">
        <option value="keep">Keep</option>
        <option value="set">Set to…</option>
        <option value="clear">Clear</option>
      </select>
    </label>
    {#if tagMode === "set"}
      <label>New tag <input bind:value={tagValue} /></label>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="actions">
      <button onclick={onclose}>Cancel</button>
      <button class="primary" disabled={!dirty || saving} onclick={save}>Save</button>
    </div>
  </div>
</div>
