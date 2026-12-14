import React, { useEffect, useRef, useState } from "react";
import {
  AppWindow,
  Crop,
  Maximize,
  ScrollText,
  X,
} from "lucide-react";
import { api, OverlaySessionPayload, Rect, WindowBounds } from "../lib/tauri";

type Mode = "region" | "window" | "scroll";

export function CaptureOverlay() {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const imgRef = useRef<HTMLImageElement | null>(null);
  const [session, setSession] = useState<OverlaySessionPayload | null>(null);
  const [mode, setMode] = useState<Mode>("region");
  const [dragging, setDragging] = useState(false);
  const [startPt, setStartPt] = useState<{ x: number; y: number } | null>(null);
  const [currPt, setCurrPt] = useState<{ x: number; y: number } | null>(null);
  const [hoveredWin, setHoveredWin] = useState<WindowBounds | null>(null);
  const [cursor, setCursor] = useState<{ x: number; y: number }>({ x: 0, y: 0 });

  useEffect(() => {
    let url = "";
    let mounted = true;
    (async () => {
      try {
        const [sess, imgUrl] = await Promise.all([
          api.getOverlaySession(),
          api.getOverlayImageUrl(),
        ]);
        if (!mounted) return;
        url = imgUrl;
        setSession(sess);
        if (sess.initial_mode === "scroll") setMode("scroll");
        else if (sess.initial_mode === "window") setMode("window");
        else setMode("region");

        const img = new Image();
        img.onload = () => {
          imgRef.current = img;
          drawOverlay();
        };
        img.src = imgUrl;
      } catch {
        api.cancelOverlay();
      }
    })();

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        api.cancelOverlay();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      mounted = false;
      window.removeEventListener("keydown", onKeyDown);
      if (url) URL.revokeObjectURL(url);
    };
  }, []);

  const cssToPhysical = (cx: number, cy: number) => {
    if (!session) return { x: 0, y: 0 };
    const vw = window.innerWidth || 1;
    const vh = window.innerHeight || 1;
    return {
      x: Math.round(session.virtual_rect.x + (cx / vw) * session.virtual_rect.width),
      y: Math.round(session.virtual_rect.y + (cy / vh) * session.virtual_rect.height),
    };
  };

  const physicalToCssRect = (r: Rect) => {
    if (!session) return { x: 0, y: 0, w: 0, h: 0 };
    const vw = window.innerWidth || 1;
    const vh = window.innerHeight || 1;
    return {
      x: ((r.x - session.virtual_rect.x) / session.virtual_rect.width) * vw,
      y: ((r.y - session.virtual_rect.y) / session.virtual_rect.height) * vh,
      w: (r.width / session.virtual_rect.width) * vw,
      h: (r.height / session.virtual_rect.height) * vh,
    };
  };

  const drawOverlay = () => {
    const canvas = canvasRef.current;
    const img = imgRef.current;
    if (!canvas || !img) return;
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const dpr = window.devicePixelRatio || 1;
    if (canvas.width !== Math.round(vw * dpr) || canvas.height !== Math.round(vh * dpr)) {
      canvas.width = Math.round(vw * dpr);
      canvas.height = Math.round(vh * dpr);
    }
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    ctx.save();
    ctx.scale(dpr, dpr);
    ctx.drawImage(img, 0, 0, vw, vh);

    // Dimmed backdrop
    ctx.fillStyle = "rgba(8, 10, 15, 0.48)";
    ctx.fillRect(0, 0, vw, vh);

    // Active selection cutout
    let selCss: { x: number; y: number; w: number; h: number } | null = null;
    if ((mode === "region" || mode === "scroll") && startPt && currPt) {
      const x = Math.min(startPt.x, currPt.x);
      const y = Math.min(startPt.y, currPt.y);
      const w = Math.abs(currPt.x - startPt.x);
      const h = Math.abs(currPt.y - startPt.y);
      if (w > 2 && h > 2) selCss = { x, y, w, h };
    } else if (mode === "window" && hoveredWin) {
      selCss = physicalToCssRect(hoveredWin.rect);
    }

    if (selCss) {
      // Draw bright un-dimmed region
      const sx = (selCss.x / vw) * img.width;
      const sy = (selCss.y / vh) * img.height;
      const sw = (selCss.w / vw) * img.width;
      const sh = (selCss.h / vh) * img.height;
      ctx.drawImage(img, sx, sy, sw, sh, selCss.x, selCss.y, selCss.w, selCss.h);

      // Crisp accent border
      ctx.strokeStyle = mode === "scroll" ? "#22d3ee" : "#818cf8";
      ctx.lineWidth = 2;
      ctx.strokeRect(selCss.x + 1, selCss.y + 1, selCss.w - 2, selCss.h - 2);
    } else if (mode === "region" || mode === "scroll") {
      // Subtle crosshair guides
      ctx.strokeStyle = "rgba(255, 255, 255, 0.25)";
      ctx.lineWidth = 1;
      ctx.setLineDash([4, 4]);
      ctx.beginPath();
      ctx.moveTo(cursor.x, 0);
      ctx.lineTo(cursor.x, vh);
      ctx.moveTo(0, cursor.y);
      ctx.lineTo(vw, cursor.y);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    ctx.restore();
  };

  useEffect(() => {
    drawOverlay();
  }, [mode, startPt, currPt, hoveredWin, cursor, session]);

  const handleMouseMove = (e: React.MouseEvent) => {
    const pt = { x: e.clientX, y: e.clientY };
    setCursor(pt);
    if (dragging) {
      setCurrPt(pt);
    } else if (mode === "window" && session) {
      const phys = cssToPhysical(pt.x, pt.y);
      const found =
        session.windows.find(
          (w) =>
            phys.x >= w.rect.x &&
            phys.x <= w.rect.x + w.rect.width &&
            phys.y >= w.rect.y &&
            phys.y <= w.rect.y + w.rect.height
        ) || null;
      setHoveredWin(found);
    }
  };

  const handleMouseDown = (e: React.MouseEvent) => {
    if (e.button === 2) {
      api.cancelOverlay();
      return;
    }
    if (e.button !== 0) return;
    if ((e.target as HTMLElement).closest("[data-toolbar='true']")) return;

    if (mode === "window" && hoveredWin) {
      api.completeRegionCapture(hoveredWin.rect, false);
      return;
    }

    setDragging(true);
    setStartPt({ x: e.clientX, y: e.clientY });
    setCurrPt({ x: e.clientX, y: e.clientY });
  };

  const handleMouseUp = () => {
    if (!dragging || !startPt || !currPt) return;
    setDragging(false);

    const p1 = cssToPhysical(startPt.x, startPt.y);
    const p2 = cssToPhysical(currPt.x, currPt.y);
    const rect: Rect = {
      x: Math.min(p1.x, p2.x),
      y: Math.min(p1.y, p2.y),
      width: Math.abs(p2.x - p1.x),
      height: Math.abs(p2.y - p1.y),
    };

    if (rect.width < 8 || rect.height < 8) {
      setStartPt(null);
      setCurrPt(null);
      return;
    }

    api.completeRegionCapture(rect, mode === "scroll");
  };

  const selDims = (() => {
    if (!startPt || !currPt || !session) return null;
    const p1 = cssToPhysical(startPt.x, startPt.y);
    const p2 = cssToPhysical(currPt.x, currPt.y);
    return {
      w: Math.abs(p2.x - p1.x),
      h: Math.abs(p2.y - p1.y),
      x: Math.min(startPt.x, currPt.x),
      y: Math.min(startPt.y, currPt.y),
    };
  })();

  return (
    <div
      className="relative w-screen h-screen overflow-hidden cursor-crosshair select-none"
      onMouseMove={handleMouseMove}
      onMouseDown={handleMouseDown}
      onMouseUp={handleMouseUp}
      onContextMenu={(e) => {
        e.preventDefault();
        api.cancelOverlay();
      }}
    >
      <canvas ref={canvasRef} className="block w-full h-full" />

      {/* Floating top mode pill */}
      <div
        data-toolbar="true"
        className="fixed top-5 left-1/2 -translate-x-1/2 z-50 glass-pill rounded-2xl px-2 py-1.5 flex items-center gap-1 cursor-default"
      >
        <button
          onClick={() => setMode("region")}
          className={`flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium transition ${
            mode === "region"
              ? "bg-indigo-500 text-white shadow-sm"
              : "text-zinc-300 hover:bg-white/10"
          }`}
        >
          <Crop className="w-3.5 h-3.5" />
          Region
        </button>
        <button
          onClick={() => setMode("window")}
          className={`flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium transition ${
            mode === "window"
              ? "bg-indigo-500 text-white shadow-sm"
              : "text-zinc-300 hover:bg-white/10"
          }`}
        >
          <AppWindow className="w-3.5 h-3.5" />
          Window
        </button>
        <button
          onClick={() => api.completeFullscreenCapture()}
          className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium text-zinc-300 hover:bg-white/10 transition"
        >
          <Maximize className="w-3.5 h-3.5" />
          Fullscreen
        </button>
        <button
          onClick={() => setMode("scroll")}
          className={`flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium transition ${
            mode === "scroll"
              ? "bg-cyan-500 text-zinc-950 font-semibold shadow-sm"
              : "text-cyan-300 hover:bg-cyan-500/15"
          }`}
        >
          <ScrollText className="w-3.5 h-3.5" />
          Scroll Capture
        </button>

        <div className="w-px h-5 bg-white/15 mx-1" />

        <button
          onClick={() => api.cancelOverlay()}
          title="Cancel (Esc)"
          className="p-1.5 rounded-xl text-zinc-400 hover:text-white hover:bg-white/10 transition"
        >
          <X className="w-4 h-4" />
        </button>
      </div>

      {/* Live dimension badge while dragging */}
      {dragging && selDims && selDims.w > 4 && selDims.h > 4 && (
        <div
          className="fixed z-40 pointer-events-none px-2.5 py-1 rounded-lg bg-zinc-950/90 border border-white/15 text-[11px] font-mono text-zinc-100 shadow-lg"
          style={{
            left: Math.max(12, selDims.x),
            top: Math.max(12, selDims.y - 32),
          }}
        >
          {selDims.w} × {selDims.h} px
          {mode === "scroll" && (
            <span className="ml-2 text-cyan-400 font-sans font-semibold">
              • Scroll
            </span>
          )}
        </div>
      )}

      {/* Hovered window title badge */}
      {mode === "window" && hoveredWin && (
        <div className="fixed bottom-6 left-1/2 -translate-x-1/2 z-40 pointer-events-none glass-pill px-3.5 py-1.5 rounded-xl text-xs text-zinc-200">
          {hoveredWin.title} ({hoveredWin.rect.width} × {hoveredWin.rect.height})
        </div>
      )}
    </div>
  );
}
