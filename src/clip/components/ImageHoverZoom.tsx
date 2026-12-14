import React from "react";
import { formatBytes, useClipImageUrl } from "../lib/api";
import type { Clip } from "../types";

interface ImageHoverZoomProps {
  clip: Clip | null;
  anchorRect: DOMRect | null;
}

export const ImageHoverZoom: React.FC<ImageHoverZoomProps> = ({ clip, anchorRect }) => {
  const imgUrl = useClipImageUrl(
    clip && clip.clip_type === "image" && anchorRect ? clip.id : null,
    false
  );
  if (!clip || clip.clip_type !== "image" || !anchorRect || !imgUrl) return null;

  const popupWidth = 420;
  const popupMaxHeight = 360;
  const margin = 12;

  const left = Math.min(
    anchorRect.right + margin,
    window.innerWidth - popupWidth - margin
  );
  const top = Math.max(
    margin,
    Math.min(anchorRect.top - 40, window.innerHeight - popupMaxHeight - margin)
  );

  return (
    <div
      className="fixed z-50 pointer-events-none rounded-xl border shadow-2xl overflow-hidden transition-opacity duration-150"
      style={{
        left,
        top,
        width: popupWidth,
        backgroundColor: "var(--bg-elevated)",
        borderColor: "var(--border-strong)",
      }}
    >
      <div className="p-2 flex items-center justify-center bg-black/30 max-h-[300px] overflow-hidden">
        <img
          src={imgUrl}
          alt="Clipboard image preview"
          className="max-w-full max-h-[284px] object-contain rounded-lg"
        />
      </div>
      <div
        className="flex items-center justify-between px-3 py-1.5 text-[11px] border-t"
        style={{
          borderColor: "var(--border-subtle)",
          color: "var(--text-secondary)",
        }}
      >
        <span>
          {clip.image_width && clip.image_height
            ? `${clip.image_width} × ${clip.image_height} px`
            : "Image"}
        </span>
        <span>{formatBytes(clip.image_size_bytes)}</span>
      </div>
    </div>
  );
};
