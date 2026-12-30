<script lang="ts">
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

<div class="overlay" role="dialog" aria-label="Remove books">
  <div class="sheet">
    <h2>Remove {count} book{count === 1 ? "" : "s"}?</h2>
    <p class="hint">
      Their files move to <code>.calibre-lite/trash</code> inside your library folder and can
      still be recovered by hand.
    </p>
    <div class="actions">
      <button onclick={oncancel}>Cancel</button>
      <button class="primary danger" onclick={onconfirm}>Remove</button>
    </div>
  </div>
</div>
