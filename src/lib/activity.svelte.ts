// Background-job store shown in the Activity panel.
export type ActivityKind = "import" | "auto-fetch" | "watch" | "metadata";
export type ActivityStatus = "running" | "done" | "error";

export interface ActivityJob {
  id: number;
  kind: ActivityKind;
  title: string;
  detail: string;
  status: ActivityStatus;
  done: number;
  total: number | null;
  errors: string[];
  startedAt: number;
  finishedAt: number | null;
}

let nextId = 1;
export const jobs = $state<ActivityJob[]>([]);

export function startJob(
  kind: ActivityKind,
  title: string,
  detail = "",
  total: number | null = null,
): number {
  const id = nextId++;
  jobs.unshift({
    id,
    kind,
    title,
    detail,
    status: "running",
    done: 0,
    total,
    errors: [],
    startedAt: Date.now(),
    finishedAt: null,
  });
  return id;
}

export function updateJob(
  id: number,
  patch: Partial<Pick<ActivityJob, "title" | "detail" | "done" | "total" | "status" | "errors">>,
) {
  const job = jobs.find((j) => j.id === id);
  if (job) {
    Object.assign(job, patch);
  }
}

export function addJobError(id: number, message: string) {
  const job = jobs.find((j) => j.id === id);
  if (job && !job.errors.includes(message)) {
    job.errors.push(message);
  }
}

export function finishJob(id: number, detail?: string, status: ActivityStatus = "done") {
  const job = jobs.find((j) => j.id === id);
  if (!job) {
    return;
  }
  if (detail !== undefined) {
    job.detail = detail;
  }
  job.status = status;
  job.finishedAt = Date.now();
}

export function clearFinishedJobs() {
  const running = jobs.filter((j) => j.status === "running");
  jobs.splice(0, jobs.length, ...running);
}

export function resetActivity() {
  jobs.length = 0;
  nextId = 1;
}
