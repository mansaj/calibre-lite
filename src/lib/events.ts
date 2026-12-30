// Tauri window events, isolated so tests can mock drag-and-drop.
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

type DropPayload = { paths?: string[] };

// Subscribe to files dropped onto the window; returns an unsubscribe function.
export async function onFileDrop(
  callback: (paths: string[]) => void,
): Promise<UnlistenFn> {
  try {
    return await listen<DropPayload>("tauri://drag-drop", (event) => {
      const paths = event.payload?.paths ?? [];
      if (paths.length > 0) {
        callback(paths);
      }
    });
  } catch {
    // No Tauri event bridge (for example a plain browser preview): ignore.
    return () => {};
  }
}

// Subscribe to library changes pushed by the watch-folder poller.
export async function onLibraryChanged(
  callback: (books: unknown) => void,
): Promise<UnlistenFn> {
  try {
    return await listen<unknown>("library-changed", (event) => {
      callback(event.payload);
    });
  } catch {
    return () => {};
  }
}

// Subscribe to watch-folder errors pushed by the poller.
export async function onWatchError(
  callback: (message: string) => void,
): Promise<UnlistenFn> {
  try {
    return await listen<string>("watch-error", (event) => {
      callback(String(event.payload ?? ""));
    });
  } catch {
    return () => {};
  }
}
