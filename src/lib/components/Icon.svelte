<script lang="ts">
  import { ICONS, type IconName } from "../icons";

  let { name, size = 18 }: { name: IconName; size?: number } = $props();
  const Component = $derived(ICONS[name]);
</script>

<span class="icon" aria-hidden="true">
  <Component size={size} strokeWidth={1.8} />
</span>
