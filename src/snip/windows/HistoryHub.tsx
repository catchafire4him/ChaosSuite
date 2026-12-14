import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Camera,
  Check,
  Copy,
  Crop,
  FileText,
  FolderOpen,
  History,
  Maximize,
  Pencil,
  Pin,
  ScrollText,
  Settings,
  Trash2,
} from "lucide-react";
import { api, AppSettings, CaptureItem } from "../lib/tauri";

function HistoryCard({
  item,
  onDelete,
}: {
  item: CaptureItem;
  onDelete: (id: string) => void;
}) {
  const [thumbUrl, setThumbUrl] = useState("");
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    let url = "";
    api.getCaptureThumbUrl(item.id).then((u) => {
      url = u;
      setThumbUrl(u);
    });
    return () => {
      if (url) URL.revokeObjectURL(url);
    };
  }, [item.id]);

  const timeLabel = new Date(item.created_at).toLocaleString([], {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });

  return (
    <div className="rounded-2xl bg-[#1a1d26] border border-[var(--border-subtle)] overflow-hidden flex flex-col group hover:border-[var(--accent)] transition">
      <div
        onClick={() => api.openEditor(item.id)}
        className="relative h-36 bg-[var(--bg-elevated)] flex items-center justify-center overflow-hidden cursor-pointer"
      >
        {thumbUrl && (
          <img
            src={thumbUrl}
            alt="Capture"
            className="max-w-full max-h-full object-contain group-hover:scale-[1.03] transition"
          />
        )}
        {item.is_scrolling && (
          <span className="absolute top-2 left-2 px-2 py-0.5 rounded-md bg-cyan-500 text-zinc-950 text-[10px] font-bold">
            Scroll
          </span>
        )}
        <span className="absolute bottom-2 right-2 px-1.5 py-0.5 rounded bg-black/70 text-[10px] font-mono text-[var(--text-secondary)]">
          {item.width}×{item.height}
        </span>
      </div>

      <div className="p-2.5 flex items-center justify-between gap-2">
        <span className="text-[11px] text-[var(--text-secondary)] truncate">{timeLabel}</span>
        <div className="flex items-center gap-0.5">
          <button
            onClick={async () => {
              await api.copyCaptureToClipboard(item.id);
              setCopied(true);
              setTimeout(() => setCopied(false), 1500);
            }}
            title="Copy to Clipboard"
            className="p-1.5 rounded-lg hover:bg-[var(--bg-elevated)] text-[var(--text-secondary)]"
          >
            {copied ? <Check className="w-3.5 h-3.5 text-emerald-400" /> : <Copy className="w-3.5 h-3.5" />}
          </button>
          <button
            onClick={() => api.openEditor(item.id)}
            title="Markup"
            className="p-1.5 rounded-lg hover:bg-[var(--bg-elevated)] text-[var(--text-secondary)]"
          >
            <Pencil className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={() => api.runOcr(item.id)}
            title="Copy OCR Text"
            className="p-1.5 rounded-lg hover:bg-[var(--bg-elevated)] text-[var(--text-secondary)]"
          >
            <FileText className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={() => api.openPin(item.id)}
            title="Pin to Screen"
            className="p-1.5 rounded-lg hover:bg-[var(--bg-elevated)] text-[var(--text-secondary)]"
          >
            <Pin className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={() => api.openInExplorer(item.auto_saved_path || item.file_path)}
            title="Show in Explorer"
            className="p-1.5 rounded-lg hover:bg-[var(--bg-elevated)] text-[var(--text-secondary)]"
          >
            <FolderOpen className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={() => onDelete(item.id)}
            title="Delete"
            className="p-1.5 rounded-lg hover:bg-red-500/20 text-[var(--text-secondary)] hover:text-red-400"
          >
            <Trash2 className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>
    </div>
  );
}

export function HistoryHub() {
  const [tab, setTab] = useState<"history" | "settings">("history");
  const [filter, setFilter] = useState<"all" | "scroll">("all");
  const [history, setHistory] = useState<CaptureItem[]>([]);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [savedNotice, setSavedNotice] = useState(false);

  const refresh = async () => {
    const [h, s] = await Promise.all([api.listHistory(), api.getSettings()]);
    setHistory(h);
    setSettings(s);
  };

  useEffect(() => {
    refresh();
    const unlisten = listen("history-updated", () => {
      refresh();
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  const handleDelete = async (id: string) => {
    await api.deleteHistoryItem(id);
    setHistory((prev) => prev.filter((c) => c.id !== id));
  };

  const handleSaveSettings = async (next: AppSettings) => {
    setSettings(next);
    await api.updateSettings(next);
    setSavedNotice(true);
    setTimeout(() => setSavedNotice(false), 1800);
  };

  const filtered =
    filter === "scroll" ? history.filter((h) => h.is_scrolling) : history;

  return (
    <div className="w-screen h-screen bg-[#111318] text-[var(--text-primary)] flex flex-col overflow-hidden">
      {/* Header */}
      <div className="px-6 py-4 bg-[#161922] border-b border-[var(--border-subtle)] flex items-center justify-between shrink-0">
        <div className="flex items-center gap-3">
          <div className="w-9 h-9 rounded-xl bg-gradient-to-br from-pink-500 via-orange-400 to-cyan-400 flex items-center justify-center shadow-lg shadow-cyan-500/20">
            <Camera className="w-5 h-5 text-white" />
          </div>
          <div>
            <h1 className="text-base font-semibold tracking-tight">Screenshots</h1>
            <p className="text-[11px] text-[var(--text-secondary)]">
              Lightweight Screenshot & Scrolling Capture • Lives in System Tray
            </p>
          </div>
        </div>

        {/* Quick Capture Buttons */}
        <div className="flex items-center gap-2">
          <button
            onClick={() => api.startCapture("region")}
            className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 text-white text-xs font-semibold shadow-sm transition"
          >
            <Crop className="w-3.5 h-3.5" />
            New Snip
          </button>
          <button
            onClick={() => api.startCapture("scroll")}
            className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 text-zinc-950 text-xs font-semibold shadow-sm transition"
          >
            <ScrollText className="w-3.5 h-3.5" />
            Scroll Capture
          </button>
          <button
            onClick={() => api.startCapture("fullscreen")}
            className="flex items-center gap-1.5 px-3 py-2 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-[var(--text-primary)] text-xs font-medium transition"
          >
            <Maximize className="w-3.5 h-3.5" />
            Fullscreen
          </button>
        </div>
      </div>

      {/* Navigation Tabs */}
      <div className="px-6 pt-3 flex items-center justify-between border-b border-white/5 shrink-0">
        <div className="flex items-center gap-4">
          <button
            onClick={() => setTab("history")}
            className={`pb-2.5 text-xs font-semibold flex items-center gap-1.5 border-b-2 transition ${
              tab === "history"
                ? "border-cyan-400 text-white"
                : "border-transparent text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            <History className="w-3.5 h-3.5" />
            Capture History ({history.length})
          </button>
          <button
            onClick={() => setTab("settings")}
            className={`pb-2.5 text-xs font-semibold flex items-center gap-1.5 border-b-2 transition ${
              tab === "settings"
                ? "border-cyan-400 text-white"
                : "border-transparent text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            <Settings className="w-3.5 h-3.5" />
            Settings
          </button>
        </div>

        {tab === "history" && (
          <div className="flex items-center gap-1 pb-2">
            <button
              onClick={() => setFilter("all")}
              className={`px-2.5 py-1 rounded-lg text-[11px] font-medium transition ${
                filter === "all" ? "bg-white/15 text-white" : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              }`}
            >
              All
            </button>
            <button
              onClick={() => setFilter("scroll")}
              className={`px-2.5 py-1 rounded-lg text-[11px] font-medium transition ${
                filter === "scroll" ? "bg-cyan-500/20 text-cyan-300" : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              }`}
            >
              Scrolling Only
            </button>
          </div>
        )}
      </div>

      {/* Content */}
      <div className="flex-1 overflow-y-auto p-6">
        {tab === "history" ? (
          filtered.length === 0 ? (
            <div className="h-full flex flex-col items-center justify-center text-center text-[var(--text-secondary)] gap-3">
              <div className="w-14 h-14 rounded-2xl bg-[var(--bg-elevated)] flex items-center justify-center">
                <Camera className="w-7 h-7 text-[var(--text-muted)]" />
              </div>
              <div>
                <p className="text-sm font-medium text-[var(--text-primary)]">No captures yet</p>
                <p className="text-xs text-[var(--text-secondary)] mt-1">
                  Press <kbd className="px-1.5 py-0.5 rounded bg-[var(--bg-elevated)] text-[var(--text-primary)] font-mono">Ctrl+Shift+S</kbd> for a snip or{" "}
                  <kbd className="px-1.5 py-0.5 rounded bg-[var(--bg-elevated)] text-[var(--text-primary)] font-mono">Ctrl+Shift+A</kbd> for scrolling capture.
                </p>
              </div>
            </div>
          ) : (
            <div className="grid grid-cols-3 gap-4">
              {filtered.map((item) => (
                <HistoryCard key={item.id} item={item} onDelete={handleDelete} />
              ))}
            </div>
          )
        ) : (
          settings && (
            <div className="max-w-xl space-y-5">
              {savedNotice && (
                <div className="px-3 py-2 rounded-xl bg-emerald-500/15 border border-emerald-500/30 text-emerald-300 text-xs flex items-center gap-1.5">
                  <Check className="w-4 h-4" /> Settings saved & shortcuts updated
                </div>
              )}

              <section className="rounded-2xl bg-[#181b24] border border-[var(--border-subtle)] p-4 space-y-3">
                <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
                  Global Hotkeys
                </h2>
                <div className="grid grid-cols-3 gap-3">
                  <div>
                    <label className="text-[11px] text-[var(--text-secondary)] block mb-1">Region Snip</label>
                    <input
                      value={settings.hotkey_region}
                      onChange={(e) =>
                        handleSaveSettings({ ...settings, hotkey_region: e.target.value })
                      }
                      className="w-full px-2.5 py-1.5 rounded-lg bg-black/35 border border-[var(--border-subtle)] text-xs font-mono"
                    />
                  </div>
                  <div>
                    <label className="text-[11px] text-[var(--text-secondary)] block mb-1">Scroll Capture</label>
                    <input
                      value={settings.hotkey_scroll}
                      onChange={(e) =>
                        handleSaveSettings({ ...settings, hotkey_scroll: e.target.value })
                      }
                      className="w-full px-2.5 py-1.5 rounded-lg bg-black/35 border border-[var(--border-subtle)] text-xs font-mono"
                    />
                  </div>
                  <div>
                    <label className="text-[11px] text-[var(--text-secondary)] block mb-1">Fullscreen</label>
                    <input
                      value={settings.hotkey_fullscreen}
                      onChange={(e) =>
                        handleSaveSettings({ ...settings, hotkey_fullscreen: e.target.value })
                      }
                      className="w-full px-2.5 py-1.5 rounded-lg bg-black/35 border border-[var(--border-subtle)] text-xs font-mono"
                    />
                  </div>
                </div>
              </section>

              <section className="rounded-2xl bg-[#181b24] border border-[var(--border-subtle)] p-4 space-y-3">
                <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
                  Capture & Saving
                </h2>

                <label className="flex items-center justify-between text-xs cursor-pointer">
                  <span>Automatically copy every capture to clipboard</span>
                  <input
                    type="checkbox"
                    checked={settings.auto_copy}
                    onChange={(e) =>
                      handleSaveSettings({ ...settings, auto_copy: e.target.checked })
                    }
                    className="accent-indigo-500 w-4 h-4"
                  />
                </label>

                <label className="flex items-center justify-between text-xs cursor-pointer">
                  <span>Open Markup Editor immediately (skip corner toast)</span>
                  <input
                    type="checkbox"
                    checked={settings.open_editor_immediately}
                    onChange={(e) =>
                      handleSaveSettings({
                        ...settings,
                        open_editor_immediately: e.target.checked,
                      })
                    }
                    className="accent-indigo-500 w-4 h-4"
                  />
                </label>

                <label className="flex items-center justify-between text-xs cursor-pointer">
                  <span>Auto-save captures to folder</span>
                  <input
                    type="checkbox"
                    checked={settings.auto_save}
                    onChange={(e) =>
                      handleSaveSettings({ ...settings, auto_save: e.target.checked })
                    }
                    className="accent-indigo-500 w-4 h-4"
                  />
                </label>

                <div className="flex items-center gap-2">
                  <input
                    value={settings.auto_save_dir}
                    onChange={(e) =>
                      handleSaveSettings({ ...settings, auto_save_dir: e.target.value })
                    }
                    className="flex-1 px-2.5 py-1.5 rounded-lg bg-black/35 border border-[var(--border-subtle)] text-xs font-mono"
                  />
                  <button
                    onClick={async () => {
                      const dir = await open({ directory: true });
                      if (typeof dir === "string") {
                        handleSaveSettings({ ...settings, auto_save_dir: dir });
                      }
                    }}
                    className="px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] hover:bg-white/20 text-xs font-medium"
                  >
                    Browse
                  </button>
                </div>

                <div className="flex items-center justify-between text-xs pt-1">
                  <span>Default export format</span>
                  <select
                    value={settings.default_format}
                    onChange={(e) =>
                      handleSaveSettings({ ...settings, default_format: e.target.value })
                    }
                    className="px-2.5 py-1 rounded-lg bg-black/40 border border-[var(--border-subtle)] text-xs"
                  >
                    <option value="png">PNG (Lossless)</option>
                    <option value="jpeg">JPEG</option>
                    <option value="webp">WebP</option>
                  </select>
                </div>

                <label className="flex items-center justify-between text-xs cursor-pointer pt-1">
                  <span>Launch Windowsnip when Windows starts</span>
                  <input
                    type="checkbox"
                    checked={settings.launch_at_startup}
                    onChange={(e) =>
                      handleSaveSettings({ ...settings, launch_at_startup: e.target.checked })
                    }
                    className="accent-indigo-500 w-4 h-4"
                  />
                </label>
              </section>
            </div>
          )
        )}
      </div>
    </div>
  );
}
