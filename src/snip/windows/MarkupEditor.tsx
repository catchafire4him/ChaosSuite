import React, { useEffect, useRef, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import {
  ArrowUpRight,
  Check,
  Circle,
  Copy,
  Crop,
  Download,
  EyeOff,
  FileText,
  Hash,
  Highlighter,
  Minus,
  MousePointer2,
  Pencil,
  Pin,
  Redo2,
  Square,
  Trash2,
  Type,
  Undo2,
  X,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { api, CaptureItem } from "../lib/tauri";

type Tool =
  | "select"
  | "pen"
  | "highlighter"
  | "arrow"
  | "line"
  | "rect"
  | "ellipse"
  | "text"
  | "blur"
  | "callout"
  | "crop";

interface Annotation {
  id: string;
  tool: Exclude<Tool, "select" | "crop">;
  color: string;
  strokeWidth: number;
  points?: { x: number; y: number }[];
  x1?: number;
  y1?: number;
  x2?: number;
  y2?: number;
  text?: string;
  number?: number;
}

const COLORS = [
  "#ef4444",
  "#f97316",
  "#eab308",
  "#22c55e",
  "#06b6d4",
  "#6366f1",
  "#ec4899",
  "#ffffff",
  "#18181b",
];

const WIDTHS = [2, 4, 7, 12];

export function MarkupEditor({ captureId }: { captureId: string }) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const imgRef = useRef<HTMLImageElement | null>(null);
  const containerRef = useRef<HTMLDivElement | null>(null);

  const [item, setItem] = useState<CaptureItem | null>(null);
  const [imgSize, setImgSize] = useState<{ w: number; h: number }>({ w: 0, h: 0 });
  const [tool, setTool] = useState<Tool>("arrow");
  const [color, setColor] = useState<string>("#ef4444");
  const [strokeWidth, setStrokeWidth] = useState<number>(4);
  const [zoom, setZoom] = useState<number>(1);
  const [annotations, setAnnotations] = useState<Annotation[]>([]);
  const [redoStack, setRedoStack] = useState<Annotation[][]>([]);
  const [activeAnn, setActiveAnn] = useState<Annotation | null>(null);
  const [cropRect, setCropRect] = useState<{ x: number; y: number; w: number; h: number } | null>(null);
  const [calloutCounter, setCalloutCounter] = useState<number>(1);
  const [copiedFeedback, setCopiedFeedback] = useState<string | null>(null);
  const [ocrText, setOcrText] = useState<string | null>(null);
  const [ocrBusy, setOcrBusy] = useState<boolean>(false);

  // Load capture
  useEffect(() => {
    if (!captureId) return;
    let url = "";
    (async () => {
      try {
        const [meta, imgUrl] = await Promise.all([
          api.getCaptureMeta(captureId),
          api.getCaptureImageUrl(captureId),
        ]);
        setItem(meta);
        url = imgUrl;
        const img = new Image();
        img.onload = () => {
          imgRef.current = img;
          setImgSize({ w: img.width, h: img.height });
          // Fit nicely inside viewport (for tall scrolling screenshots, fit width)
          if (containerRef.current) {
            const cw = containerRef.current.clientWidth - 64;
            const ch = containerRef.current.clientHeight - 64;
            const fitW = cw / img.width;
            const fitH = ch / img.height;
            const initialZoom = img.height > img.width * 1.8 ? Math.min(1, fitW) : Math.min(1, fitW, fitH);
            setZoom(Math.max(0.15, Number(initialZoom.toFixed(2))));
          }
        };
        img.src = imgUrl;
      } catch {
        // ignore
      }
    })();
    return () => {
      if (url) URL.revokeObjectURL(url);
    };
  }, [captureId]);

  const showFeedback = (msg: string) => {
    setCopiedFeedback(msg);
    setTimeout(() => setCopiedFeedback(null), 2000);
  };

  const renderToCanvas = (
    ctx: CanvasRenderingContext2D,
    img: HTMLImageElement,
    list: Annotation[],
    includeCropOverlay: boolean
  ) => {
    ctx.clearRect(0, 0, img.width, img.height);
    ctx.drawImage(img, 0, 0);

    for (const ann of list) {
      ctx.save();
      ctx.strokeStyle = ann.color;
      ctx.fillStyle = ann.color;
      ctx.lineWidth = ann.strokeWidth;
      ctx.lineCap = "round";
      ctx.lineJoin = "round";

      if (ann.tool === "pen" && ann.points && ann.points.length > 1) {
        ctx.beginPath();
        ctx.moveTo(ann.points[0].x, ann.points[0].y);
        for (let i = 1; i < ann.points.length; i++) {
          ctx.lineTo(ann.points[i].x, ann.points[i].y);
        }
        ctx.stroke();
      } else if (ann.tool === "highlighter" && ann.points && ann.points.length > 1) {
        ctx.globalAlpha = 0.36;
        ctx.lineWidth = ann.strokeWidth * 4;
        ctx.beginPath();
        ctx.moveTo(ann.points[0].x, ann.points[0].y);
        for (let i = 1; i < ann.points.length; i++) {
          ctx.lineTo(ann.points[i].x, ann.points[i].y);
        }
        ctx.stroke();
      } else if (ann.tool === "line" && ann.x1 != null && ann.y1 != null && ann.x2 != null && ann.y2 != null) {
        ctx.beginPath();
        ctx.moveTo(ann.x1, ann.y1);
        ctx.lineTo(ann.x2, ann.y2);
        ctx.stroke();
      } else if (ann.tool === "arrow" && ann.x1 != null && ann.y1 != null && ann.x2 != null && ann.y2 != null) {
        const headLen = Math.max(12, ann.strokeWidth * 4);
        const angle = Math.atan2(ann.y2 - ann.y1, ann.x2 - ann.x1);
        ctx.beginPath();
        ctx.moveTo(ann.x1, ann.y1);
        ctx.lineTo(ann.x2, ann.y2);
        ctx.stroke();

        ctx.beginPath();
        ctx.moveTo(ann.x2, ann.y2);
        ctx.lineTo(
          ann.x2 - headLen * Math.cos(angle - Math.PI / 6),
          ann.y2 - headLen * Math.sin(angle - Math.PI / 6)
        );
        ctx.lineTo(
          ann.x2 - headLen * Math.cos(angle + Math.PI / 6),
          ann.y2 - headLen * Math.sin(angle + Math.PI / 6)
        );
        ctx.closePath();
        ctx.fill();
      } else if (ann.tool === "rect" && ann.x1 != null && ann.y1 != null && ann.x2 != null && ann.y2 != null) {
        const x = Math.min(ann.x1, ann.x2);
        const y = Math.min(ann.y1, ann.y2);
        const w = Math.abs(ann.x2 - ann.x1);
        const h = Math.abs(ann.y2 - ann.y1);
        ctx.strokeRect(x, y, w, h);
      } else if (ann.tool === "ellipse" && ann.x1 != null && ann.y1 != null && ann.x2 != null && ann.y2 != null) {
        const cx = (ann.x1 + ann.x2) / 2;
        const cy = (ann.y1 + ann.y2) / 2;
        const rx = Math.abs(ann.x2 - ann.x1) / 2;
        const ry = Math.abs(ann.y2 - ann.y1) / 2;
        ctx.beginPath();
        ctx.ellipse(cx, cy, rx, ry, 0, 0, Math.PI * 2);
        ctx.stroke();
      } else if (ann.tool === "blur" && ann.x1 != null && ann.y1 != null && ann.x2 != null && ann.y2 != null) {
        // True pixelation redaction
        const x = Math.max(0, Math.floor(Math.min(ann.x1, ann.x2)));
        const y = Math.max(0, Math.floor(Math.min(ann.y1, ann.y2)));
        const w = Math.min(img.width - x, Math.floor(Math.abs(ann.x2 - ann.x1)));
        const h = Math.min(img.height - y, Math.floor(Math.abs(ann.y2 - ann.y1)));
        if (w > 4 && h > 4) {
          const block = Math.max(10, ann.strokeWidth * 3);
          const off = document.createElement("canvas");
          const sw = Math.max(1, Math.ceil(w / block));
          const sh = Math.max(1, Math.ceil(h / block));
          off.width = sw;
          off.height = sh;
          const octx = off.getContext("2d");
          if (octx) {
            octx.drawImage(canvasRef.current!, x, y, w, h, 0, 0, sw, sh);
            ctx.imageSmoothingEnabled = false;
            ctx.drawImage(off, 0, 0, sw, sh, x, y, w, h);
            ctx.imageSmoothingEnabled = true;
          }
        }
      } else if (ann.tool === "callout" && ann.x1 != null && ann.y1 != null) {
        const r = Math.max(14, ann.strokeWidth * 3.5);
        ctx.beginPath();
        ctx.arc(ann.x1, ann.y1, r, 0, Math.PI * 2);
        ctx.fill();
        ctx.lineWidth = 2;
        ctx.strokeStyle = "#ffffff";
        ctx.stroke();

        ctx.fillStyle = "#ffffff";
        ctx.font = `bold ${Math.round(r * 1.1)}px "Segoe UI", sans-serif`;
        ctx.textAlign = "center";
        ctx.textBaseline = "middle";
        ctx.fillText(String(ann.number ?? 1), ann.x1, ann.y1 + 1);
      } else if (ann.tool === "text" && ann.x1 != null && ann.y1 != null && ann.text) {
        const fontSize = Math.max(16, ann.strokeWidth * 4.5);
        ctx.font = `600 ${fontSize}px "Segoe UI", sans-serif`;
        const metrics = ctx.measureText(ann.text);
        const padX = 8;
        const padY = 5;
        ctx.fillStyle = "rgba(15, 17, 23, 0.82)";
        ctx.fillRect(
          ann.x1 - padX,
          ann.y1 - fontSize - padY / 2,
          metrics.width + padX * 2,
          fontSize + padY * 2
        );
        ctx.fillStyle = ann.color;
        ctx.fillText(ann.text, ann.x1, ann.y1);
      }
      ctx.restore();
    }

    if (includeCropOverlay && cropRect && cropRect.w > 4 && cropRect.h > 4) {
      ctx.save();
      ctx.fillStyle = "rgba(0,0,0,0.5)";
      ctx.fillRect(0, 0, img.width, cropRect.y);
      ctx.fillRect(0, cropRect.y + cropRect.h, img.width, img.height - (cropRect.y + cropRect.h));
      ctx.fillRect(0, cropRect.y, cropRect.x, cropRect.h);
      ctx.fillRect(cropRect.x + cropRect.w, cropRect.y, img.width - (cropRect.x + cropRect.w), cropRect.h);
      ctx.strokeStyle = "#22d3ee";
      ctx.lineWidth = 2;
      ctx.strokeRect(cropRect.x, cropRect.y, cropRect.w, cropRect.h);
      ctx.restore();
    }
  };

  useEffect(() => {
    const canvas = canvasRef.current;
    const img = imgRef.current;
    if (!canvas || !img) return;
    canvas.width = img.width;
    canvas.height = img.height;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const all = activeAnn ? [...annotations, activeAnn] : annotations;
    renderToCanvas(ctx, img, all, true);
  }, [imgSize, annotations, activeAnn, cropRect]);

  // Keyboard shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        handleUndo();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "y") {
        e.preventDefault();
        handleRedo();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "c") {
        e.preventDefault();
        handleCopy();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        handleSave();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [annotations, redoStack, cropRect]);

  const toImageCoords = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const rect = canvasRef.current!.getBoundingClientRect();
    return {
      x: ((e.clientX - rect.left) / rect.width) * imgSize.w,
      y: ((e.clientY - rect.top) / rect.height) * imgSize.h,
    };
  };

  const handleMouseDown = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!imgRef.current) return;
    const pt = toImageCoords(e);

    if (tool === "callout") {
      const ann: Annotation = {
        id: crypto.randomUUID(),
        tool: "callout",
        color,
        strokeWidth,
        x1: pt.x,
        y1: pt.y,
        number: calloutCounter,
      };
      setAnnotations((prev) => [...prev, ann]);
      setRedoStack([]);
      setCalloutCounter((c) => c + 1);
      return;
    }

    if (tool === "text") {
      const value = window.prompt("Enter annotation text:");
      if (value && value.trim()) {
        const ann: Annotation = {
          id: crypto.randomUUID(),
          tool: "text",
          color,
          strokeWidth,
          x1: pt.x,
          y1: pt.y,
          text: value.trim(),
        };
        setAnnotations((prev) => [...prev, ann]);
        setRedoStack([]);
      }
      return;
    }

    if (tool === "crop") {
      setCropRect({ x: pt.x, y: pt.y, w: 0, h: 0 });
      return;
    }

    if (tool === "select") return;

    const ann: Annotation = {
      id: crypto.randomUUID(),
      tool,
      color,
      strokeWidth,
      points: tool === "pen" || tool === "highlighter" ? [pt] : undefined,
      x1: pt.x,
      y1: pt.y,
      x2: pt.x,
      y2: pt.y,
    };
    setActiveAnn(ann);
  };

  const handleMouseMove = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!imgRef.current) return;
    const pt = toImageCoords(e);

    if (tool === "crop" && cropRect && e.buttons === 1) {
      setCropRect((prev) =>
        prev ? { ...prev, w: pt.x - prev.x, h: pt.y - prev.y } : null
      );
      return;
    }

    if (!activeAnn) return;
    if (activeAnn.tool === "pen" || activeAnn.tool === "highlighter") {
      setActiveAnn((prev) =>
        prev ? { ...prev, points: [...(prev.points || []), pt] } : null
      );
    } else {
      setActiveAnn((prev) => (prev ? { ...prev, x2: pt.x, y2: pt.y } : null));
    }
  };

  const handleMouseUp = () => {
    if (tool === "crop" && cropRect) {
      const nx = cropRect.w < 0 ? cropRect.x + cropRect.w : cropRect.x;
      const ny = cropRect.h < 0 ? cropRect.y + cropRect.h : cropRect.y;
      const nw = Math.abs(cropRect.w);
      const nh = Math.abs(cropRect.h);
      if (nw > 10 && nh > 10) {
        setCropRect({ x: nx, y: ny, w: nw, h: nh });
      } else {
        setCropRect(null);
      }
      return;
    }

    if (!activeAnn) return;
    setAnnotations((prev) => [...prev, activeAnn]);
    setRedoStack([]);
    setActiveAnn(null);
  };

  const handleUndo = () => {
    if (annotations.length === 0) return;
    setRedoStack((r) => [...r, annotations]);
    setAnnotations((prev) => prev.slice(0, -1));
  };

  const handleRedo = () => {
    if (redoStack.length === 0) return;
    const next = redoStack[redoStack.length - 1];
    setRedoStack((r) => r.slice(0, -1));
    setAnnotations(next);
  };

  const exportFlattenedPng = async (): Promise<Uint8Array | null> => {
    const img = imgRef.current;
    if (!img) return null;

    const full = document.createElement("canvas");
    full.width = img.width;
    full.height = img.height;
    const fctx = full.getContext("2d");
    if (!fctx) return null;
    renderToCanvas(fctx, img, annotations, false);

    let outCanvas = full;
    if (cropRect && cropRect.w > 10 && cropRect.h > 10) {
      const cropped = document.createElement("canvas");
      cropped.width = Math.round(cropRect.w);
      cropped.height = Math.round(cropRect.h);
      const cctx = cropped.getContext("2d");
      if (cctx) {
        cctx.drawImage(
          full,
          cropRect.x,
          cropRect.y,
          cropRect.w,
          cropRect.h,
          0,
          0,
          cropped.width,
          cropped.height
        );
        outCanvas = cropped;
      }
    }

    const blob = await new Promise<Blob | null>((res) =>
      outCanvas.toBlob((b) => res(b), "image/png")
    );
    if (!blob) return null;
    return new Uint8Array(await blob.arrayBuffer());
  };

  const handleCopy = async () => {
    const bytes = await exportFlattenedPng();
    if (!bytes) return;
    await api.copyPngBytesToClipboard(bytes);
    showFeedback("Copied to clipboard");
  };

  const handleSave = async () => {
    const bytes = await exportFlattenedPng();
    if (!bytes) return;
    const path = await save({
      defaultPath: `Windowsnip_${captureId.slice(0, 8)}.png`,
      filters: [
        { name: "PNG Image", extensions: ["png"] },
        { name: "JPEG Image", extensions: ["jpg", "jpeg"] },
        { name: "WebP Image", extensions: ["webp"] },
      ],
    });
    if (path) {
      await api.savePngBytesToPath(bytes, path);
      showFeedback("Saved successfully");
    }
  };

  const handleOcr = async () => {
    if (!item || ocrBusy) return;
    setOcrBusy(true);
    try {
      const text = await api.runOcr(item.id);
      setOcrText(text || "(No text detected)");
      if (text.trim()) showFeedback("OCR text copied");
    } catch (e) {
      setOcrText(`OCR failed: ${e}`);
    } finally {
      setOcrBusy(false);
    }
  };

  const tools: { id: Tool; icon: React.ReactNode; label: string }[] = [
    { id: "select", icon: <MousePointer2 className="w-4 h-4" />, label: "Select (V)" },
    { id: "pen", icon: <Pencil className="w-4 h-4" />, label: "Pen (P)" },
    { id: "highlighter", icon: <Highlighter className="w-4 h-4" />, label: "Highlighter (H)" },
    { id: "arrow", icon: <ArrowUpRight className="w-4 h-4" />, label: "Arrow (A)" },
    { id: "line", icon: <Minus className="w-4 h-4" />, label: "Line (L)" },
    { id: "rect", icon: <Square className="w-4 h-4" />, label: "Rectangle (R)" },
    { id: "ellipse", icon: <Circle className="w-4 h-4" />, label: "Ellipse (O)" },
    { id: "text", icon: <Type className="w-4 h-4" />, label: "Text (T)" },
    { id: "blur", icon: <EyeOff className="w-4 h-4" />, label: "Blur / Redact (B)" },
    { id: "callout", icon: <Hash className="w-4 h-4" />, label: "Step Callout (N)" },
    { id: "crop", icon: <Crop className="w-4 h-4" />, label: "Crop (C)" },
  ];

  return (
    <div className="w-screen h-screen bg-[#111318] text-[var(--text-primary)] flex flex-col overflow-hidden">
      {/* Top Toolbar */}
      <div className="h-14 px-3 bg-[#171a21] border-b border-[var(--border-subtle)] flex items-center justify-between gap-2 shrink-0">
        {/* Drawing tools */}
        <div className="flex items-center gap-1">
          {tools.map((t) => (
            <button
              key={t.id}
              onClick={() => setTool(t.id)}
              title={t.label}
              className={`p-2 rounded-xl transition ${
                tool === t.id
                  ? "bg-indigo-500 text-white shadow-sm"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)]"
              }`}
            >
              {t.icon}
            </button>
          ))}
        </div>

        {/* Color & Width */}
        <div className="flex items-center gap-2 px-2 py-1 rounded-xl bg-black/25 border border-white/5">
          <div className="flex items-center gap-1">
            {COLORS.map((c) => (
              <button
                key={c}
                onClick={() => setColor(c)}
                className={`w-4 h-4 rounded-full transition ${
                  color === c ? "ring-2 ring-white scale-110" : "opacity-80 hover:opacity-100"
                }`}
                style={{ backgroundColor: c }}
              />
            ))}
          </div>
          <div className="w-px h-4 bg-white/15" />
          <div className="flex items-center gap-1">
            {WIDTHS.map((w) => (
              <button
                key={w}
                onClick={() => setStrokeWidth(w)}
                title={`${w}px`}
                className={`w-6 h-6 rounded-lg flex items-center justify-center transition ${
                  strokeWidth === w ? "bg-white/20" : "hover:bg-[var(--bg-elevated)]"
                }`}
              >
                <span
                  className="rounded-full bg-zinc-200"
                  style={{ width: Math.min(14, w + 3), height: Math.min(14, w + 3) }}
                />
              </button>
            ))}
          </div>
        </div>

        {/* Undo / Redo / Actions */}
        <div className="flex items-center gap-1.5">
          <button
            onClick={handleUndo}
            disabled={annotations.length === 0}
            title="Undo (Ctrl+Z)"
            className="p-2 rounded-xl text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] disabled:opacity-30 transition"
          >
            <Undo2 className="w-4 h-4" />
          </button>
          <button
            onClick={handleRedo}
            disabled={redoStack.length === 0}
            title="Redo (Ctrl+Y)"
            className="p-2 rounded-xl text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] disabled:opacity-30 transition"
          >
            <Redo2 className="w-4 h-4" />
          </button>
          <button
            onClick={() => {
              setAnnotations([]);
              setCropRect(null);
              setCalloutCounter(1);
            }}
            title="Clear Annotations"
            className="p-2 rounded-xl text-[var(--text-secondary)] hover:text-red-400 hover:bg-[var(--bg-elevated)] transition"
          >
            <Trash2 className="w-4 h-4" />
          </button>

          <div className="w-px h-5 bg-[var(--bg-elevated)] mx-1" />

          <button
            onClick={handleOcr}
            className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-xs font-medium transition"
          >
            <FileText className="w-3.5 h-3.5 text-cyan-400" />
            {ocrBusy ? "OCR..." : "OCR"}
          </button>
          <button
            onClick={() => item && api.openPin(item.id)}
            className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-xs font-medium transition"
          >
            <Pin className="w-3.5 h-3.5 text-amber-400" />
            Pin
          </button>
          <button
            onClick={handleCopy}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-indigo-500 hover:bg-indigo-400 text-white text-xs font-semibold transition"
          >
            {copiedFeedback ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
            {copiedFeedback || "Copy"}
          </button>
          <button
            onClick={handleSave}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-zinc-950 text-xs font-semibold transition"
          >
            <Download className="w-3.5 h-3.5" />
            Save
          </button>
        </div>
      </div>

      {/* Main Canvas Viewport + Optional OCR Drawer */}
      <div className="flex-1 flex overflow-hidden relative">
        <div
          ref={containerRef}
          className="flex-1 overflow-auto flex items-start justify-center p-8 bg-[radial-gradient(#242834_1px,transparent_1px)] [background-size:18px_18px]"
          onWheel={(e) => {
            if (e.ctrlKey) {
              e.preventDefault();
              setZoom((z) =>
                Number(Math.min(3, Math.max(0.15, z - e.deltaY * 0.001)).toFixed(2))
              );
            }
          }}
        >
          {imgSize.w > 0 && (
            <div
              className="shadow-2xl border border-[var(--border-subtle)] bg-[var(--bg-app)] shrink-0"
              style={{
                width: Math.round(imgSize.w * zoom),
                height: Math.round(imgSize.h * zoom),
              }}
            >
              <canvas
                ref={canvasRef}
                onMouseDown={handleMouseDown}
                onMouseMove={handleMouseMove}
                onMouseUp={handleMouseUp}
                className="w-full h-full block cursor-crosshair"
              />
            </div>
          )}
        </div>

        {/* OCR Side Drawer */}
        {ocrText !== null && (
          <div className="w-80 bg-[#171a21] border-l border-[var(--border-subtle)] p-4 flex flex-col gap-3 shrink-0">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold text-cyan-300 flex items-center gap-1.5">
                <FileText className="w-4 h-4" /> Extracted Text (Windows OCR)
              </span>
              <button
                onClick={() => setOcrText(null)}
                className="p-1 rounded-lg hover:bg-[var(--bg-elevated)] text-[var(--text-secondary)]"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <textarea
              value={ocrText}
              onChange={(e) => setOcrText(e.target.value)}
              className="flex-1 w-full rounded-xl bg-black/35 border border-[var(--border-subtle)] p-3 text-xs text-[var(--text-primary)] font-mono resize-none focus:outline-none focus:border-cyan-400 select-text"
            />
            <button
              onClick={async () => {
                await api.copyText(ocrText);
                showFeedback("Text copied");
              }}
              className="w-full py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 text-zinc-950 text-xs font-semibold transition"
            >
              Copy Extracted Text
            </button>
          </div>
        )}
      </div>

      {/* Bottom Status Bar */}
      <div className="h-9 px-4 bg-[#171a21] border-t border-[var(--border-subtle)] flex items-center justify-between text-[11px] text-[var(--text-secondary)] shrink-0">
        <div className="flex items-center gap-3">
          <span>
            {imgSize.w} × {imgSize.h} px
          </span>
          {item?.is_scrolling && (
            <span className="text-cyan-400 font-medium">Scrolling Capture</span>
          )}
          {cropRect && (
            <span className="text-amber-400">
              Crop active: {Math.round(cropRect.w)} × {Math.round(cropRect.h)} (applied on Copy/Save)
            </span>
          )}
        </div>
        <div className="flex items-center gap-2">
          <button
            onClick={() => setZoom((z) => Math.max(0.15, Number((z - 0.15).toFixed(2))))}
            className="p-1 rounded hover:bg-[var(--bg-elevated)]"
          >
            <ZoomOut className="w-3.5 h-3.5" />
          </button>
          <span className="w-12 text-center font-mono">{Math.round(zoom * 100)}%</span>
          <button
            onClick={() => setZoom((z) => Math.min(3, Number((z + 0.15).toFixed(2))))}
            className="p-1 rounded hover:bg-[var(--bg-elevated)]"
          >
            <ZoomIn className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={() => setZoom(1)}
            className="px-2 py-0.5 rounded bg-[var(--bg-elevated)] hover:bg-white/20 text-[var(--text-primary)]"
          >
            100%
          </button>
        </div>
      </div>
    </div>
  );
}
