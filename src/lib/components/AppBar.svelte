<script lang="ts">
  import Icon from "./Icon.svelte";
  import SearchBar from "./SearchBar.svelte";

  let {
    query = $bindable(""),
    showActions = false,
    showAdd = true,
    busy = false,
    activityCount = 0,
    activityRunning = false,
    onaddfiles,
    onaddfolder,
    oncalibre,
    onduplicates,
    onsettings,
    ontrash,
    onactivity,
    searchbar = $bindable(),
  }: {
    query?: string;
    showActions?: boolean;
    showAdd?: boolean;
    busy?: boolean;
    activityCount?: number;
    activityRunning?: boolean;
    onaddfiles: () => void;
    onaddfolder: () => void;
    oncalibre: () => void;
    onduplicates: () => void;
    onsettings: () => void;
    ontrash: () => void;
    onactivity: () => void;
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
        class="icon-btn activity-button {activityRunning ? 'is-running' : ''}"
        aria-label={activityCount > 0 ? `Activity, ${activityCount} background job${activityCount === 1 ? "" : "s"}` : "Activity"}
        title="Activity: imports, watch folder and auto-fetch jobs"
        aria-expanded={false}
        onclick={onactivity}
      >
        <span class="icon-wrap">
          <Icon name={activityRunning ? "spinner" : "activity"} size={18} />
          {#if activityRunning}<span class="spin-ring" aria-hidden="true"></span>{/if}
        </span>
        {#if activityCount > 0}
          <span class="activity-badge" aria-hidden="true">{activityCount}</span>
        {/if}
      </button>
      {#if showAdd}
        <button
          class="primary"
          aria-haspopup="menu"
          aria-expanded={addOpen}
          disabled={busy}
          onclick={(e) => {
            e.stopPropagation();
            addOpen = !addOpen;
            moreOpen = false;
          }}
        >
          <span class="btn-icon-label">
            <Icon name={busy ? "spinner" : "plus"} size={16} />
            {busy ? "Working…" : "Add books"}
            {#if !busy}<Icon name="chevron" size={14} />{/if}
          </span>
        </button>
      {/if}
      <button
        class="icon-btn"
        aria-label="More actions"
        title="More actions"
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
          <button role="menuitem" disabled={busy} onclick={() => pick(onaddfiles)}>
            <Icon name="folder" size={15} /> Files…
          </button>
          <button role="menuitem" disabled={busy} onclick={() => pick(onaddfolder)}>
            <Icon name="folder" size={15} /> Folder…
          </button>
          <button role="menuitem" disabled={busy} onclick={() => pick(oncalibre)}>
            <Icon name="download" size={15} /> From Calibre…
          </button>
        </div>
      {/if}
      {#if moreOpen}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="menu" role="menu" onclick={(e) => e.stopPropagation()}>
          <button role="menuitem" onclick={() => pick(ontrash)}>
            <Icon name="trash" size={15} /> Trash…
          </button>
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
