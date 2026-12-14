import { useEffect, useState } from "react";
import {
  LayoutGrid,
  ClipboardList,
  Camera,
  Mic,
  FileText,
  Settings,
  Wifi,
} from "lucide-react";
import logoUrl from "../assets/logo.png";
import { suiteApi, type SuiteSettings } from "../lib/suiteApi";
import {
  checkForAppUpdate,
  downloadAndInstallUpdate,
  type UpdateCheckResult,
} from "../lib/updater";
import { OverviewPage } from "./OverviewPage";
import { SettingsPage } from "./SettingsPage";
import ClipPalette from "../clip/ClipPalette";
import { HistoryHub } from "../snip/windows/HistoryHub";
import { NetworkView } from "../net/NetworkView";
import { DictationView } from "../voice/routes/Dictation";
import { Notes } from "../voice/routes/Notes";
import {
  api as voiceApi,
  onStatus as onVoiceStatus,
  type Settings as VoiceSettings,
  type StatusEvent as VoiceStatusEvent,
} from "../voice/lib/api";
import { useWindowHotkeys } from "../voice/lib/useWindowHotkeys";
import "../voice/voice-theme.css";

export type HubSection =
  | "overview"
  | "clipboard"
  | "screenshots"
  | "dictation"
  | "notes"
  | "network"
  | "settings";

export function HubLayout() {
  const [section, setSection] = useState<HubSection>("overview");
  const [settings, setSettings] = useState<SuiteSettings | null>(null);
  const [voiceSettings, setVoiceSettings] = useState<VoiceSettings | null>(null);
  const [voiceStatus, setVoiceStatus] = useState<VoiceStatusEvent>({
    state: "idle",
    detail: null,
    partial: null,
  });
  const [hasVoiceKey, setHasVoiceKey] = useState<boolean | null>(null);
  const [voiceWarning, setVoiceWarning] = useState<string | null>(null);
  const [availableUpdate, setAvailableUpdate] = useState<UpdateCheckResult | null>(null);
  const [updatingApp, setUpdatingApp] = useState(false);

  const voiceDictating =
    voiceStatus.state === "arming" || voiceStatus.state === "recording";

  useWindowHotkeys(
    settings?.modules.voice ? voiceSettings : null,
    voiceDictating
  );

  const loadSettings = () => {
    suiteApi.getSettings().then(setSettings).catch(() => {});
  };

  useEffect(() => {
    loadSettings();
    voiceApi.getSettings().then(setVoiceSettings).catch(() => {});
    voiceApi.getState().then(setVoiceStatus).catch(() => {});
    voiceApi.hasApiKey().then(setHasVoiceKey).catch(() => setHasVoiceKey(false));
    voiceApi.getStartupWarning().then(setVoiceWarning).catch(() => {});
    // Silently check for app updates once on startup
    checkForAppUpdate()
      .then((res) => {
        if (res.available) setAvailableUpdate(res);
      })
      .catch(() => {});
    const unlisten = onVoiceStatus(setVoiceStatus);
    return () => {
      unlisten.then((fn) => fn()).catch(() => {});
    };
  }, []);

  const updateSettings = async (next: SuiteSettings) => {
    const saved = await suiteApi.saveSettings(next);
    setSettings(saved);
  };

  const navItems: {
    id: HubSection;
    label: string;
    icon: typeof LayoutGrid;
    color: string;
    visible: boolean;
  }[] = [
    { id: "overview", label: "Overview", icon: LayoutGrid, color: "var(--accent)", visible: true },
    {
      id: "clipboard",
      label: "Clipboard",
      icon: ClipboardList,
      color: "var(--accent)",
      visible: settings?.modules.clip ?? true,
    },
    {
      id: "screenshots",
      label: "Screenshots",
      icon: Camera,
      color: "var(--accent-orange)",
      visible: settings?.modules.snip ?? true,
    },
    {
      id: "dictation",
      label: "Dictation",
      icon: Mic,
      color: "var(--accent-pink)",
      visible: settings?.modules.voice ?? true,
    },
    {
      id: "notes",
      label: "Voice Notes",
      icon: FileText,
      color: "var(--accent-pink)",
      visible: settings?.modules.voice ?? true,
    },
    {
      id: "network",
      label: "Network",
      icon: Wifi,
      color: "var(--accent-violet)",
      visible: settings?.modules.net ?? true,
    },
    { id: "settings", label: "Settings", icon: Settings, color: "var(--accent)", visible: true },
  ];

  return (
    <div
      className="h-screen w-screen flex overflow-hidden"
      style={{
        background: "var(--bg-app)",
        color: "var(--text-primary)",
      }}
    >
      {/* Sidebar */}
      <aside
        className="w-56 shrink-0 flex flex-col border-r p-3 gap-1"
        style={{
          background: "var(--bg-surface)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <div className="flex items-center gap-2.5 px-2.5 py-2.5 mb-2">
          <img
            src={logoUrl}
            alt="Chaos Suite"
            className="w-9 h-9 rounded-lg object-contain shrink-0 shadow-sm"
          />
          <div>
            <div className="text-sm font-bold leading-tight bg-gradient-to-r from-pink-500 via-orange-400 to-cyan-400 bg-clip-text text-transparent">
              Chaos Suite
            </div>
            <div
              className="text-[11px]"
              style={{ color: "var(--text-muted)" }}
            >
              Desktop Utility Toolkit
            </div>
          </div>
        </div>

        <nav className="flex-1 flex flex-col gap-1">
          {navItems
            .filter((item) => item.visible)
            .map((item) => {
              const Icon = item.icon;
              const active = section === item.id;
              return (
                <button
                  key={item.id}
                  onClick={() => setSection(item.id)}
                  className="flex items-center gap-2.5 px-3 py-2 rounded-lg text-sm font-medium transition-colors text-left cursor-pointer border"
                  style={{
                    background: active ? "var(--bg-selected)" : "transparent",
                    borderColor: active ? "var(--border-strong)" : "transparent",
                    color: active
                      ? "var(--text-primary)"
                      : "var(--text-secondary)",
                  }}
                >
                  <Icon
                    className="w-4 h-4 shrink-0"
                    style={{
                      color: active ? item.color : "var(--text-muted)",
                    }}
                  />
                  <span>{item.label}</span>
                </button>
              );
            })}
        </nav>

        <div
          className="px-2.5 py-2 text-[11px] rounded-lg border"
          style={{
            borderColor: "var(--border-subtle)",
            color: "var(--text-muted)",
          }}
        >
          Runs quietly in your system tray when closed.
        </div>
      </aside>

      {/* Main Content */}
      <main className="flex-1 min-w-0 h-full overflow-auto">
        {availableUpdate?.available && availableUpdate.update && (
          <div
            className="mx-6 mt-4 rounded-xl p-3 border flex items-center justify-between text-xs"
            style={{
              background: "var(--accent-soft)",
              borderColor: "var(--accent)",
            }}
          >
            <span>
              <strong>Chaos Suite v{availableUpdate.version}</strong> is
              available.
            </span>
            <div className="flex items-center gap-2">
              <button
                disabled={updatingApp}
                onClick={async () => {
                  if (!availableUpdate.update) return;
                  setUpdatingApp(true);
                  try {
                    await downloadAndInstallUpdate(availableUpdate.update);
                  } catch {
                    setUpdatingApp(false);
                  }
                }}
                className="px-3 py-1 rounded-lg font-medium text-white cursor-pointer disabled:opacity-50"
                style={{ background: "var(--accent)" }}
              >
                {updatingApp ? "Updating…" : "Update & Restart"}
              </button>
              <button
                onClick={() => setAvailableUpdate(null)}
                className="px-2 py-1 rounded-lg cursor-pointer"
                style={{ color: "var(--text-secondary)" }}
              >
                Later
              </button>
            </div>
          </div>
        )}
        {settings?.modules.voice && voiceWarning && (
          <div
            className="mx-6 mt-4 rounded-xl p-3.5 border flex items-center justify-between text-xs"
            style={{
              background: "var(--warn-soft)",
              borderColor: "var(--warn)",
            }}
          >
            <span>{voiceWarning}</span>
            <button
              onClick={() => {
                voiceApi.dismissStartupWarning().catch(() => {});
                setVoiceWarning(null);
              }}
              className="px-2.5 py-1 rounded-lg font-medium cursor-pointer"
              style={{ background: "var(--bg-elevated)" }}
            >
              Dismiss
            </button>
          </div>
        )}
        {section === "overview" && settings && (
          <OverviewPage
            settings={settings}
            onUpdateSettings={updateSettings}
            onNavigate={setSection}
          />
        )}
        {section === "clipboard" && (
          <div className="h-full w-full">
            <ClipPalette embedded />
          </div>
        )}
        {section === "screenshots" && <HistoryHub />}
        {section === "dictation" && (
          <div className="voice-scope p-6 max-w-4xl mx-auto space-y-5">
            <div>
              <h1 className="text-2xl font-semibold tracking-tight">Dictation</h1>
              <p className="text-sm mt-1" style={{ color: "var(--text-secondary)" }}>
                Hold your dictation hotkey anywhere in Windows to speak and paste directly into the active app.
              </p>
            </div>
            {hasVoiceKey === false && (
              <div
                className="mb-4 rounded-xl p-3.5 border flex items-center justify-between text-xs"
                style={{
                  background: "var(--warn-soft)",
                  borderColor: "var(--warn)",
                }}
              >
                <span>
                  <strong>No Gemini API key set.</strong> Add one in Settings →
                  Voice & API Key to enable dictation.
                </span>
                <button
                  onClick={() => setSection("settings")}
                  className="px-3 py-1 rounded-lg font-medium text-white cursor-pointer"
                  style={{ background: "var(--accent)" }}
                >
                  Open Settings
                </button>
              </div>
            )}
            <DictationView
              settings={voiceSettings}
              onOpenVocabulary={() => setSection("settings")}
            />
          </div>
        )}
        {section === "notes" && (
          <div className="voice-scope p-6 max-w-5xl mx-auto space-y-5">
            <div>
              <h1 className="text-2xl font-semibold tracking-tight">Voice Notes</h1>
              <p className="text-sm mt-1" style={{ color: "var(--text-secondary)" }}>
                Recorded voice notes and phone calls with automatic summaries and action-item checklists.
              </p>
            </div>
            <Notes />
          </div>
        )}
        {section === "network" && <NetworkView />}
        {section === "settings" && settings && (
          <SettingsPage settings={settings} onUpdateSettings={updateSettings} />
        )}
      </main>
    </div>
  );
}
