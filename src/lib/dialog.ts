// Native file/folder pickers, isolated so tests can mock this module.
import { open } from "@tauri-apps/plugin-dialog";

export async function pickDirectory(title?: string): Promise<string | null> {
  const result = await open({ directory: true, multiple: false, title });
  return typeof result === "string" ? result : null;
}

export async function pickFiles(): Promise<string[]> {
  const result = await open({ multiple: true, filters: [{ name: "Books", extensions: ["epub", "pdf", "docx", "txt", "mobi", "azw3"] }] });
  if (Array.isArray(result)) {
    return result;
  }
  return typeof result === "string" ? [result] : [];
}

export async function pickImageFile(): Promise<string | null> {
  const result = await open({
    multiple: false,
    filters: [{ name: "Images", extensions: ["jpg", "jpeg", "png", "webp", "gif"] }],
  });
  return typeof result === "string" ? result : null;
}
