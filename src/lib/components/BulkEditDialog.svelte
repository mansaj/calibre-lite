<script lang="ts">
  import type { MetaPatch } from "../filter";
  import Dialog from "./Dialog.svelte";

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
      const value = field(tagMode, tagValue) ?? null;
      patch.tags = value === null ? [] : [value];
    }
    saving = true;
    try {
      await onsave(patch);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }
</script>

<Dialog title={`Edit ${count} book${count === 1 ? "" : "s"}`} onclose={onclose}>
  <p class="hint">Title and author are edited one book at a time.</p>
  <label class="field">
    <span class="field-label">Series</span>
    <select bind:value={seriesMode} aria-label="Series action">
      <option value="keep">Keep</option>
      <option value="set">Set to…</option>
      <option value="clear">Clear</option>
    </select>
  </label>
  {#if seriesMode === "set"}
    <label class="field"><span class="field-label">New series</span><input bind:value={seriesValue} aria-label="New series" /></label>
  {/if}
  <label class="field">
    <span class="field-label">Tags</span>
    <select bind:value={tagMode} aria-label="Tag action">
      <option value="keep">Keep</option>
      <option value="set">Set to…</option>
      <option value="clear">Clear</option>
    </select>
  </label>
  {#if tagMode === "set"}
    <label class="field"><span class="field-label">New tag</span><input bind:value={tagValue} aria-label="New tag" /></label>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#snippet footer()}
    <button onclick={onclose}>Cancel</button>
    <button class="primary" disabled={!dirty || saving} onclick={save}>Save</button>
  {/snippet}
</Dialog>
