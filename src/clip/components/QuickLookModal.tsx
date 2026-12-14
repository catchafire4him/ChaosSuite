import React from "react";
import { X } from "lucide-react";
import { formatBytes, useClipImageUrl } from "../lib/api";
import type { Clip } from "../types";

interface QuickLookModalProps {
  clip: Clip | null;
  onClose: () => void;
}

export const QuickLookModal: React.FC<QuickLookModalProps> = ({ clip, onClose }) => {
  const imgUrl = useClipImageUrl(
    clip && clip.clip_type === "image" ? clip.id : null,
    false
  );
  if (!clip) return null;

  return (
    <div
      className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-6"
      onClick={onClose}
    >
      <div
        className="relative max-w-[90%] max-h-[90%] rounded-xl border shadow-2xl overflow-hidden flex flex-col"
        style={{
          backgroundColor: "var(--bg-surface)",
          borderColor: "var(--border-strong)",
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          className="flex items-center justify-between px-4 py-2.5 border-b text-xs"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <span className="font-medium" style={{ color: "var(--text-primary)" }}>
            Quick Look {clip.source_app ? `• ${clip.source_app}` : ""}
          </span>
          <button
            onClick={onClose}
            className="p-1 rounded-md text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)]"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-4 overflow-auto flex items-center justify-center">
          {imgUrl ? (
            <img
              src={imgUrl}
              alt="Quick Look"
              className="max-w-full max-h-[70vh] object-contain rounded-lg"
            />
          ) : (
            <pre
              className="text-xs whitespace-pre-wrap break-words font-mono max-w-2xl select-text"
              style={{ color: "var(--text-primary)" }}
            >
              {clip.content_text}
            </pre>
          )}
        </div>

        {clip.clip_type === "image" && (
          <div
            className="px-4 py-2 border-t text-[11px] text-[var(--text-secondary)] flex justify-between"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <span>
              {clip.image_width} × {clip.image_height} px
            </span>
            <span>{formatBytes(clip.image_size_bytes)}</span>
          </div>
        )}
      </div>
    </div>
  );
};
