import React, { useState } from "react";
import {
  FileText,
  Image as ImageIcon,
  Link2,
  Code2,
  FolderOpen,
  Pin,
  ScanText,
  FileCode2,
} from "lucide-react";
import clsx from "clsx";
import { formatRelativeTime, useClipImageUrl } from "../lib/api";

function ClipThumb({ clipId }: { clipId: number }) {
  const thumbUrl = useClipImageUrl(clipId, true);
  if (!thumbUrl) {
    return (
      <div className="w-11 h-11 rounded-md overflow-hidden border border-[var(--border-subtle)] bg-black/30 flex items-center justify-center">
        <ImageIcon className="w-4 h-4 text-cyan-400/70" />
      </div>
    );
  }
  return (
    <div className="w-11 h-11 rounded-md overflow-hidden border border-[var(--border-subtle)] bg-black/30 flex items-center justify-center">
      <img
        src={thumbUrl}
        alt=""
        className="w-full h-full object-cover"
        loading="lazy"
      />
    </div>
  );
}
import type { Clip } from "../types";
import { ImageHoverZoom } from "./ImageHoverZoom";

interface ClipListProps {
  clips: Clip[];
  selectedIndex: number;
  onSelectIndex: (idx: number) => void;
  onPasteClip: (clip: Clip, plainText?: boolean) => void;
}

export const ClipList: React.FC<ClipListProps> = ({
  clips,
  selectedIndex,
  onSelectIndex,
  onPasteClip,
}) => {
  const [hoveredImage, setHoveredImage] = useState<{
    clip: Clip;
    rect: DOMRect;
  } | null>(null);

  if (clips.length === 0) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center p-6 text-center text-[var(--text-muted)]">
        <FileText className="w-8 h-8 mb-2 opacity-40" />
        <p className="text-sm font-medium">No clips found</p>
        <p className="text-xs mt-1 opacity-75">
          Copy anything with Ctrl+C and it will appear here automatically.
        </p>
      </div>
    );
  }

  return (
    <div
      className="w-[44%] min-w-[300px] border-r overflow-y-auto p-2 space-y-1"
      style={{ borderColor: "var(--border-subtle)" }}
      onMouseLeave={() => setHoveredImage(null)}
    >
      {clips.map((clip, idx) => {
        const isSelected = idx === selectedIndex;
        const hasImage = clip.clip_type === "image" && Boolean(clip.thumb_path || clip.image_path);

        return (
          <div
            key={clip.id}
            onClick={() => onSelectIndex(idx)}
            onDoubleClick={() => onPasteClip(clip, false)}
            onMouseEnter={(e) => {
              if (clip.clip_type === "image") {
                setHoveredImage({
                  clip,
                  rect: e.currentTarget.getBoundingClientRect(),
                });
              } else {
                setHoveredImage(null);
              }
            }}
            className={clsx(
              "group flex items-start gap-2.5 p-2 rounded-lg cursor-pointer transition-colors relative",
              isSelected ? "ring-1 ring-cyan-500/50" : "hover:bg-white/5"
            )}
            style={{
              backgroundColor: isSelected ? "var(--bg-selected)" : undefined,
            }}
          >
            {/* Leading visual indicator */}
            <div className="shrink-0 mt-0.5">
              {hasImage ? (
                <ClipThumb clipId={clip.id} />
              ) : clip.clip_type === "color" && clip.content_text ? (
                <div
                  className="w-8 h-8 rounded-md border border-white/20 shadow-inner"
                  style={{ backgroundColor: clip.content_text.trim() }}
                />
              ) : (
                <div className="w-8 h-8 rounded-md bg-white/6 flex items-center justify-center text-[var(--text-secondary)]">
                  {clip.clip_type === "link" && <Link2 className="w-4 h-4 text-cyan-400" />}
                  {clip.clip_type === "code" && <Code2 className="w-4 h-4 text-emerald-400" />}
                  {clip.clip_type === "html" && <FileCode2 className="w-4 h-4 text-orange-400" />}
                  {clip.clip_type === "files" && <FolderOpen className="w-4 h-4 text-amber-400" />}
                  {clip.clip_type === "image" && <ImageIcon className="w-4 h-4 text-purple-400" />}
                  {clip.clip_type === "text" && <FileText className="w-4 h-4 text-[var(--text-secondary)]" />}
                </div>
              )}
            </div>

            {/* Text preview & metadata */}
            <div className="flex-1 min-w-0">
              <div
                className="text-xs font-medium line-clamp-2 break-words leading-snug"
                style={{ color: "var(--text-primary)" }}
              >
                {clip.clip_type === "image"
                  ? clip.ocr_text?.trim()
                    ? clip.ocr_text.trim()
                    : `Image ${clip.image_width ?? ""}×${clip.image_height ?? ""}`
                  : clip.content_text?.trim() || "(Empty clip)"}
              </div>

              <div className="flex items-center gap-1.5 mt-1 text-[10px] text-[var(--text-muted)]">
                {clip.source_app && (
                  <span className="px-1.5 py-0.2 rounded bg-white/6 text-[var(--text-secondary)] truncate max-w-[95px]">
                    {clip.source_app}
                  </span>
                )}
                <span>{formatRelativeTime(clip.updated_at)}</span>
                {clip.ocr_text && clip.clip_type === "image" && (
                  <span
                    className="inline-flex items-center gap-0.5 text-emerald-400"
                    title="OCR text indexed"
                  >
                    <ScanText className="w-2.5 h-2.5" />
                    OCR
                  </span>
                )}
                {clip.is_pinned && (
                  <Pin className="w-2.5 h-2.5 text-amber-400 fill-amber-400 ml-auto" />
                )}
                {idx < 9 && (
                  <span className="ml-auto opacity-45 font-mono">⌃{idx + 1}</span>
                )}
              </div>
            </div>
          </div>
        );
      })}

      <ImageHoverZoom
        clip={hoveredImage?.clip ?? null}
        anchorRect={hoveredImage?.rect ?? null}
      />
    </div>
  );
};
