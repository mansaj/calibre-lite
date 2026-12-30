// Tiny toast store: success toasts auto-dismiss, errors stay until dismissed.
export type ToastKind = "success" | "error";

export interface Toast {
  id: number;
  kind: ToastKind;
  message: string;
}

let nextId = 1;

export const toasts = $state<Toast[]>([]);

export function pushToast(message: string, kind: ToastKind = "success") {
  const id = nextId++;
  toasts.push({ id, kind, message });
  if (kind === "success") {
    setTimeout(() => dismissToast(id), 4000);
  }
}

export function dismissToast(id: number) {
  const index = toasts.findIndex((t) => t.id === id);
  if (index >= 0) {
    toasts.splice(index, 1);
  }
}

export function clearToasts() {
  toasts.length = 0;
}
