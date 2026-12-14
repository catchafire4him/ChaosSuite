import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Copy, Pencil, X } from "lucide-react";
import { api } from "../lib/tauri";

export function PinWindow({ captureId }: { captureId: string }) {
  const [imgUrl, setImgUrl] = useState("");
  const [opacity, setOpacity] = useState(1);

  useEffect(() => {
    if (!captureId) return;
    let url = "";
    api.getCaptureImageUrl(captureId).then((u) => {
      url = u;
      setImgUrl(u);
    });

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") getCurrentWindow().close();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      if (url) URL.revokeObjectURL(url);
    };
  }, [captureId]);

  return (
    <div
      className="relative w-screen h-screen rounded-xl overflow-hidden border-2 border-indigo-400/70 shadow-2xl group bg-transparent"
      style={{ opacity }}
      onWheel={(e) => {
        if (e.altKey) {
          e.preventDefault();
          setOpacity((o) => Math.min(1, Math.max(0.25, o - e.deltaY * 0.0008)));
        }
      }}
    >
      {/* Scrollable full-width image area (no pillarbox bars) */}
      <div
        className="w-full h-full overflow-y-auto overflow-x-hidden"
        onMouseDown={(e) => {
          // Allow dragging anywhere except on the scrollbar or hover toolbar
          const isScrollbar = e.clientX > e.currentTarget.clientWidth - 10;
          if (
            e.button === 0 &&
            !isScrollbar &&
            !(e.target as HTMLElement).closest("[data-pin-bar='true']")
          ) {
            getCurrentWindow().startDragging();
          }
        }}
      >
        {imgUrl && (
          <img
            src={imgUrl}
            alt="Pinned capture"
            draggable={false}
            className="w-full h-auto block pointer-events-none select-none"
          />
        )}
      </div>

      {/* Subtle hover controls */}
      <div
        data-pin-bar="true"
        className="fixed top-2 right-3 opacity-0 group-hover:opacity-100 transition glass-pill rounded-xl px-2 py-1 flex items-center gap-1.5 z-50"
      >
        <input
          type="range"
          min={0.3}
          max={1}
          step={0.05}
          value={opacity}
          onChange={(e) => setOpacity(Number(e.target.value))}
          title="Opacity (or Alt+Scroll)"
          className="w-14 accent-indigo-400 cursor-pointer"
        />
        <button
          onClick={() => api.copyCaptureToClipboard(captureId)}
          title="Copy"
          className="p-1 rounded-lg hover:bg-white/15 text-zinc-200"
        >
          <Copy className="w-3.5 h-3.5" />
        </button>
        <button
          onClick={() => api.openEditor(captureId)}
          title="Markup"
          className="p-1 rounded-lg hover:bg-white/15 text-zinc-200"
        >
          <Pencil className="w-3.5 h-3.5" />
        </button>
        <button
          onClick={() => getCurrentWindow().close()}
          title="Close (Esc)"
          className="p-1 rounded-lg hover:bg-red-500/30 text-zinc-200"
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>
    </div>
  );
}
