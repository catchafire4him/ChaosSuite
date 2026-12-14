import React, { useEffect, useMemo, useState } from "react";
import hljs from "highlight.js";
import {
  Copy,
  Pin,
  Trash2,
  ExternalLink,
  Download,
  ScanText,
  Layers,
  Maximize2,
  Check,
  Wand2,
  FolderOpen,
  Sparkles,
  Pencil,
} from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { save } from "@tauri-apps/plugin-dialog";
import clsx from "clsx";
import { api, formatBytes, useClipImageUrl } from "../lib/api";
import { api as snipApi } from "../../snip/lib/tauri";
import {
  parseColorFormats,
  QUICK_TRANSFORMS,
  stripTrackingParams,
} from "../lib/transforms";
import type { Clip, Collection } from "../types";

interface PreviewPaneProps {
  clip: Clip | null;
  collections: Collection[];
  onPaste: (clip: Clip, plainText?: boolean, textOverride?: string) => void;
  onCopyOnly: (clip: Clip, plainText?: boolean, textOverride?: string) => void;
  onTogglePin: (clip: Clip) => void;
  onAssignCollection: (clip: Clip, collectionId: number | null) => void;
  onDelete: (clip: Clip) => void;
  onPushToStack: (clip: Clip) => void;
  onOpenQuickLook: (clip: Clip) => void;
  onClipUpdated: (clip: Clip) => void;
}

export const PreviewPane: React.FC<PreviewPaneProps> = ({
  clip,
  collections,
  onPaste,
  onCopyOnly,
  onTogglePin,
  onAssignCollection,
  onDelete,
  onPushToStack,
  onOpenQuickLook,
  onClipUpdated,
}) => {
  const [transformedText, setTransformedText] = useState<string | null>(null);
  const [activeTransformId, setActiveTransformId] = useState<string | null>(null);
  const [ocrRunning, setOcrRunning] = useState(false);
  const [copiedFeedback, setCopiedFeedback] = useState<string | null>(null);

  useEffect(() => {
    setTransformedText(null);
    setActiveTransformId(null);
  }, [clip?.id]);

  const highlightedCode = useMemo(() => {
    if (!clip || clip.clip_type !== "code") return "";
    const text = transformedText ?? clip.content_text ?? "";
    try {
      return hljs.highlightAuto(text.slice(0, 12000)).value;
    } catch {
      return text;
    }
  }, [clip, transformedText]);

  const colorInfo = useMemo(() => {
    if (!clip || clip.clip_type !== "color" || !clip.content_text) return null;
    return parseColorFormats(clip.content_text);
  }, [clip]);

  const fileList = useMemo<string[]>(() => {
    if (!clip || clip.clip_type !== "files" || !clip.file_paths_json) return [];
    try {
      return JSON.parse(clip.file_paths_json);
    } catch {
      return [];
    }
  }, [clip]);

  const fullImageUrl = useClipImageUrl(
    clip && clip.clip_type === "image" ? clip.id : null,
    false
  );

  if (!clip) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center text-[var(--text-muted)] p-6">
        <Sparkles className="w-8 h-8 mb-2 opacity-30" />
        <p className="text-sm">Select a clip to preview</p>
      </div>
    );
  }

  const triggerCopied = (label: string) => {
    setCopiedFeedback(label);
    setTimeout(() => setCopiedFeedback(null), 1400);
  };

  const handleSaveImage = async () => {
    const dest = await save({
      defaultPath: `winclip-${clip.id}.png`,
      filters: [{ name: "PNG Image", extensions: ["png"] }],
    });
    if (dest) {
      await api.saveImageAs(clip.id, dest);
      triggerCopied("Saved!");
    }
  };

  const handleRunOcr = async () => {
    setOcrRunning(true);
    try {
      const updated = await api.runOcrOnClip(clip.id);
      if (updated) onClipUpdated(updated);
    } finally {
      setOcrRunning(false);
    }
  };

  const displayText = transformedText ?? clip.content_text ?? "";
  const isTextLike = ["text", "html", "code", "link"].includes(clip.clip_type);

  return (
    <div className="flex-1 flex flex-col min-w-0 h-full overflow-hidden">
      {/* Main preview content */}
      <div className="flex-1 overflow-y-auto p-4 space-y-3">
        {/* IMAGE PREVIEW */}
        {clip.clip_type === "image" && fullImageUrl && (
          <div className="space-y-3">
            <div className="relative group rounded-xl border border-[var(--border-subtle)] bg-black/30 p-3 flex items-center justify-center min-h-[200px]">
              <img
                src={fullImageUrl}
                alt="Clip preview"
                className="max-w-full max-h-[260px] object-contain rounded-lg cursor-zoom-in"
                onClick={() => onOpenQuickLook(clip)}
              />
              <button
                onClick={() => onOpenQuickLook(clip)}
                className="absolute top-2.5 right-2.5 p-1.5 rounded-lg bg-black/60 text-white opacity-0 group-hover:opacity-100 transition"
                title="Expand Quick Look (Space)"
              >
                <Maximize2 className="w-4 h-4" />
              </button>
            </div>

            <div className="flex items-center justify-between text-xs text-[var(--text-secondary)]">
              <span>
                {clip.image_width} × {clip.image_height} px • {formatBytes(clip.image_size_bytes)}
              </span>
              <div className="flex items-center gap-1.5">
                {clip.image_path && (
                  <button
                    onClick={() => snipApi.openEditorForFile(clip.image_path!)}
                    className="flex items-center gap-1 px-2.5 py-1 rounded-md bg-cyan-500/15 hover:bg-cyan-500/25 text-cyan-300 transition"
                    title="Annotate in Markup Editor"
                  >
                    <Pencil className="w-3.5 h-3.5" />
                    Annotate
                  </button>
                )}
                <button
                  onClick={handleSaveImage}
                  className="flex items-center gap-1 px-2.5 py-1 rounded-md bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-[var(--text-primary)] transition"
                >
                  <Download className="w-3.5 h-3.5" />
                  Save PNG
                </button>
                <button
                  onClick={handleRunOcr}
                  disabled={ocrRunning}
                  className="flex items-center gap-1 px-2.5 py-1 rounded-md bg-emerald-500/15 hover:bg-emerald-500/25 text-emerald-300 transition disabled:opacity-50"
                >
                  <ScanText className="w-3.5 h-3.5" />
                  {ocrRunning ? "Scanning..." : clip.ocr_text ? "Re-run OCR" : "Extract Text"}
                </button>
              </div>
            </div>

            {clip.ocr_text && (
              <div
                className="rounded-lg border p-3 space-y-2"
                style={{
                  borderColor: "var(--border-subtle)",
                  backgroundColor: "var(--bg-elevated)",
                }}
              >
                <div className="flex items-center justify-between">
                  <span className="text-[11px] font-medium uppercase tracking-wider text-emerald-400 flex items-center gap-1">
                    <ScanText className="w-3.5 h-3.5" />
                    Extracted OCR Text
                  </span>
                  <button
                    onClick={() => {
                      onCopyOnly(clip, true, clip.ocr_text ?? "");
                      triggerCopied("OCR Copied");
                    }}
                    className="text-xs px-2 py-0.5 rounded bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-[var(--text-primary)] transition"
                  >
                    Copy OCR Text
                  </button>
                </div>
                <pre
                  className="text-xs whitespace-pre-wrap break-words font-sans max-h-36 overflow-y-auto"
                  style={{ color: "var(--text-primary)" }}
                >
                  {clip.ocr_text}
                </pre>
              </div>
            )}
          </div>
        )}

        {/* COLOR PREVIEW */}
        {clip.clip_type === "color" && colorInfo && (
          <div className="space-y-3">
            <div
              className="h-36 rounded-xl border border-[var(--border-strong)] flex items-end p-4 shadow-inner"
              style={{ backgroundColor: colorInfo.hex }}
            >
              <span
                className={clsx(
                  "text-xl font-mono font-bold tracking-wide",
                  colorInfo.isLight ? "text-zinc-900" : "text-white"
                )}
              >
                {colorInfo.hex}
              </span>
            </div>
            <div className="grid grid-cols-1 gap-2">
              {[
                { label: "HEX", value: colorInfo.hex },
                { label: "RGB", value: colorInfo.rgb },
                { label: "HSL", value: colorInfo.hsl },
              ].map((fmt) => (
                <button
                  key={fmt.label}
                  onClick={() => {
                    onCopyOnly(clip, true, fmt.value);
                    triggerCopied(`${fmt.label} Copied`);
                  }}
                  className="flex items-center justify-between px-3 py-2 rounded-lg border hover:bg-[var(--bg-elevated)] transition text-xs"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <span className="text-[var(--text-secondary)] font-medium">{fmt.label}</span>
                  <span className="font-mono" style={{ color: "var(--text-primary)" }}>
                    {fmt.value}
                  </span>
                </button>
              ))}
            </div>
          </div>
        )}

        {/* LINK PREVIEW */}
        {clip.clip_type === "link" && clip.content_text && (
          <div className="space-y-3">
            <div
              className="rounded-xl border p-4 space-y-2"
              style={{
                borderColor: "var(--border-subtle)",
                backgroundColor: "var(--bg-elevated)",
              }}
            >
              <div className="text-xs font-mono text-cyan-400 break-all">
                {displayText}
              </div>
              <div className="flex items-center gap-2 pt-2">
                <button
                  onClick={() => openUrl(displayText)}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-cyan-500 hover:bg-cyan-600 text-white text-xs font-medium transition"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                  Open in Browser
                </button>
                <button
                  onClick={() => {
                    const clean = stripTrackingParams(clip.content_text ?? "");
                    setTransformedText(clean);
                    setActiveTransformId("strip-tracking");
                    onCopyOnly(clip, true, clean);
                    triggerCopied("Clean URL Copied");
                  }}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-[var(--text-primary)] text-xs transition"
                >
                  <Wand2 className="w-3.5 h-3.5" />
                  Copy Clean URL
                </button>
              </div>
            </div>
          </div>
        )}

        {/* FILES PREVIEW */}
        {clip.clip_type === "files" && (
          <div className="space-y-2">
            <div className="text-xs font-medium text-[var(--text-secondary)]">
              {fileList.length} {fileList.length === 1 ? "file" : "files"} copied
            </div>
            <div className="space-y-1.5">
              {fileList.map((filePath) => (
                <div
                  key={filePath}
                  className="flex items-center gap-2 px-3 py-2 rounded-lg border text-xs font-mono break-all"
                  style={{
                    borderColor: "var(--border-subtle)",
                    backgroundColor: "var(--bg-elevated)",
                    color: "var(--text-primary)",
                  }}
                >
                  <FolderOpen className="w-4 h-4 shrink-0 text-amber-400" />
                  <span>{filePath}</span>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* CODE PREVIEW */}
        {clip.clip_type === "code" && (
          <pre
            className="rounded-xl border p-3.5 text-xs font-mono overflow-x-auto leading-relaxed select-text"
            style={{
              borderColor: "var(--border-subtle)",
              backgroundColor: "var(--bg-elevated)",
              color: "var(--text-primary)",
            }}
          >
            <code
              className="hljs"
              dangerouslySetInnerHTML={{ __html: highlightedCode }}
            />
          </pre>
        )}

        {/* TEXT / HTML PREVIEW */}
        {(clip.clip_type === "text" || clip.clip_type === "html") && (
          <div
            className="rounded-xl border p-3.5 text-xs leading-relaxed whitespace-pre-wrap break-words select-text"
            style={{
              borderColor: "var(--border-subtle)",
              backgroundColor: "var(--bg-elevated)",
              color: "var(--text-primary)",
            }}
          >
            {displayText}
          </div>
        )}

        {/* QUICK TRANSFORMS BAR */}
        {isTextLike && clip.content_text && (
          <div className="space-y-1.5 pt-1">
            <div className="flex items-center justify-between">
              <span className="text-[11px] uppercase tracking-wider text-[var(--text-muted)] flex items-center gap-1">
                <Wand2 className="w-3 h-3" />
                Quick Transforms
              </span>
              {transformedText !== null && (
                <button
                  onClick={() => {
                    setTransformedText(null);
                    setActiveTransformId(null);
                  }}
                  className="text-[11px] text-cyan-400 hover:underline"
                >
                  Reset
                </button>
              )}
            </div>
            <div className="flex flex-wrap gap-1">
              {QUICK_TRANSFORMS.map((t) => (
                <button
                  key={t.id}
                  onClick={() => {
                    const next = t.apply(clip.content_text ?? "");
                    setTransformedText(next);
                    setActiveTransformId(t.id);
                  }}
                  className={clsx(
                    "px-2 py-0.5 rounded text-[11px] transition border",
                    activeTransformId === t.id
                      ? "bg-cyan-500/20 text-cyan-300 border-cyan-500/40"
                      : "text-[var(--text-secondary)] border-white/8 hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)]"
                  )}
                >
                  {t.label}
                </button>
              ))}
            </div>
          </div>
        )}
      </div>

      {/* Footer metadata + action bar */}
      <div
        className="px-4 py-2.5 border-t flex items-center justify-between gap-2 text-xs"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <div className="flex items-center gap-1.5">
          <button
            onClick={() => onPaste(clip, false, transformedText ?? undefined)}
            className="px-3 py-1.5 rounded-md bg-cyan-500 hover:bg-cyan-600 text-white font-medium transition flex items-center gap-1.5"
            title="Paste into previous window (Enter)"
          >
            Paste
            <kbd className="text-[10px] opacity-80 font-mono">↵</kbd>
          </button>

          {isTextLike && (
            <button
              onClick={() => onPaste(clip, true, transformedText ?? undefined)}
              className="px-2.5 py-1.5 rounded-md bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-[var(--text-primary)] transition"
              title="Paste as Plain Text (Shift+Enter)"
            >
              Plain
            </button>
          )}

          <button
            onClick={() => {
              onCopyOnly(clip, false, transformedText ?? undefined);
              triggerCopied("Copied!");
            }}
            className="p-1.5 rounded-md bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-[var(--text-secondary)] transition"
            title="Copy to clipboard without pasting (Ctrl+C)"
          >
            {copiedFeedback ? (
              <Check className="w-3.5 h-3.5 text-emerald-400" />
            ) : (
              <Copy className="w-3.5 h-3.5" />
            )}
          </button>
          {copiedFeedback && (
            <span className="text-[11px] text-emerald-400 font-medium">
              {copiedFeedback}
            </span>
          )}
        </div>

        <div className="flex items-center gap-1.5">
          <select
            value={clip.collection_id ?? ""}
            onChange={(e) =>
              onAssignCollection(
                clip,
                e.target.value ? Number(e.target.value) : null
              )
            }
            className="text-[11px] rounded-md px-2 py-1 border bg-transparent outline-none max-w-[115px]"
            style={{
              borderColor: "var(--border-subtle)",
              color: "var(--text-secondary)",
            }}
            title="Assign to Pinboard / Collection"
          >
            <option value="" className="bg-[#101320] text-[var(--text-primary)]">
              No Pinboard
            </option>
            {collections.map((c) => (
              <option key={c.id} value={c.id} className="bg-[#101320] text-[var(--text-primary)]">
                {c.name}
              </option>
            ))}
          </select>

          <button
            onClick={() => onPushToStack(clip)}
            className="p-1.5 rounded-md text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] hover:text-violet-300 transition"
            title="Add to Paste Stack"
          >
            <Layers className="w-3.5 h-3.5" />
          </button>

          <button
            onClick={() => onTogglePin(clip)}
            className={clsx(
              "p-1.5 rounded-md transition",
              clip.is_pinned
                ? "text-amber-400 bg-amber-500/15"
                : "text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)]"
            )}
            title="Pin / Unpin (Ctrl+P)"
          >
            <Pin className="w-3.5 h-3.5" />
          </button>

          <button
            onClick={() => onDelete(clip)}
            className="p-1.5 rounded-md text-[var(--text-secondary)] hover:bg-red-500/15 hover:text-red-400 transition"
            title="Delete clip (Del)"
          >
            <Trash2 className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>
    </div>
  );
};
