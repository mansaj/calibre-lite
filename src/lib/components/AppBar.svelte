<script lang="ts">
  import Icon from "./Icon.svelte";
  import SearchBar from "./SearchBar.svelte";

  let {
    query = $bindable(""),
    showActions = false,
    onaddfiles,
    onaddfolder,
    oncalibre,
    onduplicates,
    onsettings,
    searchbar = $bindable(),
  }: {
    query?: string;
    showActions?: boolean;
    onaddfiles: () => void;
    onaddfolder: () => void;
    oncalibre: () => void;
    onduplicates: () => void;
    onsettings: () => void;
    searchbar?: SearchBar | undefined;
  } = $props();

  let addOpen = $state(false);
  let moreOpen = $state(false);

  function pick(action: () => void) {
    addOpen = false;
    moreOpen = false;
    action();
  }
</script>

<header class="appbar">
  <span class="wordmark"><Icon name="library" size={20} /> Calibre Lite</span>
  {#if showActions}
    <SearchBar bind:query bind:this={searchbar} />
    <div class="appbar-actions">
      <button
        class="primary"
        aria-haspopup="menu"
        aria-expanded={addOpen}
        onclick={(e) => {
          e.stopPropagation();
          addOpen = !addOpen;
          moreOpen = false;
        }}
      >
        <span class="btn-icon-label"><Icon name="plus" size={16} /> Add books <Icon name="chevron" size={14} /></span>
      </button>
      <button
        class="icon-btn"
        aria-label="More actions"
        aria-haspopup="menu"
        aria-expanded={moreOpen}
        onclick={(e) => {
          e.stopPropagation();
          moreOpen = !moreOpen;
          addOpen = false;
        }}
      >
        <Icon name="settings" size={18} />
      </button>
      {#if addOpen}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="menu" role="menu" onclick={(e) => e.stopPropagation()}>
          <button role="menuitem" onclick={() => pick(onaddfiles)}>
            <Icon name="folder" size={15} /> Files…
          </button>
          <button role="menuitem" onclick={() => pick(onaddfolder)}>
            <Icon name="folder" size={15} /> Folder…
          </button>
          <button role="menuitem" onclick={() => pick(oncalibre)}>
            <Icon name="download" size={15} /> From Calibre…
          </button>
        </div>
      {/if}
      {#if moreOpen}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="menu" role="menu" onclick={(e) => e.stopPropagation()}>
          <button role="menuitem" onclick={() => pick(onduplicates)}>
            <Icon name="search" size={15} /> Find duplicates
          </button>
          <button role="menuitem" onclick={() => pick(onsettings)}>
            <Icon name="settings" size={15} /> Settings
          </button>
        </div>
      {/if}
    </div>
  {/if}
</header>
