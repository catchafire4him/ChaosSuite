import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "./lib/api";
import type {
  AppSettings,
  Clip,
  Collection,
  PasteStackMode,
  PasteStackSnapshot,
} from "./types";
import { SearchHeader } from "./components/SearchHeader";
import { ClipList } from "./components/ClipList";
import { PreviewPane } from "./components/PreviewPane";
import { PasteStackBar } from "./components/PasteStackBar";
import { CollectionModal } from "./components/CollectionModal";
import { SettingsModal } from "./components/SettingsModal";
import { QuickLookModal } from "./components/QuickLookModal";

const DEFAULT_SETTINGS: AppSettings = {
  hotkey: "Ctrl+Backquote",
  paste_stack_hotkey: "Ctrl+Shift+V",
  max_history: 1000,
  ocr_enabled: true,
  launch_at_startup: false,
  theme: "dark",
  ignored_apps: [],
};

export default function ClipPalette({ embedded = false }: { embedded?: boolean }) {
  const searchInputRef = useRef<HTMLInputElement | null>(null);

  const [clips, setClips] = useState<Clip[]>([]);
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [search, setSearch] = useState("");
  const [activeType, setActiveType] = useState("all");
  const [pinnedOnly, setPinnedOnly] = useState(false);
  const [sourceApps, setSourceApps] = useState<string[]>([]);
  const [activeSourceApp, setActiveSourceApp] = useState("all");
  const [collections, setCollections] = useState<Collection[]>([]);
  const [activeCollectionId, setActiveCollectionId] = useState<number | null>(null);

  const [capturePaused, setCapturePaused] = useState(false);
  const [windowPinned, setWindowPinned] = useState(false);
  const [pasteStack, setPasteStack] = useState<PasteStackSnapshot>({
    enabled: false,
    mode: "fifo",
    clip_ids: [],
  });
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);

  const [settingsOpen, setSettingsOpen] = useState(false);
  const [collectionModalOpen, setCollectionModalOpen] = useState(false);
  const [quickLookClip, setQuickLookClip] = useState<Clip | null>(null);

  const fetchClips = useCallback(async () => {
    try {
      const list = await api.listClips({
        search: search || undefined,
        clip_type: activeType === "all" ? undefined : activeType,
        source_app: activeSourceApp === "all" ? undefined : activeSourceApp,
        collection_id: activeCollectionId,
        pinned_only: pinnedOnly || undefined,
        limit: 150,
      });
      setClips(list);
      setSelectedIndex((prev) => (list.length === 0 ? 0 : Math.min(prev, list.length - 1)));
    } catch (err) {
      console.error("Failed to fetch clips:", err);
    }
  }, [search, activeType, activeSourceApp, activeCollectionId, pinnedOnly]);

  const refreshMeta = useCallback(async () => {
    try {
      const [apps, cols, stack, paused, loadedSettings] = await Promise.all([
        api.getSourceApps(),
        api.listCollections(),
        api.getPasteStack(),
        api.getCapturePaused(),
        api.getSettings(),
      ]);
      setSourceApps(apps);
      setCollections(cols);
      setPasteStack(stack);
      setCapturePaused(paused);
      setSettings(loadedSettings);
    } catch (err) {
      console.error("Failed to load metadata:", err);
    }
  }, []);

  useEffect(() => {
    fetchClips();
  }, [fetchClips]);

  useEffect(() => {
    refreshMeta();
  }, [refreshMeta]);

  // Apply theme
  useEffect(() => {
    const root = document.documentElement;
    const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
    const useLight =
      settings.theme === "light" || (settings.theme === "system" && !prefersDark);
    root.classList.toggle("light", useLight);
    root.classList.toggle("dark", !useLight);
  }, [settings.theme]);

  // Subscribe to Tauri backend events
  useEffect(() => {
    const unsubs: Array<() => void> = [];

    listen<Clip>("clip-added", () => {
      fetchClips();
      api.getSourceApps().then(setSourceApps).catch(() => {});
    }).then((u) => unsubs.push(u));

    listen<Clip>("clip-updated", (event) => {
      setClips((prev) =>
        prev.map((c) => (c.id === event.payload.id ? event.payload : c))
      );
    }).then((u) => unsubs.push(u));

    listen("palette-opened", () => {
      fetchClips();
      setSelectedIndex(0);
      setTimeout(() => searchInputRef.current?.focus(), 20);
    }).then((u) => unsubs.push(u));

    listen<PasteStackSnapshot>("paste-stack-updated", (event) => {
      setPasteStack(event.payload);
    }).then((u) => unsubs.push(u));

    listen<boolean>("capture-paused-changed", (event) => {
      setCapturePaused(event.payload);
    }).then((u) => unsubs.push(u));

    listen("open-settings", () => {
      setSettingsOpen(true);
    }).then((u) => unsubs.push(u));

    return () => {
      unsubs.forEach((u) => u());
    };
  }, [fetchClips]);

  const selectedClip = clips[selectedIndex] ?? null;

  const handlePasteClip = useCallback(
    async (clip: Clip, plainText = false, textOverride?: string) => {
      await api.pasteClip(clip.id, plainText, textOverride);
    },
    []
  );

  const handleCopyOnly = useCallback(
    async (clip: Clip, plainText = false, textOverride?: string) => {
      await api.copyOnly(clip.id, plainText, textOverride);
    },
    []
  );

  const handleTogglePin = useCallback(
    async (clip: Clip) => {
      await api.togglePin(clip.id);
      fetchClips();
    },
    [fetchClips]
  );

  const handleDelete = useCallback(
    async (clip: Clip) => {
      await api.deleteClip(clip.id);
      fetchClips();
    },
    [fetchClips]
  );

  // Global keyboard shortcuts inside the palette
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (settingsOpen || collectionModalOpen) {
        if (e.ctrlKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        searchInputRef.current?.focus();
        searchInputRef.current?.select();
        return;
      }

      if (e.key === "Escape") {
          setSettingsOpen(false);
          setCollectionModalOpen(false);
        }
        return;
      }

      if (quickLookClip) {
        if (e.key === "Escape" || e.key === " ") {
          e.preventDefault();
          setQuickLookClip(null);
        }
        return;
      }

      if (e.ctrlKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        searchInputRef.current?.focus();
        searchInputRef.current?.select();
        return;
      }

      if (e.key === "Escape") {
        e.preventDefault();
        if (search) {
          setSearch("");
        } else if (!embedded) {
          api.hideWindow();
        }
        return;
      }

      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSelectedIndex((prev) => Math.min(prev + 1, Math.max(0, clips.length - 1)));
        return;
      }

      if (e.key === "ArrowUp") {
        e.preventDefault();
        setSelectedIndex((prev) => Math.max(prev - 1, 0));
        return;
      }

      if (e.key === "Enter" && selectedClip) {
        e.preventDefault();
        handlePasteClip(selectedClip, e.shiftKey);
        return;
      }

      if (e.ctrlKey && e.key >= "1" && e.key <= "9") {
        const idx = Number(e.key) - 1;
        if (clips[idx]) {
          e.preventDefault();
          handlePasteClip(clips[idx], e.shiftKey);
        }
        return;
      }

      if (e.ctrlKey && e.key.toLowerCase() === "p" && selectedClip) {
        e.preventDefault();
        handleTogglePin(selectedClip);
        return;
      }

      if (e.ctrlKey && e.key.toLowerCase() === "c" && selectedClip) {
        const sel = window.getSelection()?.toString();
        if (!sel) {
          e.preventDefault();
          handleCopyOnly(selectedClip, false);
        }
        return;
      }

      if (
        e.key === "Delete" &&
        selectedClip &&
        document.activeElement !== searchInputRef.current
      ) {
        e.preventDefault();
        handleDelete(selectedClip);
        return;
      }

      if (
        e.key === " " &&
        selectedClip &&
        document.activeElement !== searchInputRef.current
      ) {
        e.preventDefault();
        setQuickLookClip(selectedClip);
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    clips,
    selectedClip,
    search,
    settingsOpen,
    collectionModalOpen,
    quickLookClip,
    handlePasteClip,
    handleCopyOnly,
    handleTogglePin,
    handleDelete,
  ]);

  return (
    <div
      className={
        embedded
          ? "h-full w-full flex flex-col overflow-hidden"
          : "h-screen w-screen rounded-2xl border shadow-2xl flex flex-col overflow-hidden"
      }
      style={{
        backgroundColor: embedded ? "var(--bg-app)" : "var(--bg-surface)",
        borderColor: embedded ? "transparent" : "rgba(6, 182, 212, 0.4)",
        color: "var(--text-primary)",
      }}
    >
      {!embedded && (
        <div className="h-[2px] w-full shrink-0 bg-gradient-to-r from-pink-500 via-orange-400 to-cyan-400" />
      )}
      <SearchHeader
        embedded={embedded}
        searchInputRef={searchInputRef}
        search={search}
        onSearchChange={setSearch}
        resultCount={clips.length}
        activeType={activeType}
        onTypeChange={setActiveType}
        pinnedOnly={pinnedOnly}
        onPinnedOnlyChange={setPinnedOnly}
        sourceApps={sourceApps}
        activeSourceApp={activeSourceApp}
        onSourceAppChange={setActiveSourceApp}
        collections={collections}
        activeCollectionId={activeCollectionId}
        onCollectionChange={setActiveCollectionId}
        onOpenCollectionModal={() => setCollectionModalOpen(true)}
        capturePaused={capturePaused}
        onToggleCapturePaused={async () => {
          const next = await api.setCapturePaused(!capturePaused);
          setCapturePaused(next);
        }}
        pasteStack={pasteStack}
        onTogglePasteStack={async () => {
          const snap = await api.setPasteStackEnabled(!pasteStack.enabled);
          setPasteStack(snap);
        }}
        windowPinned={windowPinned}
        onToggleWindowPinned={async () => {
          const next = await api.setWindowPinned(!windowPinned);
          setWindowPinned(next);
        }}
        onOpenSettings={() => setSettingsOpen(true)}
      />

      <PasteStackBar
        stack={pasteStack}
        onPasteNext={() => api.pasteNextFromStack().then(setPasteStack)}
        onModeChange={(mode: PasteStackMode) =>
          api.setPasteStackMode(mode).then(setPasteStack)
        }
        onClear={() => api.clearPasteStack().then(setPasteStack)}
        onDisable={() => api.setPasteStackEnabled(false).then(setPasteStack)}
      />

      <div className="flex-1 flex min-h-0 overflow-hidden">
        <ClipList
          clips={clips}
          selectedIndex={selectedIndex}
          onSelectIndex={setSelectedIndex}
          onPasteClip={handlePasteClip}
        />

        <PreviewPane
          clip={selectedClip}
          collections={collections}
          onPaste={handlePasteClip}
          onCopyOnly={handleCopyOnly}
          onTogglePin={handleTogglePin}
          onAssignCollection={async (clip, colId) => {
            const updated = await api.assignCollection(clip.id, colId);
            if (updated) {
              setClips((prev) =>
                prev.map((c) => (c.id === updated.id ? updated : c))
              );
            }
          }}
          onDelete={handleDelete}
          onPushToStack={async (clip) => {
            const snap = await api.pushToPasteStack(clip.id);
            setPasteStack(snap);
          }}
          onOpenQuickLook={setQuickLookClip}
          onClipUpdated={(updated) =>
            setClips((prev) =>
              prev.map((c) => (c.id === updated.id ? updated : c))
            )
          }
        />
      </div>

      {/* Bottom status hint bar */}
      <div
        className="px-4 py-1.5 border-t flex items-center justify-between text-[10px]"
        style={{
          borderColor: "var(--border-subtle)",
          color: "var(--text-muted)",
          backgroundColor: "var(--bg-surface)",
        }}
      >
        <div className="flex items-center gap-3">
          <span>⌃F Search</span>
          <span>↑↓ Navigate</span>
          <span>↵ Paste</span>
          <span>⇧↵ Plain Text</span>
          <span>⌃1-9 Quick Paste</span>
          <span>⌃P Pin</span>
          {!embedded && <span>Esc Close</span>}
        </div>
        <span>{clips.length} clips</span>
      </div>

      <CollectionModal
        open={collectionModalOpen}
        collections={collections}
        onClose={() => setCollectionModalOpen(false)}
        onCreate={async (name, color) => {
          await api.createCollection(name, color);
          const cols = await api.listCollections();
          setCollections(cols);
        }}
        onDelete={async (id) => {
          await api.deleteCollection(id);
          if (activeCollectionId === id) setActiveCollectionId(null);
          const cols = await api.listCollections();
          setCollections(cols);
          fetchClips();
        }}
      />

      <SettingsModal
        open={settingsOpen}
        settings={settings}
        onClose={() => setSettingsOpen(false)}
        onSave={async (next) => {
          const saved = await api.updateSettings(next);
          setSettings(saved);
        }}
        onClearHistory={async () => {
          await api.clearHistory();
          fetchClips();
        }}
      />

      <QuickLookModal
        clip={quickLookClip}
        onClose={() => setQuickLookClip(null)}
      />
    </div>
  );
}
