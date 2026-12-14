import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  AlertTriangle,
  Camera,
  ClipboardList,
  Download,
  FolderOpen,
  Mic,
  QrCode,
  RefreshCw,
  Smartphone,
} from "lucide-react";
import QRCode from "qrcode";
import {
  checkForAppUpdate,
  downloadAndInstallUpdate,
  getCurrentAppVersion,
  type UpdateCheckResult,
} from "../lib/updater";
import {
  suiteApi,
  type ImportResult,
  type ShortcutConflict,
  type SuiteSettings,
  type ThemeMode,
} from "../lib/suiteApi";
import { api as clipApi } from "../clip/lib/api";
import type { AppSettings as ClipSettings } from "../clip/types";
import { api as snipApi, type AppSettings as SnipSettings } from "../snip/lib/tauri";
import { api as voiceApi, type Settings as VoiceSettings } from "../voice/lib/api";
import {
  SettingsView as VoiceSettingsView,
  type SettingsTab as VoiceSettingsTab,
} from "../voice/routes/Settings";
import { HotkeyRecorder } from "../components/HotkeyRecorder";

interface Props {
  settings: SuiteSettings;
  onUpdateSettings: (next: SuiteSettings) => Promise<void>;
}

type SettingsSection = "general" | "hotkeys" | "voice" | "data";

export function SettingsPage({ settings, onUpdateSettings }: Props) {
  const [tab, setTab] = useState<SettingsSection>("general");
  const [voiceTab, setVoiceTab] = useState<VoiceSettingsTab>("general");
  const [conflicts, setConflicts] = useState<ShortcutConflict[]>([]);
  const [dataDir, setDataDir] = useState("");
  const [importStatus, setImportStatus] = useState<ImportResult | null>(null);

  const [clipSettings, setClipSettings] = useState<ClipSettings | null>(null);
  const [snipSettings, setSnipSettings] = useState<SnipSettings | null>(null);
  const [voiceSettings, setVoiceSettings] = useState<VoiceSettings | null>(null);

  const [appVersion, setAppVersion] = useState("1.0.0");
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [downloadPct, setDownloadPct] = useState<number | null>(null);

  const [pairingQrUrl, setPairingQrUrl] = useState<string | null>(null);
  const [pairingError, setPairingError] = useState<string | null>(null);
  const [syncStatus, setSyncStatus] = useState<{
    enabled: boolean;
    connectedClients: number;
    lanIp: string | null;
    port: number;
    pcName: string;
  } | null>(null);

  const refreshConflicts = () => {
    suiteApi.getShortcutConflicts().then(setConflicts).catch(() => {});
  };

  useEffect(() => {
    refreshConflicts();
    getCurrentAppVersion().then(setAppVersion).catch(() => {});
    suiteApi.getDataDir().then(setDataDir).catch(() => {});
    clipApi.getSettings().then(setClipSettings).catch(() => {});
    clipApi.getSyncStatus().then(setSyncStatus).catch(() => {});
    snipApi.getSettings().then(setSnipSettings).catch(() => {});
    voiceApi.getSettings().then(setVoiceSettings).catch(() => {});
    const unlisten = listen<{
      enabled: boolean;
      connectedClients: number;
      lanIp: string | null;
      port: number;
      pcName: string;
    }>("clip-sync-status", (e) => setSyncStatus(e.payload));
    return () => {
      unlisten.then((fn) => fn()).catch(() => {});
    };
  }, [settings]);

  const handleCheckUpdates = async () => {
    setCheckingUpdate(true);
    setUpdateError(null);
    try {
      const res = await checkForAppUpdate();
      setUpdateResult(res);
    } catch (err) {
      setUpdateError(
        err instanceof Error ? err.message : "Could not reach update server."
      );
    } finally {
      setCheckingUpdate(false);
    }
  };

  const handleInstallUpdate = async () => {
    if (!updateResult?.update) return;
    setInstallingUpdate(true);
    setUpdateError(null);
    try {
      await downloadAndInstallUpdate(updateResult.update, setDownloadPct);
    } catch (err) {
      setUpdateError(
        err instanceof Error ? err.message : "Failed to install update."
      );
      setInstallingUpdate(false);
    }
  };

  const setTheme = async (theme: ThemeMode) => {
    await onUpdateSettings({ ...settings, theme });
  };

  const toggleAutostart = async () => {
    await onUpdateSettings({
      ...settings,
      launch_at_startup: !settings.launch_at_startup,
    });
  };

  const updateClipHotkey = async (
    field: "hotkey" | "paste_stack_hotkey",
    next: string
  ) => {
    if (!clipSettings) return;
    const updated = { ...clipSettings, [field]: next };
    const saved = await clipApi.updateSettings(updated);
    setClipSettings(saved);
    refreshConflicts();
  };

  const updateSnipHotkey = async (
    field: "hotkey_region" | "hotkey_scroll" | "hotkey_fullscreen",
    next: string
  ) => {
    if (!snipSettings) return;
    const updated = { ...snipSettings, [field]: next };
    await snipApi.updateSettings(updated);
    setSnipSettings(updated);
    refreshConflicts();
  };

  const updateVoiceHotkey = async (
    field: "hotkey" | "notesHotkey" | "callHotkey",
    next: string
  ) => {
    if (!voiceSettings) return;
    const updated = { ...voiceSettings, [field]: next };
    await voiceApi.saveSettings(updated);
    setVoiceSettings(updated);
    refreshConflicts();
  };

  const runImport = async () => {
    const res = await suiteApi.importLegacyData(true, true, true);
    setImportStatus(res);
    clipApi.getSettings().then(setClipSettings).catch(() => {});
    snipApi.getSettings().then(setSnipSettings).catch(() => {});
    voiceApi.getSettings().then(setVoiceSettings).catch(() => {});
    refreshConflicts();
  };

  return (
    <div className="max-w-4xl mx-auto p-6 space-y-5">
      <div className="flex items-center justify-between flex-wrap gap-3">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Settings</h1>
          <p className="text-sm mt-1" style={{ color: "var(--text-secondary)" }}>
            Appearance, startup, hotkeys, voice API key, and data migration.
          </p>
        </div>

        <div
          className="flex gap-1 p-1 rounded-xl border"
          style={{
            background: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          {(
            [
              { id: "general", label: "General" },
              { id: "hotkeys", label: "Hotkeys" },
              { id: "voice", label: "Voice & API Key" },
              { id: "data", label: "Data & Migration" },
            ] as { id: SettingsSection; label: string }[]
          ).map((t) => (
            <button
              key={t.id}
              onClick={() => setTab(t.id)}
              className="px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer transition-colors"
              style={{
                background: tab === t.id ? "var(--accent)" : "transparent",
                color: tab === t.id ? "#fff" : "var(--text-secondary)",
              }}
            >
              {t.label}
            </button>
          ))}
        </div>
      </div>

      {tab === "general" && (
        <div className="space-y-5">
          {/* Appearance & Startup */}
          <section
            className="rounded-xl p-5 border space-y-4"
            style={{
              background: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <h2 className="text-sm font-semibold">General & Appearance</h2>

            <div className="flex items-center justify-between">
              <div>
                <div className="text-sm font-medium">Theme</div>
                <div className="text-xs" style={{ color: "var(--text-muted)" }}>
                  Applies across the Hub, Clipboard Palette, and overlays.
                </div>
              </div>
              <div className="flex gap-1.5">
                {(["system", "dark", "light"] as ThemeMode[]).map((mode) => (
                  <button
                    key={mode}
                    onClick={() => setTheme(mode)}
                    className="px-3 py-1.5 rounded-lg text-xs font-medium capitalize border cursor-pointer"
                    style={{
                      background:
                        settings.theme === mode
                          ? "var(--accent)"
                          : "var(--bg-elevated)",
                      color:
                        settings.theme === mode
                          ? "#fff"
                          : "var(--text-primary)",
                      borderColor:
                        settings.theme === mode
                          ? "var(--accent)"
                          : "var(--border-subtle)",
                    }}
                  >
                    {mode}
                  </button>
                ))}
              </div>
            </div>

            <div
              className="flex items-center justify-between pt-3 border-t"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div>
                <div className="text-sm font-medium">
                  Launch at Windows startup
                </div>
                <div className="text-xs" style={{ color: "var(--text-muted)" }}>
                  Start Chaos Suite automatically in the system tray when you
                  sign in.
                </div>
              </div>
              <input
                type="checkbox"
                checked={settings.launch_at_startup}
                onChange={toggleAutostart}
                className="w-4 h-4 accent-cyan-500 cursor-pointer"
              />
            </div>
          </section>

          {/* Software Updates */}
          <section
            className="rounded-xl p-5 border space-y-3"
            style={{
              background: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div className="flex items-center justify-between gap-3">
              <div>
                <h2 className="text-sm font-semibold">Software Updates</h2>
                <p className="text-xs mt-0.5" style={{ color: "var(--text-muted)" }}>
                  Current version: <strong>v{appVersion}</strong>
                </p>
              </div>
              <div className="flex items-center gap-2">
                {updateResult?.available && updateResult.update && (
                  <button
                    onClick={handleInstallUpdate}
                    disabled={installingUpdate}
                    className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium text-white cursor-pointer disabled:opacity-50"
                    style={{ background: "var(--accent)" }}
                  >
                    <Download className="w-3.5 h-3.5" />
                    {installingUpdate
                      ? downloadPct !== null
                        ? `Downloading ${downloadPct}%…`
                        : "Installing…"
                      : `Update to v${updateResult.version} & Restart`}
                  </button>
                )}
                <button
                  onClick={handleCheckUpdates}
                  disabled={checkingUpdate || installingUpdate}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border cursor-pointer disabled:opacity-50"
                  style={{
                    background: "var(--bg-elevated)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  <RefreshCw
                    className={`w-3.5 h-3.5 ${checkingUpdate ? "animate-spin" : ""}`}
                  />
                  {checkingUpdate ? "Checking…" : "Check for Updates"}
                </button>
              </div>
            </div>

            {updateResult && !updateResult.available && !updateError && (
              <p className="text-xs" style={{ color: "var(--ok)" }}>
                You're up to date on v{appVersion}.
              </p>
            )}

            {updateResult?.available && updateResult.notes && (
              <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                {updateResult.notes}
              </p>
            )}

            {installingUpdate && downloadPct !== null && (
              <div
                className="w-full h-1.5 rounded-full overflow-hidden"
                style={{ background: "var(--bg-elevated)" }}
              >
                <div
                  className="h-full transition-all"
                  style={{
                    width: `${downloadPct}%`,
                    background: "var(--accent)",
                  }}
                />
              </div>
            )}

            {updateError && (
              <p className="text-xs" style={{ color: "var(--text-muted)" }}>
                {updateError}
              </p>
            )}
          </section>
        </div>
      )}

      {tab === "hotkeys" && (
        <div className="space-y-4">
          <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
            Click any shortcut button, then press the key combination you want
            to use. Press <kbd className="px-1 py-0.5 rounded border text-[10px]">Esc</kbd> to cancel.
          </p>

          {conflicts.length > 0 && (
            <div className="space-y-2">
              {conflicts.map((c) => (
                <div
                  key={c.normalized_binding}
                  className="p-3 rounded-xl border text-xs flex items-start gap-2"
                  style={{
                    background: "var(--warn-soft)",
                    borderColor: "var(--warn)",
                  }}
                >
                  <AlertTriangle
                    className="w-4 h-4 shrink-0 mt-0.5"
                    style={{ color: "var(--warn)" }}
                  />
                  <div>
                    <div className="font-semibold">
                      Conflict on {c.normalized_binding}
                    </div>
                    <div style={{ color: "var(--text-secondary)" }}>
                      Used by:{" "}
                      {c.entries
                        .map((e) => `${e.module} (${e.action})`)
                        .join(", ")}
                    </div>
                  </div>
                </div>
              ))}
            </div>
          )}

          {/* Clipboard Shortcuts */}
          <section
            className="rounded-xl p-5 border space-y-3"
            style={{
              background: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div className="flex items-center gap-2 text-sm font-semibold">
              <ClipboardList className="w-4 h-4" style={{ color: "var(--accent)" }} />
              Clipboard
            </div>
            <div className="flex items-center justify-between py-1">
              <div>
                <div className="text-sm font-medium">Open Clipboard Palette</div>
                <div className="text-xs" style={{ color: "var(--text-muted)" }}>
                  Summon the floating clipboard history popup
                </div>
              </div>
              <HotkeyRecorder
                value={clipSettings?.hotkey ?? ""}
                onChange={(v) => updateClipHotkey("hotkey", v)}
                disabled={!settings.modules.clip}
              />
            </div>
            <div
              className="flex items-center justify-between pt-3 border-t"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div>
                <div className="text-sm font-medium">Paste Next from Stack</div>
                <div className="text-xs" style={{ color: "var(--text-muted)" }}>
                  Pop and paste the next queued clip
                </div>
              </div>
              <HotkeyRecorder
                value={clipSettings?.paste_stack_hotkey ?? ""}
                onChange={(v) => updateClipHotkey("paste_stack_hotkey", v)}
                disabled={!settings.modules.clip}
              />
            </div>
          </section>

          {/* Screenshot Shortcuts */}
          <section
            className="rounded-xl p-5 border space-y-3"
            style={{
              background: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div className="flex items-center gap-2 text-sm font-semibold">
              <Camera className="w-4 h-4" style={{ color: "var(--accent)" }} />
              Screenshots
            </div>
            <div className="flex items-center justify-between py-1">
              <div>
                <div className="text-sm font-medium">Region Capture</div>
                <div className="text-xs" style={{ color: "var(--text-muted)" }}>
                  Drag to capture any area or window
                </div>
              </div>
              <HotkeyRecorder
                value={snipSettings?.hotkey_region ?? ""}
                onChange={(v) => updateSnipHotkey("hotkey_region", v)}
                disabled={!settings.modules.snip}
              />
            </div>
            <div
              className="flex items-center justify-between pt-3 border-t"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div>
                <div className="text-sm font-medium">Scrolling Capture</div>
                <div className="text-xs" style={{ color: "var(--text-muted)" }}>
                  Capture and stitch long scrolling pages
                </div>
              </div>
              <HotkeyRecorder
                value={snipSettings?.hotkey_scroll ?? ""}
                onChange={(v) => updateSnipHotkey("hotkey_scroll", v)}
                disabled={!settings.modules.snip}
              />
            </div>
            <div
              className="flex items-center justify-between pt-3 border-t"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div>
                <div className="text-sm font-medium">Full Screen Capture</div>
                <div className="text-xs" style={{ color: "var(--text-muted)" }}>
                  Instantly capture the entire desktop
                </div>
              </div>
              <HotkeyRecorder
                value={snipSettings?.hotkey_fullscreen ?? ""}
                onChange={(v) => updateSnipHotkey("hotkey_fullscreen", v)}
                disabled={!settings.modules.snip}
              />
            </div>
          </section>

          {/* Voice Shortcuts */}
          <section
            className="rounded-xl p-5 border space-y-3"
            style={{
              background: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div className="flex items-center gap-2 text-sm font-semibold">
              <Mic className="w-4 h-4" style={{ color: "var(--accent)" }} />
              Voice & Notes
            </div>
            <div className="flex items-center justify-between py-1">
              <div>
                <div className="text-sm font-medium">Dictation (Hold to Talk)</div>
                <div className="text-xs" style={{ color: "var(--text-muted)" }}>
                  Right Ctrl, Right Alt, Right Shift, or F24
                </div>
              </div>
              <HotkeyRecorder
                mode="voice-hold"
                value={voiceSettings?.hotkey ?? "RightCtrl"}
                onChange={(v) => updateVoiceHotkey("hotkey", v)}
                disabled={!settings.modules.voice}
              />
            </div>
            <div
              className="flex items-center justify-between pt-3 border-t"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div>
                <div className="text-sm font-medium">Voice Notes (Toggle)</div>
                <div className="text-xs" style={{ color: "var(--text-muted)" }}>
                  Ctrl+Shift+;, Ctrl+Shift+', or F23
                </div>
              </div>
              <HotkeyRecorder
                mode="voice-notes"
                value={voiceSettings?.notesHotkey ?? "CtrlShiftSemicolon"}
                onChange={(v) => updateVoiceHotkey("notesHotkey", v)}
                disabled={!settings.modules.voice}
              />
            </div>
            <div
              className="flex items-center justify-between pt-3 border-t"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div>
                <div className="text-sm font-medium">Phone Call Notes (Toggle)</div>
                <div className="text-xs" style={{ color: "var(--text-muted)" }}>
                  Ctrl+Shift+', Ctrl+Shift+;, Ctrl+Shift+K, or F22
                </div>
              </div>
              <HotkeyRecorder
                mode="voice-call"
                value={voiceSettings?.callHotkey ?? "CtrlShiftQuote"}
                onChange={(v) => updateVoiceHotkey("callHotkey", v)}
                disabled={!settings.modules.voice}
              />
            </div>
          </section>
        </div>
      )}

      {tab === "voice" && (
        <div className="space-y-5">
          {/* Android QR Pairing & Wi-Fi Clipboard Sync Card */}
          <section
            className="rounded-xl p-5 border space-y-4"
            style={{
              background: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div className="flex items-center justify-between flex-wrap gap-3">
              <div>
                <div className="flex items-center gap-2 text-sm font-semibold">
                  <Smartphone className="w-4 h-4" style={{ color: "var(--accent)" }} />
                  Pair Android Phone (Voice + Wi-Fi Clipboard Sync)
                </div>
                <p className="text-xs mt-0.5" style={{ color: "var(--text-muted)" }}>
                  Scan this QR code from the Chaos Suite Android app to pair your Gemini API key and enable instant two-way text &amp; image clipboard sync over your home Wi-Fi.
                </p>
              </div>
              <button
                onClick={async () => {
                  if (pairingQrUrl) {
                    setPairingQrUrl(null);
                    setPairingError(null);
                    return;
                  }
                  setPairingError(null);
                  try {
                    const payload = await voiceApi.getPairingPayload();
                    const dataUrl = await QRCode.toDataURL(payload, {
                      width: 220,
                      margin: 2,
                      color: { dark: "#111827", light: "#ffffff" },
                    });
                    setPairingQrUrl(dataUrl);
                  } catch (err) {
                    setPairingError(
                      err instanceof Error ? err.message : String(err)
                    );
                  }
                }}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium text-white cursor-pointer"
                style={{ background: "var(--accent)" }}
              >
                <QrCode className="w-3.5 h-3.5" />
                {pairingQrUrl ? "Hide QR Code" : "Show Pairing QR Code"}
              </button>
            </div>

            {syncStatus && (
              <div
                className="flex items-center justify-between flex-wrap gap-3 px-3.5 py-2.5 rounded-lg border text-xs"
                style={{
                  background: "var(--bg-elevated)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div className="flex items-center gap-2.5">
                  <span
                    className="w-2.5 h-2.5 rounded-full shrink-0"
                    style={{
                      background: !syncStatus.enabled
                        ? "var(--text-muted)"
                        : syncStatus.connectedClients > 0
                        ? "var(--ok)"
                        : "var(--accent)",
                    }}
                  />
                  <div>
                    <div className="font-medium">
                      {!syncStatus.enabled
                        ? "Wi-Fi Clipboard Sync Paused"
                        : syncStatus.connectedClients > 0
                        ? `${syncStatus.connectedClients} Android ${syncStatus.connectedClients === 1 ? "phone" : "phones"} connected`
                        : "Ready on local Wi-Fi"}
                    </div>
                    <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                      {syncStatus.lanIp
                        ? `${syncStatus.pcName} • ${syncStatus.lanIp}:${syncStatus.port}`
                        : "No active Wi-Fi/LAN IP detected"}
                    </div>
                  </div>
                </div>
                <label className="inline-flex items-center gap-2 cursor-pointer select-none">
                  <span style={{ color: "var(--text-secondary)" }}>
                    {syncStatus.enabled ? "Sync On" : "Sync Off"}
                  </span>
                  <input
                    type="checkbox"
                    checked={syncStatus.enabled}
                    onChange={async (e) => {
                      const updated = await clipApi.setSyncEnabled(e.target.checked);
                      setSyncStatus(updated);
                    }}
                    className="accent-cyan-500 w-4 h-4 cursor-pointer"
                  />
                </label>
              </div>
            )}

            {pairingError && (
              <p className="text-xs" style={{ color: "var(--danger)" }}>
                {pairingError}
              </p>
            )}

            {pairingQrUrl && (
              <div className="pt-2 flex flex-col items-start gap-2">
                <div className="p-3 rounded-xl bg-white inline-block shadow-sm">
                  <img
                    src={pairingQrUrl}
                    alt="Chaos Suite Pairing QR Code"
                    className="w-52 h-52 block"
                  />
                </div>
                <p className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                  Keep this private — it contains your Gemini API key and Wi-Fi sync token. Click "Hide QR Code" when done.
                </p>
              </div>
            )}
          </section>

          <div className="voice-scope">
            <VoiceSettingsView
              activeTab={voiceTab}
              onTabChange={setVoiceTab}
              onApiKeyChange={() => {}}
            />
          </div>
        </div>
      )}

      {tab === "data" && (
        <section
          className="rounded-xl p-5 border space-y-3"
          style={{
            background: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <h2 className="text-sm font-semibold">Data & Migration</h2>
          <div
            className="flex items-center gap-2 text-xs"
            style={{ color: "var(--text-secondary)" }}
          >
            <FolderOpen className="w-4 h-4" />
            <code
              className="px-2 py-0.5 rounded"
              style={{ background: "var(--bg-elevated)" }}
            >
              {dataDir || "%LOCALAPPDATA%\\ChaosSuite"}
            </code>
          </div>
          <button
            onClick={runImport}
            className="inline-flex items-center gap-2 px-3 py-1.5 rounded-lg text-xs font-medium border cursor-pointer"
            style={{
              background: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <Download className="w-3.5 h-3.5" />
            Import Data from WinClip / Windowsnip / GeminiFlow
          </button>
          {importStatus && (
            <ul
              className="text-xs space-y-0.5 pl-5 list-disc"
              style={{ color: "var(--ok)" }}
            >
              {importStatus.messages.map((m, i) => (
                <li key={i}>{m}</li>
              ))}
            </ul>
          )}
        </section>
      )}
    </div>
  );
}
