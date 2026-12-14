import { invoke } from "@tauri-apps/api/core";

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface WindowBounds {
  hwnd: number;
  title: string;
  rect: Rect;
}

export interface CaptureItem {
  id: string;
  created_at: string;
  width: number;
  height: number;
  file_path: string;
  thumb_path: string;
  source_rect: Rect | null;
  is_scrolling: boolean;
  auto_saved_path: string | null;
}

export interface AppSettings {
  hotkey_region: string;
  hotkey_scroll: string;
  hotkey_fullscreen: string;
  auto_copy: boolean;
  auto_save: boolean;
  auto_save_dir: string;
  toast_duration_secs: number;
  default_format: string;
  open_editor_immediately: boolean;
  launch_at_startup: boolean;
  theme: string;
}

export interface OverlaySessionPayload {
  virtual_rect: Rect;
  initial_mode: string;
  windows: WindowBounds[];
}

export interface ScrollStatusPayload {
  active: boolean;
  mode: "auto" | "manual" | "paused";
  frame_count: number;
  width: number;
  height: number;
  status: "capturing" | "paused" | "reached_bottom" | "done";
  warning: string | null;
  preview_b64: string | null;
}

export async function fetchBinaryObjectUrl(
  cmd: string,
  args?: Record<string, unknown>
): Promise<string> {
  const raw = await invoke<ArrayBuffer>(cmd, args);
  const blob = new Blob([raw], { type: "image/png" });
  return URL.createObjectURL(blob);
}

export const api = {
  startCapture: (mode: "region" | "window" | "fullscreen" | "scroll") =>
    invoke<void>("snip_start_capture", { mode }),

  getOverlaySession: () => invoke<OverlaySessionPayload>("snip_get_overlay_session"),

  getOverlayImageUrl: () => fetchBinaryObjectUrl("snip_get_overlay_image_bytes"),

  completeRegionCapture: (rect: Rect, startScroll: boolean) =>
    invoke<void>("snip_complete_region_capture", { rect, startScroll }),

  completeFullscreenCapture: () => invoke<void>("snip_complete_fullscreen_capture"),

  cancelOverlay: () => invoke<void>("snip_cancel_overlay"),

  getCaptureMeta: (id: string) => invoke<CaptureItem>("snip_get_capture_meta", { id }),

  getCaptureImageUrl: (id: string) =>
    fetchBinaryObjectUrl("snip_get_capture_image_bytes", { id }),

  getCaptureThumbUrl: (id: string) =>
    fetchBinaryObjectUrl("snip_get_capture_thumb_bytes", { id }),

  copyCaptureToClipboard: (id: string) =>
    invoke<void>("snip_copy_capture_to_clipboard", { id }),

  copyPngBytesToClipboard: (pngBytes: Uint8Array) =>
    invoke<void>("snip_copy_png_bytes_to_clipboard", { pngBytes: Array.from(pngBytes) }),

  savePngBytesToPath: (pngBytes: Uint8Array, path: string) =>
    invoke<void>("snip_save_png_bytes_to_path", { pngBytes: Array.from(pngBytes), path }),

  saveCaptureToPath: (id: string, path: string) =>
    invoke<void>("snip_save_capture_to_path", { id, path }),

  runOcr: (id: string) => invoke<string>("snip_run_ocr", { id }),

  copyText: (text: string) => invoke<void>("snip_copy_text", { text }),

  openEditor: (id: string) => invoke<void>("snip_open_editor", { id }),

  openEditorForFile: (path: string) =>
    invoke<string>("snip_open_editor_for_file", { path }),

  openPin: (id: string) => invoke<void>("snip_open_pin", { id }),

  startScrollFromCapture: (id: string) =>
    invoke<void>("snip_start_scroll_from_capture", { id }),

  scrollStepOnce: () => invoke<void>("snip_scroll_step_once"),

  scrollSetMode: (mode: "auto" | "manual" | "paused") =>
    invoke<void>("snip_scroll_set_mode", { mode }),

  scrollFinish: () => invoke<void>("snip_scroll_finish"),

  scrollCancel: () => invoke<void>("snip_scroll_cancel"),

  listHistory: () => invoke<CaptureItem[]>("snip_list_history"),

  deleteHistoryItem: (id: string) =>
    invoke<void>("snip_delete_history_item", { id }),

  openInExplorer: (path: string) =>
    invoke<void>("snip_open_in_explorer", { path }),

  getSettings: () => invoke<AppSettings>("snip_get_settings"),

  updateSettings: (settings: AppSettings) =>
    invoke<void>("snip_update_settings", { settings }),
};
