import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { save } from "@tauri-apps/plugin-dialog";
import {
  Check,
  Download,
  FileText,
  Pencil,
  Pin,
  ScrollText,
  X,
} from "lucide-react";
import { api, CaptureItem } from "../lib/tauri";

export function CornerToast({ captureId }: { captureId: string }) {
  const [item, setItem] = useState<CaptureItem | null>(null);
  const [thumbUrl, setThumbUrl] = useState<string>("");
  const [hovered, setHovered] = useState(false);
  const [progress, setProgress] = useState(100);
  const [statusMsg, setStatusMsg] = useState<string>("Copied to clipboard");
  const [busyOcr, setBusyOcr] = useState(false);

  useEffect(() => {
    if (!captureId) return;
    let url = "";
    (async () => {
      try {
        const [meta, tUrl] = await Promise.all([
          api.getCaptureMeta(captureId),
          api.getCaptureThumbUrl(captureId),
        ]);
        setItem(meta);
        url = tUrl;
        setThumbUrl(tUrl);
      } catch {
        getCurrentWindow().close();
      }
    })();
    return () => {
      if (url) URL.revokeObjectURL(url);
    };
  }, [captureId]);

  useEffect(() => {
    const durationMs = 6000;
    const stepMs = 50;
    const timer = setInterval(() => {
      if (hovered || busyOcr) return;
      setProgress((prev) => {
        const next = prev - (stepMs / durationMs) * 100;
        if (next <= 0) {
          clearInterval(timer);
          getCurrentWindow().close();
          return 0;
        }
        return next;
      });
    }, stepMs);
    return () => clearInterval(timer);
  }, [hovered, busyOcr]);

  const handleSave = async () => {
    if (!item) return;
    setHovered(true);
    const path = await save({
      defaultPath: `Windowsnip_${item.id.slice(0, 8)}.png`,
      filters: [
        { name: "PNG Image", extensions: ["png"] },
        { name: "JPEG Image", extensions: ["jpg", "jpeg"] },
        { name: "WebP Image", extensions: ["webp"] },
      ],
    });
    if (path) {
      await api.saveCaptureToPath(item.id, path);
      setStatusMsg("Saved to disk");
    }
  };

  const handleOcr = async () => {
    if (!item || busyOcr) return;
    setBusyOcr(true);
    setStatusMsg("Extracting text...");
    try {
      const text = await api.runOcr(item.id);
      if (text.trim()) {
        setStatusMsg(`Copied ${text.trim().length} chars`);
      } else {
        setStatusMsg("No text detected");
      }
    } catch {
      setStatusMsg("OCR unavailable");
    } finally {
      setBusyOcr(false);
    }
  };

  return (
    <div
      className="w-full h-full p-2 flex items-end justify-end"
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
    >
      <div className="w-full glass-panel rounded-2xl overflow-hidden animate-slide-up flex flex-col">
        {/* Top bar */}
        <div className="flex items-center justify-between px-3 pt-2.5 pb-1.5">
          <div className="flex items-center gap-1.5 text-[11px] font-medium text-emerald-400">
            <Check className="w-3.5 h-3.5" />
            <span>{statusMsg}</span>
          </div>
          <div className="flex items-center gap-2">
            {item && (
              <span className="text-[10px] font-mono text-[var(--text-secondary)]">
                {item.width}×{item.height}
              </span>
            )}
            <button
              onClick={() => getCurrentWindow().close()}
              className="p-0.5 rounded-lg text-[var(--text-secondary)] hover:text-white hover:bg-[var(--bg-elevated)] transition"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        {/* Preview thumbnail */}
        <div
          onClick={() => item && api.openEditor(item.id)}
          className="relative mx-3 h-24 rounded-xl bg-[var(--bg-app)]/70 border border-[var(--border-subtle)] overflow-hidden cursor-pointer group flex items-center justify-center"
        >
          {thumbUrl && (
            <img
              src={thumbUrl}
              alt="Capture preview"
              className="max-w-full max-h-full object-contain transition group-hover:scale-[1.02]"
            />
          )}
          {item?.is_scrolling && (
            <span className="absolute top-1.5 left-1.5 px-2 py-0.5 rounded-md bg-cyan-500/90 text-zinc-950 text-[10px] font-semibold">
              Long Scroll
            </span>
          )}
        </div>

        {/* Quick actions */}
        <div className="grid grid-cols-5 gap-1 px-3 py-2.5">
          <button
            disabled={!item?.source_rect}
            onClick={() => item && api.startScrollFromCapture(item.id)}
            title="Scroll Capture (Android-style)"
            className="flex flex-col items-center justify-center gap-0.5 py-1.5 rounded-xl bg-cyan-500/20 hover:bg-cyan-500/35 text-cyan-300 disabled:opacity-35 transition text-[10px] font-medium"
          >
            <ScrollText className="w-3.5 h-3.5" />
            Scroll
          </button>

          <button
            onClick={() => item && api.openEditor(item.id)}
            title="Markup & Annotate"
            className="flex flex-col items-center justify-center gap-0.5 py-1.5 rounded-xl bg-cyan-500/20 hover:bg-[var(--accent-hover)]/35 text-indigo-300 transition text-[10px] font-medium"
          >
            <Pencil className="w-3.5 h-3.5" />
            Markup
          </button>

          <button
            onClick={handleOcr}
            title="Extract Text (OCR)"
            className="flex flex-col items-center justify-center gap-0.5 py-1.5 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-[var(--text-primary)] transition text-[10px] font-medium"
          >
            <FileText className="w-3.5 h-3.5" />
            OCR
          </button>

          <button
            onClick={() => item && api.openPin(item.id)}
            title="Pin to Screen"
            className="flex flex-col items-center justify-center gap-0.5 py-1.5 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-[var(--text-primary)] transition text-[10px] font-medium"
          >
            <Pin className="w-3.5 h-3.5" />
            Pin
          </button>

          <button
            onClick={handleSave}
            title="Save As..."
            className="flex flex-col items-center justify-center gap-0.5 py-1.5 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-[var(--text-primary)] transition text-[10px] font-medium"
          >
            <Download className="w-3.5 h-3.5" />
            Save
          </button>
        </div>

        {/* Auto-dismiss progress bar */}
        <div className="h-0.5 w-full bg-[var(--bg-elevated)]">
          <div
            className="h-full bg-gradient-to-r from-pink-500 via-orange-400 to-cyan-400 transition-[width] duration-75"
            style={{ width: `${progress}%` }}
          />
        </div>
      </div>
    </div>
  );
}
