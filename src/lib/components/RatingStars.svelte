<script lang="ts">
  import Icon from "./Icon.svelte";

  let {
    value = null,
    onchange,
    disabled = false,
  }: {
    value?: number | null;
    onchange: (value: number | null) => void;
    disabled?: boolean;
  } = $props();

  const stars = [1, 2, 3, 4, 5];
</script>

<div class="rating-stars" role="group" aria-label="Star rating">
  {#each stars as star (star)}
    <button
      type="button"
      class="star-btn"
      class:filled={(value ?? 0) >= star}
      aria-label={`Set rating to ${star} star${star === 1 ? "" : "s"}`}
      aria-pressed={(value ?? 0) >= star}
      {disabled}
      onclick={() => onchange(star)}
    >
      <Icon name="star" size={16} />
    </button>
  {/each}
</div>
