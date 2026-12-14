export type ClipType = "text" | "html" | "image" | "link" | "color" | "code" | "files";

export interface Clip {
  id: number;
  clip_type: ClipType;
  content_text: string | null;
  content_html: string | null;
  image_path: string | null;
  thumb_path: string | null;
  image_width: number | null;
  image_height: number | null;
  image_size_bytes: number | null;
  file_paths_json: string | null;
  ocr_text: string | null;
  content_hash: string;
  source_app: string | null;
  source_app_path: string | null;
  is_pinned: boolean;
  collection_id: number | null;
  use_count: number;
  created_at: number;
  updated_at: number;
}

export interface ClipQuery {
  search?: string;
  clip_type?: string;
  source_app?: string;
  collection_id?: number | null;
  pinned_only?: boolean;
  limit?: number;
  offset?: number;
}

export interface Collection {
  id: number;
  name: string;
  color: string;
  sort_order: number;
  created_at: number;
}

export type PasteStackMode = "fifo" | "lifo";

export interface PasteStackSnapshot {
  enabled: boolean;
  mode: PasteStackMode;
  clip_ids: number[];
}

export interface AppSettings {
  hotkey: string;
  paste_stack_hotkey: string;
  max_history: number;
  ocr_enabled: boolean;
  launch_at_startup: boolean;
  theme: "dark" | "light" | "system";
  ignored_apps: string[];
}
