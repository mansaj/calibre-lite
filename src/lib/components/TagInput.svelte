<script lang="ts">
  import Icon from "./Icon.svelte";

  let {
    tags = $bindable<string[]>([]),
    label = "Tags",
    showLabel = true,
  }: { tags?: string[]; label?: string; showLabel?: boolean } = $props();

  let draft = $state("");

  function commit() {
    const value = draft.trim();
    if (value !== "") {
      for (const part of value.split(",")) {
        const tag = part.trim();
        if (tag !== "" && !tags.some((t) => t.toLowerCase() === tag.toLowerCase())) {
          tags.push(tag);
        }
      }
    }
    draft = "";
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Enter" || event.key === ",") {
      event.preventDefault();
      commit();
    } else if (event.key === "Backspace" && draft === "" && tags.length > 0) {
      tags.pop();
    }
  }

  function remove(tag: string) {
    const index = tags.indexOf(tag);
    if (index >= 0) {
      tags.splice(index, 1);
    }
  }
</script>

<label class="field">
  {#if showLabel}<span class="field-label">{label}</span>{/if}
  <span class="tags-input">
    {#each tags as tag (tag)}
      <span class="tag">
        {tag}
        <button type="button" aria-label={`Remove tag ${tag}`} onclick={() => remove(tag)}>
          <Icon name="close" size={12} />
        </button>
      </span>
    {/each}
    <input
      type="text"
      aria-label={`Add ${label.toLowerCase()}`}
      placeholder={tags.length === 0 ? "Add a tag and press Enter" : ""}
      bind:value={draft}
      onkeydown={onKeydown}
      onblur={commit}
    />
  </span>
</label>
