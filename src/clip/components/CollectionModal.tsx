import React, { useState } from "react";
import { Plus, Trash2, X } from "lucide-react";
import type { Collection } from "../types";

interface CollectionModalProps {
  open: boolean;
  collections: Collection[];
  onClose: () => void;
  onCreate: (name: string, color: string) => Promise<void>;
  onDelete: (id: number) => Promise<void>;
}

const COLORS = [
  "#3B82F6",
  "#10B981",
  "#F59E0B",
  "#EF4444",
  "#8B5CF6",
  "#EC4899",
  "#06B6D4",
];

export const CollectionModal: React.FC<CollectionModalProps> = ({
  open,
  collections,
  onClose,
  onCreate,
  onDelete,
}) => {
  const [name, setName] = useState("");
  const [color, setColor] = useState(COLORS[0]);

  if (!open) return null;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return;
    await onCreate(name.trim(), color);
    setName("");
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/60 backdrop-blur-xs flex items-center justify-center p-4">
      <div
        className="w-full max-w-md rounded-xl border shadow-2xl overflow-hidden"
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
            Pinboards / Collections
          </h2>
          <button
            onClick={onClose}
            className="p-1 rounded-md text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)]"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-4 space-y-4">
          <form onSubmit={handleSubmit} className="space-y-3">
            <div className="flex gap-2">
              <input
                type="text"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="New pinboard name (e.g., Snippets, Work)"
                className="flex-1 px-3 py-1.5 rounded-lg border bg-transparent text-xs outline-none focus:border-cyan-500"
                style={{
                  borderColor: "var(--border-strong)",
                  color: "var(--text-primary)",
                }}
              />
              <button
                type="submit"
                className="flex items-center gap-1 px-3 py-1.5 rounded-lg bg-cyan-500 hover:bg-cyan-600 text-white text-xs font-medium transition"
              >
                <Plus className="w-3.5 h-3.5" />
                Add
              </button>
            </div>
            <div className="flex items-center gap-2">
              {COLORS.map((c) => (
                <button
                  key={c}
                  type="button"
                  onClick={() => setColor(c)}
                  className="w-5 h-5 rounded-full transition transform"
                  style={{
                    backgroundColor: c,
                    outline: color === c ? "2px solid white" : "none",
                    outlineOffset: "2px",
                  }}
                />
              ))}
            </div>
          </form>

          <div className="space-y-1.5 max-h-52 overflow-y-auto">
            {collections.length === 0 ? (
              <p className="text-xs text-[var(--text-muted)] text-center py-4">
                No pinboards yet. Create one above to organize reusable clips.
              </p>
            ) : (
              collections.map((col) => (
                <div
                  key={col.id}
                  className="flex items-center justify-between px-3 py-2 rounded-lg border text-xs"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <div className="flex items-center gap-2">
                    <span
                      className="w-2.5 h-2.5 rounded-full"
                      style={{ backgroundColor: col.color }}
                    />
                    <span style={{ color: "var(--text-primary)" }}>{col.name}</span>
                  </div>
                  <button
                    onClick={() => onDelete(col.id)}
                    className="p-1 rounded text-[var(--text-secondary)] hover:bg-red-500/15 hover:text-red-400 transition"
                    title="Delete pinboard"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              ))
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
