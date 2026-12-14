import React from "react";
import {
  Search,
  X,
  Settings,
  PauseCircle,
  PlayCircle,
  Layers,
  Pin,
  Plus,
  Image as ImageIcon,
  Link2,
  Code2,
  Palette,
  FileText,
  FolderOpen,
  Sparkles,
} from "lucide-react";
import clsx from "clsx";
import type { Collection, PasteStackSnapshot } from "../types";

interface SearchHeaderProps {
  searchInputRef: React.RefObject<HTMLInputElement | null>;
  search: string;
  onSearchChange: (val: string) => void;
  activeType: string;
  onTypeChange: (val: string) => void;
  pinnedOnly: boolean;
  onPinnedOnlyChange: (val: boolean) => void;
  sourceApps: string[];
  activeSourceApp: string;
  onSourceAppChange: (val: string) => void;
  collections: Collection[];
  activeCollectionId: number | null;
  onCollectionChange: (id: number | null) => void;
  onOpenCollectionModal: () => void;
  capturePaused: boolean;
  onToggleCapturePaused: () => void;
  pasteStack: PasteStackSnapshot;
  onTogglePasteStack: () => void;
  windowPinned: boolean;
  onToggleWindowPinned: () => void;
  onOpenSettings: () => void;
}

const FILTER_PILLS = [
  { id: "all", label: "All", icon: Sparkles },
  { id: "image", label: "Images", icon: ImageIcon },
  { id: "link", label: "Links", icon: Link2 },
  { id: "code", label: "Code", icon: Code2 },
  { id: "color", label: "Colors", icon: Palette },
  { id: "files", label: "Files", icon: FolderOpen },
  { id: "text", label: "Text", icon: FileText },
];

export const SearchHeader: React.FC<SearchHeaderProps> = ({
  searchInputRef,
  search,
  onSearchChange,
  activeType,
  onTypeChange,
  pinnedOnly,
  onPinnedOnlyChange,
  sourceApps,
  activeSourceApp,
  onSourceAppChange,
  collections,
  activeCollectionId,
  onCollectionChange,
  onOpenCollectionModal,
  capturePaused,
  onToggleCapturePaused,
  pasteStack,
  onTogglePasteStack,
  windowPinned,
  onToggleWindowPinned,
  onOpenSettings,
}) => {
  return (
    <div
      className="flex flex-col border-b"
      style={{ borderColor: "var(--border-subtle)" }}
    >
      {/* Top draggable search bar */}
      <div
        data-tauri-drag-region
        className="flex items-center gap-2.5 px-4 py-3"
      >
        <Search className="w-4 h-4 shrink-0 text-blue-400" />
        <input
          ref={searchInputRef}
          type="text"
          value={search}
          onChange={(e) => onSearchChange(e.target.value)}
          placeholder="Search clipboard history, OCR image text, apps..."
          className="flex-1 bg-transparent text-sm outline-none placeholder:text-[var(--text-muted)]"
          style={{ color: "var(--text-primary)" }}
        />
        {search && (
          <button
            onClick={() => onSearchChange("")}
            className="p-1 rounded-md hover:bg-[var(--bg-elevated)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition"
            title="Clear search"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        )}

        {/* Quick controls */}
        <div className="flex items-center gap-1 pl-2 border-l" style={{ borderColor: "var(--border-subtle)" }}>
          <button
            onClick={onTogglePasteStack}
            className={clsx(
              "flex items-center gap-1 px-2 py-1 rounded-md text-xs font-medium transition",
              pasteStack.enabled
                ? "bg-violet-500/20 text-violet-300 ring-1 ring-violet-500/40"
                : "text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)]"
            )}
            title="Toggle Paste Stack (sequential paste queue)"
          >
            <Layers className="w-3.5 h-3.5" />
            {pasteStack.enabled && (
              <span>{pasteStack.clip_ids.length}</span>
            )}
          </button>

          <button
            onClick={onToggleCapturePaused}
            className={clsx(
              "flex items-center gap-1 px-2 py-1 rounded-md text-xs font-medium transition",
              capturePaused
                ? "bg-amber-500/20 text-amber-300 ring-1 ring-amber-500/40"
                : "text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)]"
            )}
            title={capturePaused ? "Capture Paused (Incognito) — Click to resume" : "Pause Capture (Incognito)"}
          >
            {capturePaused ? (
              <>
                <PlayCircle className="w-3.5 h-3.5" />
                <span>Paused</span>
              </>
            ) : (
              <PauseCircle className="w-3.5 h-3.5" />
            )}
          </button>

          <button
            onClick={onToggleWindowPinned}
            className={clsx(
              "p-1.5 rounded-md transition",
              windowPinned
                ? "bg-blue-500/20 text-blue-400"
                : "text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)]"
            )}
            title={windowPinned ? "Window pinned open" : "Pin window open"}
          >
            <Pin className="w-3.5 h-3.5" />
          </button>

          <button
            onClick={onOpenSettings}
            className="p-1.5 rounded-md text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)] transition"
            title="Settings"
          >
            <Settings className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      {/* Filter pills & Source App dropdown */}
      <div className="flex items-center justify-between gap-2 px-4 pb-2.5 overflow-x-auto">
        <div className="flex items-center gap-1">
          {FILTER_PILLS.map((pill) => {
            const Icon = pill.icon;
            const active = !pinnedOnly && activeCollectionId === null && activeType === pill.id;
            return (
              <button
                key={pill.id}
                onClick={() => {
                  onPinnedOnlyChange(false);
                  onCollectionChange(null);
                  onTypeChange(pill.id);
                }}
                className={clsx(
                  "flex items-center gap-1 px-2.5 py-1 rounded-full text-xs font-medium transition whitespace-nowrap",
                  active
                    ? "bg-blue-500 text-white shadow-sm"
                    : "text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)]"
                )}
              >
                <Icon className="w-3 h-3" />
                {pill.label}
              </button>
            );
          })}

          <button
            onClick={() => {
              onCollectionChange(null);
              onTypeChange("all");
              onPinnedOnlyChange(!pinnedOnly);
            }}
            className={clsx(
              "flex items-center gap-1 px-2.5 py-1 rounded-full text-xs font-medium transition whitespace-nowrap",
              pinnedOnly
                ? "bg-amber-500 text-white shadow-sm"
                : "text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)]"
            )}
          >
            <Pin className="w-3 h-3" />
            Pinned
          </button>
        </div>

        {/* Source App filter */}
        <select
          value={activeSourceApp}
          onChange={(e) => onSourceAppChange(e.target.value)}
          className="text-xs rounded-md px-2 py-1 outline-none border bg-transparent cursor-pointer"
          style={{
            borderColor: "var(--border-subtle)",
            color: "var(--text-secondary)",
          }}
          title="Filter by source application"
        >
          <option value="all" className="bg-zinc-900 text-[var(--text-primary)]">
            All Apps
          </option>
          {sourceApps.map((app) => (
            <option key={app} value={app} className="bg-zinc-900 text-[var(--text-primary)]">
              {app}
            </option>
          ))}
        </select>
      </div>

      {/* Pinboards / Collections bar */}
      <div className="flex items-center gap-1.5 px-4 pb-2 overflow-x-auto">
        <span className="text-[11px] uppercase tracking-wider text-[var(--text-muted)] mr-1">
          Pinboards:
        </span>
        <button
          onClick={() => onCollectionChange(null)}
          className={clsx(
            "px-2 py-0.5 rounded text-xs transition whitespace-nowrap",
            activeCollectionId === null
              ? "bg-white/12 text-white font-medium"
              : "text-[var(--text-secondary)] hover:bg-white/6 hover:text-[var(--text-primary)]"
          )}
        >
          History
        </button>
        {collections.map((col) => (
          <button
            key={col.id}
            onClick={() => {
              onPinnedOnlyChange(false);
              onTypeChange("all");
              onCollectionChange(col.id);
            }}
            className={clsx(
              "flex items-center gap-1.5 px-2 py-0.5 rounded text-xs transition whitespace-nowrap",
              activeCollectionId === col.id
                ? "bg-white/15 text-white font-medium"
                : "text-[var(--text-secondary)] hover:bg-white/6 hover:text-[var(--text-primary)]"
            )}
          >
            <span
              className="w-2 h-2 rounded-full shrink-0"
              style={{ backgroundColor: col.color }}
            />
            {col.name}
          </button>
        ))}
        <button
          onClick={onOpenCollectionModal}
          className="flex items-center gap-0.5 px-1.5 py-0.5 rounded text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)] transition"
          title="Manage Pinboards / Collections"
        >
          <Plus className="w-3 h-3" />
          New
        </button>
      </div>
    </div>
  );
};
