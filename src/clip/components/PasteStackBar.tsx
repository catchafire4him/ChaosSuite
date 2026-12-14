import React from "react";
import { Layers, Play, Trash2, X } from "lucide-react";
import type { PasteStackMode, PasteStackSnapshot } from "../types";

interface PasteStackBarProps {
  stack: PasteStackSnapshot;
  onPasteNext: () => void;
  onModeChange: (mode: PasteStackMode) => void;
  onClear: () => void;
  onDisable: () => void;
}

export const PasteStackBar: React.FC<PasteStackBarProps> = ({
  stack,
  onPasteNext,
  onModeChange,
  onClear,
  onDisable,
}) => {
  if (!stack.enabled) return null;

  return (
    <div
      className="px-4 py-2 border-b flex items-center justify-between gap-2 bg-violet-500/10 text-xs"
      style={{ borderColor: "var(--border-subtle)" }}
    >
      <div className="flex items-center gap-2 text-violet-300">
        <Layers className="w-3.5 h-3.5" />
        <span className="font-medium">Paste Stack Active</span>
        <span className="px-1.5 py-0.5 rounded bg-violet-500/20 text-[11px]">
          {stack.clip_ids.length} queued
        </span>
      </div>

      <div className="flex items-center gap-1.5">
        <button
          onClick={() => onModeChange(stack.mode === "fifo" ? "lifo" : "fifo")}
          className="px-2 py-0.5 rounded bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-[var(--text-primary)] uppercase text-[10px] font-mono transition"
          title="Switch between FIFO (oldest first) and LIFO (newest first)"
        >
          {stack.mode}
        </button>

        <button
          onClick={onPasteNext}
          disabled={stack.clip_ids.length === 0}
          className="flex items-center gap-1 px-2.5 py-1 rounded bg-violet-500 hover:bg-violet-600 text-white font-medium disabled:opacity-40 transition"
        >
          <Play className="w-3 h-3" />
          Paste Next
        </button>

        <button
          onClick={onClear}
          disabled={stack.clip_ids.length === 0}
          className="p-1 rounded text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)] disabled:opacity-30 transition"
          title="Clear queue"
        >
          <Trash2 className="w-3.5 h-3.5" />
        </button>

        <button
          onClick={onDisable}
          className="p-1 rounded text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)] transition"
          title="Exit Paste Stack mode"
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>
    </div>
  );
};
