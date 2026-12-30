<script lang="ts">
  import { onMount, tick, type Snippet } from "svelte";
  import Icon from "./Icon.svelte";

  let {
    title,
    onclose,
    size = "md",
    dismissible = true,
    fixedBody = false,
    children,
    footer,
  }: {
    title: string;
    onclose: () => void;
    size?: "sm" | "md" | "lg" | "xl";
    dismissible?: boolean;
    fixedBody?: boolean;
    children?: Snippet;
    footer?: Snippet;
  } = $props();

  let sheet: HTMLDivElement | undefined = $state();
  let opener: HTMLElement | null = null;

  function focusables(): HTMLElement[] {
    if (!sheet) {
      return [];
    }
    return Array.from(
      sheet.querySelectorAll<HTMLElement>(
        'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
      ),
    ).filter((el) => !el.hasAttribute("hidden"));
  }

  onMount(() => {
    opener = document.activeElement as HTMLElement | null;
    void tick().then(() => {
      const target =
        sheet?.querySelector<HTMLElement>("[data-autofocus]") ?? focusables()[0] ?? sheet;
      target?.focus?.();
    });
    return () => {
      opener?.focus?.();
    };
  });

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.stopPropagation();
      if (dismissible) {
        onclose();
      }
      return;
    }
    if (event.key !== "Tab") {
      return;
    }
    const items = focusables();
    if (items.length === 0) {
      event.preventDefault();
      return;
    }
    const first = items[0];
    const last = items[items.length - 1];
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="overlay"
  onmousedown={(e) => {
    if (e.target === e.currentTarget && dismissible) {
      onclose();
    }
  }}
>
  <div
    class="sheet size-{size}"
    role="dialog"
    aria-modal="true"
    aria-label={title}
    tabindex="-1"
    bind:this={sheet}
    onkeydown={onKeydown}
  >
    <header class="dialog-head">
      <h2>{title}</h2>
      {#if dismissible}
        <button class="icon-btn" aria-label="Close" onclick={onclose}>
          <Icon name="close" size={16} />
        </button>
      {/if}
    </header>
    <div class="dialog-body" class:fixed-body={fixedBody}>
      {@render children?.()}
    </div>
    {#if footer}
      <footer class="dialog-foot">
        {@render footer()}
      </footer>
    {/if}
  </div>
</div>
