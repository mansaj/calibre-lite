<script lang="ts">
  import { dismissToast, toasts } from "../toast.svelte";
  import Icon from "./Icon.svelte";
</script>

<div class="toasts" aria-live="polite">
  {#each toasts as toast (toast.id)}
    <div class="toast toast-{toast.kind}" role={toast.kind === "error" ? "alert" : "status"}>
      <Icon name={toast.kind === "error" ? "alert" : "check"} size={16} />
      <span class="toast-text">{toast.message}</span>
      <button class="icon-btn toast-close" aria-label="Dismiss" onclick={() => dismissToast(toast.id)}>
        <Icon name="close" size={14} />
      </button>
    </div>
  {/each}
</div>
