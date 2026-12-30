<script lang="ts">
  import { clearFinishedJobs, jobs } from "../activity.svelte";
  import Icon from "./Icon.svelte";

  let { onclose }: { onclose: () => void } = $props();

  const running = $derived(jobs.filter((j) => j.status === "running"));
  const finished = $derived(jobs.some((j) => j.status !== "running"));

  function statusLabel(status: string): string {
    if (status === "running") {
      return "Running";
    }
    if (status === "error") {
      return "Needs attention";
    }
    return "Finished";
  }
</script>

<aside class="activity-panel" role="region" aria-label="Background activity" data-testid="activity-panel">
  <header class="activity-head">
    <h2>Activity</h2>
    <button class="icon-btn" aria-label="Close activity" onclick={onclose}>
      <Icon name="close" size={16} />
    </button>
  </header>
  <p class="hint" aria-live="polite">
    {running.length > 0
      ? `${running.length} job${running.length === 1 ? "" : "s"} running`
      : "No jobs running"}
  </p>
  {#if jobs.length === 0}
    <p class="hint activity-empty">
      Background work — imports, auto-fetch and the watch folder — appears here with its progress
      and errors.
    </p>
  {/if}
  <ul class="activity-list">
    {#each jobs as job (job.id)}
      <li class="activity-job activity-{job.status}" data-testid="activity-job">
        <div class="activity-title">
          <span class="activity-icon activity-icon-{job.status}">
            <Icon
              name={job.status === "running" ? "spinner" : job.status === "error" ? "alert" : "check"}
              size={15}
            />
          </span>
          <strong>{job.title}</strong>
          <span class="activity-state">{statusLabel(job.status)}</span>
        </div>
        {#if job.total != null && job.total > 0}
          <div
            class="progress"
            role="progressbar"
            aria-label={`${job.title} progress`}
            aria-valuemin="0"
            aria-valuemax={job.total}
            aria-valuenow={job.done}
          >
            <div class="progress-bar" style={`width: ${Math.round((job.done / job.total) * 100)}%`}></div>
          </div>
          <p class="hint">{job.done} of {job.total}</p>
        {:else if job.status === "running"}
          <div class="progress indeterminate" role="progressbar" aria-label={`${job.title} in progress`}>
            <div class="progress-bar"></div>
          </div>
        {/if}
        {#if job.detail}
          <p class="activity-detail">{job.detail}</p>
        {/if}
        {#if job.errors.length > 0}
          <ul class="activity-errors">
            {#each job.errors as err (err)}
              <li>{err}</li>
            {/each}
          </ul>
        {/if}
      </li>
    {/each}
  </ul>
  {#if finished}
    <div class="activity-foot">
      <button class="ghost" onclick={clearFinishedJobs}>Clear finished</button>
    </div>
  {/if}
</aside>
