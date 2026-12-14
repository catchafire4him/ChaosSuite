import { invoke } from "@tauri-apps/api/core";

export type ThemeMode = "system" | "dark" | "light";

export interface ModuleToggles {
  clip: boolean;
  snip: boolean;
  voice: boolean;
  net: boolean;
}

export interface SuiteSettings {
  modules: ModuleToggles;
  theme: ThemeMode;
  launch_at_startup: boolean;
  onboarding_complete: boolean;
  import_dismissed: boolean;
}

export interface LegacySourceStatus {
  id: string;
  name: string;
  path: string;
  detected: boolean;
  summary: string;
}

export interface ImportResult {
  clip_imported: boolean;
  snip_imported: boolean;
  voice_imported: boolean;
  api_key_imported: boolean;
  messages: string[];
}

export interface ShortcutEntry {
  module: string;
  action: string;
  binding: string;
  enabled: boolean;
}

export interface ShortcutConflict {
  normalized_binding: string;
  entries: ShortcutEntry[];
}

export const suiteApi = {
  getSettings: () => invoke<SuiteSettings>("suite_get_settings"),
  saveSettings: (settings: SuiteSettings) =>
    invoke<SuiteSettings>("suite_save_settings", { settings }),
  detectLegacySources: () =>
    invoke<LegacySourceStatus[]>("suite_detect_legacy_sources"),
  importLegacyData: (
    importClip: boolean,
    importSnip: boolean,
    importVoice: boolean
  ) =>
    invoke<ImportResult>("suite_import_legacy_data", {
      importClip,
      importSnip,
      importVoice,
    }),
  getShortcutConflicts: () =>
    invoke<ShortcutConflict[]>("suite_get_shortcut_conflicts"),
  getRecentLog: () => invoke<string>("suite_get_recent_log"),
  getDataDir: () => invoke<string>("suite_get_data_dir"),
};
