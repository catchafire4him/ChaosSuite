import { useEffect, useState } from "react";
import {
  Camera,
  ClipboardList,
  Download,
  Mic,
  CheckCircle2,
  Wifi,
  X,
} from "lucide-react";
import {
  suiteApi,
  type ImportResult,
  type LegacySourceStatus,
  type SuiteSettings,
} from "../lib/suiteApi";
import { api as snipApi } from "../snip/lib/tauri";
import type { HubSection } from "./HubLayout";

interface Props {
  settings: SuiteSettings;
  onUpdateSettings: (next: SuiteSettings) => Promise<void>;
  onNavigate: (section: HubSection) => void;
}

export function OverviewPage({
  settings,
  onUpdateSettings,
  onNavigate,
}: Props) {
  const [legacySources, setLegacySources] = useState<LegacySourceStatus[]>([]);
  const [importing, setImporting] = useState(false);
  const [importResult, setImportResult] = useState<ImportResult | null>(null);

  useEffect(() => {
    if (!settings.import_dismissed) {
      suiteApi.detectLegacySources().then(setLegacySources).catch(() => {});
    }
  }, [settings.import_dismissed]);

  const detectedSources = legacySources.filter((s) => s.detected);

  const handleImportAll = async () => {
    setImporting(true);
    try {
      const res = await suiteApi.importLegacyData(true, true, true);
      setImportResult(res);
      await onUpdateSettings({ ...settings, import_dismissed: true });
    } finally {
      setImporting(false);
    }
  };

  const dismissImport = async () => {
    await onUpdateSettings({ ...settings, import_dismissed: true });
  };

  const toggleModule = async (key: "clip" | "snip" | "voice" | "net") => {
    await onUpdateSettings({
      ...settings,
      modules: {
        ...settings.modules,
        [key]: !settings.modules[key],
      },
    });
  };

  return (
    <div className="max-w-4xl mx-auto p-6 space-y-6">
      <div>
        <h1 className="text-2xl font-bold tracking-tight bg-gradient-to-r from-pink-500 via-orange-400 to-cyan-400 bg-clip-text text-transparent inline-block">
          Welcome to Chaos Suite
        </h1>
        <p className="text-sm mt-1" style={{ color: "var(--text-secondary)" }}>
          Toggle the tools you want active. Disabled modules use zero hotkeys or
          background hooks.
        </p>
      </div>

      {/* Automatic Legacy Data Import Banner */}
      {!settings.import_dismissed && detectedSources.length > 0 && (
        <div
          className="rounded-xl p-4 border flex items-start justify-between gap-4"
          style={{
            background: "var(--accent-soft)",
            borderColor: "var(--accent)",
          }}
        >
          <div className="space-y-1">
            <div className="flex items-center gap-2 font-semibold text-sm">
              <Download className="w-4 h-4" style={{ color: "var(--accent)" }} />
              Existing data detected from your previous apps
            </div>
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Found data for{" "}
              <strong>{detectedSources.map((s) => s.name).join(", ")}</strong>.
              Chaos Suite can safely copy your history, notes, and settings
              without deleting the originals.
            </p>
            <div className="pt-2 flex items-center gap-2">
              <button
                onClick={handleImportAll}
                disabled={importing}
                className="px-3 py-1.5 rounded-lg text-xs font-medium text-white cursor-pointer"
                style={{ background: "var(--accent)" }}
              >
                {importing ? "Importing..." : "Import Existing Data"}
              </button>
              <button
                onClick={dismissImport}
                className="px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer"
                style={{ color: "var(--text-secondary)" }}
              >
                Start Fresh
              </button>
            </div>
          </div>
          <button
            onClick={dismissImport}
            className="p-1 rounded hover:opacity-80 cursor-pointer"
            style={{ color: "var(--text-muted)" }}
            title="Dismiss"
          >
            <X className="w-4 h-4" />
          </button>
        </div>
      )}

      {importResult && (
        <div
          className="rounded-xl p-4 border space-y-1"
          style={{
            background: "var(--ok-soft)",
            borderColor: "var(--ok)",
          }}
        >
          <div className="flex items-center gap-2 text-sm font-semibold">
            <CheckCircle2 className="w-4 h-4" style={{ color: "var(--ok)" }} />
            Import complete
          </div>
          <ul className="text-xs space-y-0.5 pl-6 list-disc">
            {importResult.messages.map((m, i) => (
              <li key={i}>{m}</li>
            ))}
          </ul>
        </div>
      )}

      {/* Module Cards */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {/* Clipboard */}
        <div
          className="rounded-xl p-4 border flex flex-col justify-between gap-4"
          style={{
            background: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2.5 font-semibold text-sm">
                <span
                  className="w-7 h-7 rounded-lg flex items-center justify-center"
                  style={{ background: "var(--accent-soft)", color: "var(--accent)" }}
                >
                  <ClipboardList className="w-4 h-4" />
                </span>
                Clipboard
              </div>
              <input
                type="checkbox"
                checked={settings.modules.clip}
                onChange={() => toggleModule("clip")}
                className="w-4 h-4 accent-cyan-500 cursor-pointer"
              />
            </div>
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Instant clipboard history, image OCR, paste stack, and collections
              (WinClip).
            </p>
          </div>
          <button
            disabled={!settings.modules.clip}
            onClick={() => onNavigate("clipboard")}
            className="w-full py-1.5 rounded-lg text-xs font-medium border cursor-pointer disabled:opacity-40"
            style={{
              background: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
            }}
          >
            Open Clipboard
          </button>
        </div>

        {/* Screenshots */}
        <div
          className="rounded-xl p-4 border flex flex-col justify-between gap-4"
          style={{
            background: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2.5 font-semibold text-sm">
                <span
                  className="w-7 h-7 rounded-lg flex items-center justify-center"
                  style={{ background: "var(--accent-orange-soft)", color: "var(--accent-orange)" }}
                >
                  <Camera className="w-4 h-4" />
                </span>
                Screenshots
              </div>
              <input
                type="checkbox"
                checked={settings.modules.snip}
                onChange={() => toggleModule("snip")}
                className="w-4 h-4 accent-orange-500 cursor-pointer"
              />
            </div>
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Region, window, and scrolling screenshots with markup editor and
              pinning (Windowsnip).
            </p>
          </div>
          <div className="flex gap-2">
            <button
              disabled={!settings.modules.snip}
              onClick={() => snipApi.startCapture("region")}
              className="flex-1 py-1.5 rounded-lg text-xs font-medium text-white cursor-pointer disabled:opacity-40"
              style={{ background: "var(--accent)" }}
            >
              Snip Region
            </button>
            <button
              disabled={!settings.modules.snip}
              onClick={() => onNavigate("screenshots")}
              className="flex-1 py-1.5 rounded-lg text-xs font-medium border cursor-pointer disabled:opacity-40"
              style={{
                background: "var(--bg-elevated)",
                borderColor: "var(--border-subtle)",
              }}
            >
              History
            </button>
          </div>
        </div>

        {/* Voice */}
        <div
          className="rounded-xl p-4 border flex flex-col justify-between gap-4"
          style={{
            background: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2.5 font-semibold text-sm">
                <span
                  className="w-7 h-7 rounded-lg flex items-center justify-center"
                  style={{ background: "var(--accent-pink-soft)", color: "var(--accent-pink)" }}
                >
                  <Mic className="w-4 h-4" />
                </span>
                Voice & Notes
              </div>
              <input
                type="checkbox"
                checked={settings.modules.voice}
                onChange={() => toggleModule("voice")}
                className="w-4 h-4 accent-pink-500 cursor-pointer"
              />
            </div>
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Hold-to-talk dictation, voice notes, and call summaries powered by
              Gemini (GeminiFlow).
            </p>
          </div>
          <button
            disabled={!settings.modules.voice}
            onClick={() => onNavigate("dictation")}
            className="w-full py-1.5 rounded-lg text-xs font-medium border cursor-pointer disabled:opacity-40"
            style={{
              background: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
            }}
          >
            Open Dictation
          </button>
        </div>

        {/* Network */}
        <div
          className="rounded-xl p-4 border flex flex-col justify-between gap-4"
          style={{
            background: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2.5 font-semibold text-sm">
                <span
                  className="w-7 h-7 rounded-lg flex items-center justify-center"
                  style={{ background: "var(--accent-violet-soft)", color: "var(--accent-violet)" }}
                >
                  <Wifi className="w-4 h-4" />
                </span>
                Network
              </div>
              <input
                type="checkbox"
                checked={settings.modules.net}
                onChange={() => toggleModule("net")}
                className="w-4 h-4 accent-violet-500 cursor-pointer"
              />
            </div>
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Plain-English network health, Wi-Fi & Ethernet slow-speed diagnostics, speed test, and connected devices.
            </p>
          </div>
          <button
            disabled={!settings.modules.net}
            onClick={() => onNavigate("network")}
            className="w-full py-1.5 rounded-lg text-xs font-medium border cursor-pointer disabled:opacity-40"
            style={{
              background: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
            }}
          >
            Open Network
          </button>
        </div>
      </div>
    </div>
  );
}
