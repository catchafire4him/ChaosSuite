import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  Check,
  ChevronDown,
  Hand,
  Pause,
  Play,
  X,
} from "lucide-react";
import { api, ScrollStatusPayload } from "../lib/tauri";

export function ScrollHud() {
  const [status, setStatus] = useState<ScrollStatusPayload>({
    active: true,
    mode: "auto",
    frame_count: 1,
    width: 0,
    height: 0,
    status: "capturing",
    warning: null,
    preview_b64: null,
  });

  useEffect(() => {
    const unlistenPromise = listen<ScrollStatusPayload>("scroll-status", (e) => {
      setStatus(e.payload);
    });

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Enter") {
        api.scrollFinish();
      } else if (e.key === "Escape") {
        api.scrollFinish();
      }
    };
    window.addEventListener("keydown", onKeyDown);

    return () => {
      window.removeEventListener("keydown", onKeyDown);
      unlistenPromise.then((fn) => fn());
    };
  }, []);

  const isAuto = status.mode === "auto";
  const isManual = status.mode === "manual";

  return (
    <div className="w-full h-full p-2 flex items-center justify-center">
      <div className="w-full glass-pill rounded-2xl px-3 py-2 flex items-center justify-between gap-2">
        {/* Live status & height */}
        <div className="flex items-center gap-2.5 min-w-0">
          {status.preview_b64 ? (
            <img
              src={status.preview_b64}
              alt="Live stitch"
              className="w-8 h-10 object-cover rounded-md border border-white/15 bg-zinc-950 shrink-0"
            />
          ) : (
            <div className="w-2.5 h-2.5 rounded-full bg-cyan-400 animate-pulse shrink-0" />
          )}
          <div className="min-w-0">
            <div className="text-xs font-semibold text-zinc-100 flex items-center gap-1.5">
              <span>{status.height > 0 ? `${status.width} × ${status.height}` : "Scrolling..."}</span>
              <span className="text-[10px] font-normal text-cyan-300 bg-cyan-500/15 px-1.5 py-0.5 rounded-md">
                {status.frame_count}f
              </span>
            </div>
            <div className="text-[10px] text-zinc-400 truncate">
              {status.warning
                ? status.warning
                : isAuto
                ? "Auto-scrolling... click Done anytime"
                : isManual
                ? "Manual mode — scroll your mouse wheel"
                : "Paused — click +1 Step or Auto"}
            </div>
          </div>
        </div>

        {/* Controls */}
        <div className="flex items-center gap-1 shrink-0">
          <button
            onClick={() => api.scrollSetMode(isAuto ? "paused" : "auto")}
            title={isAuto ? "Pause Auto-Scroll" : "Start Auto-Scroll"}
            className={`p-1.5 rounded-xl text-xs transition ${
              isAuto
                ? "bg-cyan-500 text-zinc-950"
                : "bg-white/10 text-zinc-200 hover:bg-white/20"
            }`}
          >
            {isAuto ? <Pause className="w-3.5 h-3.5" /> : <Play className="w-3.5 h-3.5" />}
          </button>

          <button
            onClick={() => api.scrollStepOnce()}
            title="Capture +1 Scroll Step"
            className="flex items-center gap-0.5 px-2 py-1.5 rounded-xl bg-white/10 hover:bg-white/20 text-zinc-100 text-[11px] font-medium transition"
          >
            <ChevronDown className="w-3.5 h-3.5" />
            +1
          </button>

          <button
            onClick={() => api.scrollSetMode(isManual ? "paused" : "manual")}
            title="Manual Scroll Mode"
            className={`p-1.5 rounded-xl transition ${
              isManual
                ? "bg-indigo-500 text-white"
                : "bg-white/10 text-zinc-200 hover:bg-white/20"
            }`}
          >
            <Hand className="w-3.5 h-3.5" />
          </button>

          <button
            onClick={() => api.scrollFinish()}
            title="Finish & Stitch (Enter)"
            className="flex items-center gap-1 px-2.5 py-1.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-zinc-950 text-xs font-semibold transition"
          >
            <Check className="w-3.5 h-3.5" />
            Done
          </button>

          <button
            onClick={() => api.scrollCancel()}
            title="Cancel"
            className="p-1.5 rounded-xl text-zinc-400 hover:text-white hover:bg-white/10 transition"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>
    </div>
  );
}
