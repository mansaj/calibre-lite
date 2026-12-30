// Thin wrappers over Tauri commands. Tests mock this module.
import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettingsView,
  ApplyOutcome,
  Book,
  CalibreOutcome,
  CoverFetchOutcome,
  FetchOutcome,
  MetadataSources,
  DuplicateGroup,
  ImportOutcome,
  KindleSettings,
  KindleSettingsView,
  MetaPatch,
  TrashEntry,
  UpdateInfo,
} from "./filter";

export const getLibraryPath = () => invoke<string | null>("library_path");
export const setLibrary = (path: string) =>
  invoke<Book[]>("set_library", { path });
export const listBooks = () => invoke<Book[]>("list_books");
export const importFiles = (paths: string[]) =>
  invoke<ImportOutcome>("import_files", { paths });
export const importFolder = (path: string) =>
  invoke<ImportOutcome>("import_folder", { path });
export const importCalibre = (calibreFolder: string, libraryPath: string) =>
  invoke<CalibreOutcome>("import_calibre", {
    calibreFolder,
    libraryPath,
  });
export const rebuildIndex = () => invoke<Book[]>("rebuild_index");
export const openBook = (id: string) => invoke<string>("open_book", { id });
export const updateBook = (id: string, patch: MetaPatch) =>
  invoke<Book>("update_book", { id, patch });
export const deleteBooks = (ids: string[]) =>
  invoke<Book[]>("delete_books", { ids });
export const updateBooks = (ids: string[], patch: MetaPatch) =>
  invoke<Book[]>("update_books", { ids, patch });
export const fetchMetadata = (id: string) =>
  invoke<FetchOutcome>("fetch_metadata", { id });
export const setMetadataSources = (sources: MetadataSources) =>
  invoke<void>("set_metadata_sources", { sources });
export const setGoogleApiKey = (key: string | null) =>
  invoke<void>("set_google_api_key", { key });
export const applyCoverUrl = (id: string, url: string) =>
  invoke<ApplyOutcome>("apply_cover_url", { id, url });
export const fetchCovers = (id: string) =>
  invoke<CoverFetchOutcome>("fetch_covers", { id });
export const applyCoverFile = (id: string, path: string) =>
  invoke<Book>("apply_cover_file", { id, path });
export const removeCover = (id: string) =>
  invoke<Book>("remove_cover", { id });
export const getSettings = () => invoke<AppSettingsView>("get_settings");
export const setAutoFetchMetadata = (enabled: boolean) =>
  invoke<void>("set_auto_fetch_metadata", { enabled });
export const setWatchFolder = (folder: string | null) =>
  invoke<Book[]>("set_watch_folder", { folder });
export const findDuplicates = () => invoke<DuplicateGroup[]>("find_duplicates");
export const mergeBooks = (keepId: string, mergeIds: string[]) =>
  invoke<Book>("merge_books", { keepId, mergeIds });
export const sendToKindleUsb = (id: string, ext: string) =>
  invoke<string>("send_to_kindle_usb", { id, ext });
export const convertToKindle = (id: string) =>
  invoke<Book>("convert_to_kindle", { id });
export const coverThumbUrl = (id: string) =>
  invoke<string | null>("cover_thumb_url", { id });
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
export const listTrash = () => invoke<TrashEntry[]>("list_trash");
export const restoreTrash = (entry: string) => invoke<Book[]>("restore_trash", { entry });
export const emptyTrash = () => invoke<number>("empty_trash");

export const appVersion = () => invoke<string>("app_version");
export const checkForUpdate = () => invoke<UpdateInfo>("check_for_update");
export const installUpdate = (assetUrl: string, assetName: string, assetDigest: string | null) =>
  invoke<string>("install_update", { assetUrl, assetName, assetDigest });
export const openUpdatePage = (url: string) => invoke<void>("open_update_page", { url });
