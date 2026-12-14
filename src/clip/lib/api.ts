import { useEffect, useState } from "react";
import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import type {
  AppSettings,
  Clip,
  ClipQuery,
  Collection,
  PasteStackMode,
  PasteStackSnapshot,
} from "../types";

export const api = {
  listClips: (query: ClipQuery) => invoke<Clip[]>("clip_list_clips", { query }),
  getClip: (id: number) => invoke<Clip | null>("clip_get_clip", { id }),
  pasteClip: (id: number, plainTextOnly = false, textOverride?: string) =>
    invoke<void>("clip_paste_clip", {
      id,
      plainTextOnly,
      textOverride: textOverride ?? null,
    }),
  copyOnly: (id: number, plainTextOnly = false, textOverride?: string) =>
    invoke<void>("clip_copy_only", {
      id,
      plainTextOnly,
      textOverride: textOverride ?? null,
    }),
  deleteClip: (id: number) => invoke<void>("clip_delete_clip", { id }),
  togglePin: (id: number) => invoke<Clip | null>("clip_toggle_pin", { id }),
  assignCollection: (id: number, collectionId: number | null) =>
    invoke<Clip | null>("clip_assign_collection", { id, collectionId }),
  clearHistory: () => invoke<number>("clip_clear_history"),
  getSourceApps: () => invoke<string[]>("clip_get_source_apps"),
  saveImageAs: (id: number, destPath: string) =>
    invoke<void>("clip_save_image_as", { id, destPath }),
  runOcrOnClip: (id: number) => invoke<Clip | null>("clip_run_ocr_on_clip", { id }),

  listCollections: () => invoke<Collection[]>("clip_list_collections"),
  createCollection: (name: string, color: string) =>
    invoke<Collection>("clip_create_collection", { name, color }),
  renameCollection: (id: number, name: string, color: string) =>
    invoke<Collection>("clip_rename_collection", { id, name, color }),
  deleteCollection: (id: number) => invoke<void>("clip_delete_collection", { id }),

  getPasteStack: () => invoke<PasteStackSnapshot>("clip_get_paste_stack"),
  setPasteStackEnabled: (enabled: boolean) =>
    invoke<PasteStackSnapshot>("clip_set_paste_stack_enabled", { enabled }),
  setPasteStackMode: (mode: PasteStackMode) =>
    invoke<PasteStackSnapshot>("clip_set_paste_stack_mode", { mode }),
  pushToPasteStack: (clipId: number) =>
    invoke<PasteStackSnapshot>("clip_push_to_paste_stack", { clipId }),
  removeFromPasteStack: (clipId: number) =>
    invoke<PasteStackSnapshot>("clip_remove_from_paste_stack", { clipId }),
  clearPasteStack: () => invoke<PasteStackSnapshot>("clip_clear_paste_stack"),
  pasteNextFromStack: () => invoke<PasteStackSnapshot>("clip_paste_next_from_stack"),

  getSettings: () => invoke<AppSettings>("clip_get_settings"),
  updateSettings: (settings: AppSettings) =>
    invoke<AppSettings>("clip_update_settings", { settings }),
  setCapturePaused: (paused: boolean) =>
    invoke<boolean>("clip_set_capture_paused", { paused }),
  getCapturePaused: () => invoke<boolean>("clip_get_capture_paused"),
  getWindowPinned: undefined,
  setWindowPinned: (pinned: boolean) =>
    invoke<boolean>("clip_set_window_pinned", { pinned }),
  hideWindow: () => invoke<void>("clip_hide_window"),
  getSyncStatus: () =>
    invoke<{
      enabled: boolean;
      connectedClients: number;
      lanIp: string | null;
      port: number;
      pcName: string;
    }>("clip_sync_get_status"),
  setSyncEnabled: (enabled: boolean) =>
    invoke<{
      enabled: boolean;
      connectedClients: number;
      lanIp: string | null;
      port: number;
      pcName: string;
    }>("clip_sync_set_enabled", { enabled }),
};

export function toAssetUrl(path: string | null): string | null {
  if (!path) return null;
  try {
    return convertFileSrc(path);
  } catch {
    return path;
  }
}

const clipImageCache = new Map<string, string>();
const clipImageInFlight = new Map<string, Promise<string | null>>();

export function loadClipImageUrl(
  clipId: number,
  thumb = false
): Promise<string | null> {
  const key = `${clipId}:${thumb ? "t" : "f"}`;
  const cached = clipImageCache.get(key);
  if (cached) return Promise.resolve(cached);

  const existing = clipImageInFlight.get(key);
  if (existing) return existing;

  const promise = invoke<ArrayBuffer>("clip_get_image_bytes", {
    id: clipId,
    thumb,
  })
    .then((buf) => {
      const blob = new Blob([buf], { type: "image/png" });
      const url = URL.createObjectURL(blob);
      clipImageCache.set(key, url);
      return url;
    })
    .catch(() => null)
    .finally(() => {
      clipImageInFlight.delete(key);
    });

  clipImageInFlight.set(key, promise);
  return promise;
}

export function useClipImageUrl(
  clipId: number | null,
  thumb = false
): string | null {
  const key = clipId != null ? `${clipId}:${thumb ? "t" : "f"}` : null;
  const [url, setUrl] = useState<string | null>(() =>
    key ? clipImageCache.get(key) ?? null : null
  );

  useEffect(() => {
    if (clipId == null || !key) {
      setUrl(null);
      return;
    }
    const cached = clipImageCache.get(key);
    if (cached) {
      setUrl(cached);
      return;
    }
    let cancelled = false;
    loadClipImageUrl(clipId, thumb).then((resolved) => {
      if (!cancelled) setUrl(resolved);
    });
    return () => {
      cancelled = true;
    };
  }, [clipId, thumb, key]);

  return url;
}

export function formatRelativeTime(tsMs: number): string {
  const diffSec = Math.max(0, Math.floor((Date.now() - tsMs) / 1000));
  if (diffSec < 10) return "just now";
  if (diffSec < 60) return `${diffSec}s ago`;
  const diffMin = Math.floor(diffSec / 60);
  if (diffMin < 60) return `${diffMin}m ago`;
  const diffHr = Math.floor(diffMin / 60);
  if (diffHr < 24) return `${diffHr}h ago`;
  const diffDay = Math.floor(diffHr / 24);
  if (diffDay < 7) return `${diffDay}d ago`;
  return new Date(tsMs).toLocaleDateString();
}

export function formatBytes(bytes: number | null): string {
  if (!bytes || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}
