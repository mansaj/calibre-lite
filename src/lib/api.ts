// Thin wrappers over Tauri commands. Tests mock this module.
import { invoke } from "@tauri-apps/api/core";
import type {
  Book,
  Candidate,
  KindleSettings,
  KindleSettingsView,
  MetaPatch,
} from "./filter";

export const getLibraryPath = () => invoke<string | null>("library_path");
export const setLibrary = (path: string) =>
  invoke<Book[]>("set_library", { path });
export const listBooks = () => invoke<Book[]>("list_books");
export const importFiles = (paths: string[]) =>
  invoke<Book[]>("import_files", { paths });
export const importFolder = (path: string) =>
  invoke<Book[]>("import_folder", { path });
export const rebuildIndex = () => invoke<Book[]>("rebuild_index");
export const openBook = (id: string) => invoke<string>("open_book", { id });
export const updateBook = (id: string, patch: MetaPatch) =>
  invoke<Book>("update_book", { id, patch });
export const deleteBooks = (ids: string[]) =>
  invoke<Book[]>("delete_books", { ids });
export const updateBooks = (ids: string[], patch: MetaPatch) =>
  invoke<Book[]>("update_books", { ids, patch });
export const fetchMetadata = (id: string) =>
  invoke<Candidate[]>("fetch_metadata", { id });
export const coverDataUrl = (id: string) =>
  invoke<string | null>("cover_data_url", { id });
export const getKindleSettings = () =>
  invoke<KindleSettingsView>("get_kindle_settings");
export const saveKindleSettings = (
  settings: KindleSettings,
  password: string | null,
) => invoke<void>("save_kindle_settings", { settings, password });
export const testSmtp = (settings: KindleSettings, password: string | null) =>
  invoke<void>("test_smtp", { settings, password });
export const sendToKindle = (bookId: string, ext: string) =>
  invoke<void>("send_to_kindle", { bookId, ext });
