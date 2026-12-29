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
export const openBook = (id: string) => invoke<string>("open_book", { id });
export const updateBook = (id: string, patch: MetaPatch) =>
  invoke<Book>("update_book", { id, patch });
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
export const testSmtp = () => invoke<void>("test_smtp");
export const sendToKindle = (bookId: string, ext: string) =>
  invoke<void>("send_to_kindle", { bookId, ext });
