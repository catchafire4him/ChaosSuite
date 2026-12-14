import React, { useEffect, useState } from "react";
import { Plus, Trash2, X } from "lucide-react";
import type { AppSettings } from "../types";

interface SettingsModalProps {
  open: boolean;
  settings: AppSettings;
  onClose: () => void;
  onSave: (settings: AppSettings) => Promise<void>;
  onClearHistory: () => Promise<void>;
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  open,
  settings,
  onClose,
  onSave,
  onClearHistory,
}) => {
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [newApp, setNewApp] = useState("");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    setDraft(settings);
  }, [settings, open]);

  if (!open) return null;

  const handleSave = async () => {
    setSaving(true);
    try {
      await onSave(draft);
      onClose();
    } finally {
      setSaving(false);
    }
  };

  const addIgnoredApp = () => {
    const trimmed = newApp.trim();
    if (!trimmed) return;
    if (!draft.ignored_apps.includes(trimmed)) {
      setDraft({ ...draft, ignored_apps: [...draft.ignored_apps, trimmed] });
    }
    setNewApp("");
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/60 backdrop-blur-xs flex items-center justify-center p-4">
      <div
        className="w-full max-w-lg rounded-xl border shadow-2xl overflow-hidden flex flex-col max-h-[90vh]"
        style={{
          backgroundColor: "var(--bg-surface)",
          borderColor: "var(--border-strong)",
        }}
      >
        <div
          className="flex items-center justify-between px-4 py-3 border-b"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <h2 className="text-sm font-semibold" style={{ color: "var(--text-primary)" }}>
            Winclip Settings
          </h2>
          <button
            onClick={onClose}
            className="p-1 rounded-md text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)]"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-4 space-y-4 overflow-y-auto text-xs">
          {/* Hotkeys */}
          <div className="grid grid-cols-2 gap-3">
            <label className="space-y-1">
              <span className="text-[var(--text-secondary)] font-medium">Open Winclip Hotkey</span>
              <input
                type="text"
                value={draft.hotkey}
                onChange={(e) => setDraft({ ...draft, hotkey: e.target.value })}
                placeholder="Ctrl+Backquote"
                className="w-full px-2.5 py-1.5 rounded-lg border bg-transparent font-mono outline-none focus:border-cyan-500"
                style={{
                  borderColor: "var(--border-strong)",
                  color: "var(--text-primary)",
                }}
              />
            </label>

            <label className="space-y-1">
              <span className="text-[var(--text-secondary)] font-medium">Paste Stack Next Hotkey</span>
              <input
                type="text"
                value={draft.paste_stack_hotkey}
                onChange={(e) =>
                  setDraft({ ...draft, paste_stack_hotkey: e.target.value })
                }
                placeholder="Ctrl+Shift+V"
                className="w-full px-2.5 py-1.5 rounded-lg border bg-transparent font-mono outline-none focus:border-cyan-500"
                style={{
                  borderColor: "var(--border-strong)",
                  color: "var(--text-primary)",
                }}
              />
            </label>
          </div>

          {/* History Limit & Theme */}
          <div className="grid grid-cols-2 gap-3">
            <label className="space-y-1">
              <span className="text-[var(--text-secondary)] font-medium">Max History Items</span>
              <select
                value={draft.max_history}
                onChange={(e) =>
                  setDraft({ ...draft, max_history: Number(e.target.value) })
                }
                className="w-full px-2.5 py-1.5 rounded-lg border bg-transparent outline-none"
                style={{
                  borderColor: "var(--border-strong)",
                  color: "var(--text-primary)",
                }}
              >
                <option value={500} className="bg-[#101320]">500 items</option>
                <option value={1000} className="bg-[#101320]">1,000 items</option>
                <option value={5000} className="bg-[#101320]">5,000 items</option>
                <option value={0} className="bg-[#101320]">Unlimited</option>
              </select>
            </label>

            <label className="space-y-1">
              <span className="text-[var(--text-secondary)] font-medium">Theme</span>
              <select
                value={draft.theme}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    theme: e.target.value as AppSettings["theme"],
                  })
                }
                className="w-full px-2.5 py-1.5 rounded-lg border bg-transparent outline-none"
                style={{
                  borderColor: "var(--border-strong)",
                  color: "var(--text-primary)",
                }}
              >
                <option value="dark" className="bg-[#101320]">Dark</option>
                <option value="light" className="bg-[#101320]">Light</option>
                <option value="system" className="bg-[#101320]">System</option>
              </select>
            </label>
          </div>

          {/* Toggles */}
          <div className="space-y-2 pt-1">
            <label className="flex items-center justify-between cursor-pointer">
              <div>
                <div style={{ color: "var(--text-primary)" }} className="font-medium">
                  Automatic Offline Image OCR
                </div>
                <div className="text-[var(--text-muted)] text-[11px]">
                  Extract searchable text from copied screenshots using Windows OCR
                </div>
              </div>
              <input
                type="checkbox"
                checked={draft.ocr_enabled}
                onChange={(e) =>
                  setDraft({ ...draft, ocr_enabled: e.target.checked })
                }
                className="accent-cyan-500 w-4 h-4"
              />
            </label>

            <label className="flex items-center justify-between cursor-pointer">
              <div>
                <div style={{ color: "var(--text-primary)" }} className="font-medium">
                  Launch at Windows Startup
                </div>
                <div className="text-[var(--text-muted)] text-[11px]">
                  Start Winclip automatically in the system tray when you sign in
                </div>
              </div>
              <input
                type="checkbox"
                checked={draft.launch_at_startup}
                onChange={(e) =>
                  setDraft({ ...draft, launch_at_startup: e.target.checked })
                }
                className="accent-cyan-500 w-4 h-4"
              />
            </label>
          </div>

          {/* Ignored Apps Blacklist */}
          <div className="space-y-2 pt-2 border-t" style={{ borderColor: "var(--border-subtle)" }}>
            <div className="font-medium" style={{ color: "var(--text-primary)" }}>
              Ignored Apps (Privacy Blacklist)
            </div>
            <div className="flex gap-2">
              <input
                type="text"
                value={newApp}
                onChange={(e) => setNewApp(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    addIgnoredApp();
                  }
                }}
                placeholder="e.g. KeePassXC.exe"
                className="flex-1 px-2.5 py-1.5 rounded-lg border bg-transparent font-mono outline-none focus:border-cyan-500"
                style={{
                  borderColor: "var(--border-strong)",
                  color: "var(--text-primary)",
                }}
              />
              <button
                type="button"
                onClick={addIgnoredApp}
                className="px-2.5 py-1.5 rounded-lg bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-[var(--text-primary)] flex items-center gap-1"
              >
                <Plus className="w-3.5 h-3.5" />
                Add
              </button>
            </div>
            <div className="flex flex-wrap gap-1.5">
              {draft.ignored_apps.map((app) => (
                <span
                  key={app}
                  className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-[var(--bg-elevated)] text-[var(--text-secondary)] font-mono text-[11px]"
                >
                  {app}
                  <button
                    onClick={() =>
                      setDraft({
                        ...draft,
                        ignored_apps: draft.ignored_apps.filter((a) => a !== app),
                      })
                    }
                    className="hover:text-red-400"
                  >
                    <X className="w-3 h-3" />
                  </button>
                </span>
              ))}
            </div>
          </div>

          {/* Danger zone */}
          <div className="pt-2 border-t flex items-center justify-between" style={{ borderColor: "var(--border-subtle)" }}>
            <span className="text-[var(--text-muted)]">
              Clear unpinned history (keeps pinned &amp; pinboard clips)
            </span>
            <button
              onClick={onClearHistory}
              className="flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-red-500/15 hover:bg-red-500/25 text-red-400 font-medium transition"
            >
              <Trash2 className="w-3.5 h-3.5" />
              Clear History
            </button>
          </div>
        </div>

        <div
          className="px-4 py-3 border-t flex justify-end gap-2"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <button
            onClick={onClose}
            className="px-3 py-1.5 rounded-lg text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)]"
          >
            Cancel
          </button>
          <button
            onClick={handleSave}
            disabled={saving}
            className="px-4 py-1.5 rounded-lg bg-cyan-500 hover:bg-cyan-600 text-white text-xs font-medium transition disabled:opacity-50"
          >
            {saving ? "Saving..." : "Save Settings"}
          </button>
        </div>
      </div>
    </div>
  );
};
