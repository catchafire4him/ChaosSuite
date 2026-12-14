import { useEffect, useRef, useState } from "react";
import { Keyboard, X } from "lucide-react";

export type HotkeyMode = "chord" | "voice-hold" | "voice-notes" | "voice-call";

interface Props {
  value: string;
  onChange: (next: string) => void;
  mode?: HotkeyMode;
  disabled?: boolean;
  placeholder?: string;
}

const VOICE_HOLD_MAP: Record<string, string> = {
  ControlRight: "RightCtrl",
  AltRight: "RightAlt",
  ShiftRight: "RightShift",
  F24: "F24",
};

function formatDisplayTokens(value: string): string[] {
  if (!value.trim()) return [];
  if (value === "RightCtrl") return ["Right Ctrl"];
  if (value === "RightAlt") return ["Right Alt"];
  if (value === "RightShift") return ["Right Shift"];
  if (value === "CtrlShiftSemicolon") return ["Ctrl", "Shift", ";"];
  if (value === "CtrlShiftQuote") return ["Ctrl", "Shift", "'"];
  if (value === "CtrlShiftK") return ["Ctrl", "Shift", "K"];
  return value.split("+").map((p) => {
    if (p === "Backquote") return "`";
    return p;
  });
}

function keyCodeToTauriKey(e: KeyboardEvent): string | null {
  const code = e.code;
  if (
    code === "ControlLeft" ||
    code === "ControlRight" ||
    code === "ShiftLeft" ||
    code === "ShiftRight" ||
    code === "AltLeft" ||
    code === "AltRight" ||
    code === "MetaLeft" ||
    code === "MetaRight"
  ) {
    return null;
  }
  if (code.startsWith("Key") && code.length === 4) return code.slice(3);
  if (code.startsWith("Digit") && code.length === 6) return code.slice(5);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
  const special: Record<string, string> = {
    Backquote: "Backquote",
    Space: "Space",
    Enter: "Enter",
    Tab: "Tab",
    ArrowUp: "Up",
    ArrowDown: "Down",
    ArrowLeft: "Left",
    ArrowRight: "Right",
    Semicolon: "Semicolon",
    Quote: "Quote",
    BracketLeft: "BracketLeft",
    BracketRight: "BracketRight",
    Minus: "Minus",
    Equal: "Equal",
    Comma: "Comma",
    Period: "Period",
    Slash: "Slash",
    Backslash: "Backslash",
    Insert: "Insert",
    Delete: "Delete",
    Home: "Home",
    End: "End",
    PageUp: "PageUp",
    PageDown: "PageDown",
  };
  return special[code] ?? null;
}

export function HotkeyRecorder({
  value,
  onChange,
  mode = "chord",
  disabled = false,
  placeholder = "Click to record",
}: Props) {
  const [recording, setRecording] = useState(false);
  const [hint, setHint] = useState<string | null>(null);
  const btnRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    if (!recording) return;

    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();

      if (e.code === "Escape") {
        setRecording(false);
        setHint(null);
        return;
      }

      if (mode === "voice-hold") {
        const mapped = VOICE_HOLD_MAP[e.code];
        if (mapped) {
          onChange(mapped);
          setRecording(false);
          setHint(null);
        } else {
          setHint("Use Right Ctrl, Right Alt, Right Shift, or F24");
        }
        return;
      }

      if (mode === "voice-notes") {
        if (e.code === "F23") {
          onChange("F23");
          setRecording(false);
          setHint(null);
          return;
        }
        if (e.ctrlKey && e.shiftKey && e.code === "Semicolon") {
          onChange("CtrlShiftSemicolon");
          setRecording(false);
          setHint(null);
          return;
        }
        if (e.ctrlKey && e.shiftKey && e.code === "Quote") {
          onChange("CtrlShiftQuote");
          setRecording(false);
          setHint(null);
          return;
        }
        if (
          !["ControlLeft", "ControlRight", "ShiftLeft", "ShiftRight"].includes(
            e.code
          )
        ) {
          setHint("Press Ctrl+Shift+;, Ctrl+Shift+', or F23");
        }
        return;
      }

      if (mode === "voice-call") {
        if (e.code === "F22") {
          onChange("F22");
          setRecording(false);
          setHint(null);
          return;
        }
        if (e.ctrlKey && e.shiftKey && e.code === "Quote") {
          onChange("CtrlShiftQuote");
          setRecording(false);
          setHint(null);
          return;
        }
        if (e.ctrlKey && e.shiftKey && e.code === "Semicolon") {
          onChange("CtrlShiftSemicolon");
          setRecording(false);
          setHint(null);
          return;
        }
        if (e.ctrlKey && e.shiftKey && e.code === "KeyK") {
          onChange("CtrlShiftK");
          setRecording(false);
          setHint(null);
          return;
        }
        if (
          !["ControlLeft", "ControlRight", "ShiftLeft", "ShiftRight"].includes(
            e.code
          )
        ) {
          setHint("Press Ctrl+Shift+', Ctrl+Shift+;, Ctrl+Shift+K, or F22");
        }
        return;
      }

      // Standard global shortcut chord (Clipboard & Screenshots)
      const mainKey = keyCodeToTauriKey(e);
      if (!mainKey) return;

      const parts: string[] = [];
      if (e.ctrlKey) parts.push("Ctrl");
      if (e.shiftKey) parts.push("Shift");
      if (e.altKey) parts.push("Alt");
      if (e.metaKey) parts.push("Super");
      parts.push(mainKey);

      onChange(parts.join("+"));
      setRecording(false);
      setHint(null);
    };

    const onBlur = () => {
      setRecording(false);
      setHint(null);
    };

    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("blur", onBlur);
    };
  }, [recording, mode, onChange]);

  const tokens = formatDisplayTokens(value);

  return (
    <div className="flex flex-col items-end gap-1">
      <div className="flex items-center gap-1.5">
        <button
          ref={btnRef}
          type="button"
          disabled={disabled}
          onClick={() => {
            setHint(null);
            setRecording((r) => !r);
          }}
          className="min-w-[160px] px-3 py-1.5 rounded-lg border text-xs flex items-center justify-center gap-1.5 transition cursor-pointer disabled:opacity-40"
          style={{
            background: recording ? "var(--accent-soft)" : "var(--bg-elevated)",
            borderColor: recording ? "var(--accent)" : "var(--border-subtle)",
            color: recording ? "var(--accent)" : "var(--text-primary)",
          }}
          title="Click, then press your shortcut key combination (Esc to cancel)"
        >
          {recording ? (
            <span className="flex items-center gap-1.5 font-medium animate-pulse">
              <Keyboard className="w-3.5 h-3.5" />
              Press keys…
            </span>
          ) : tokens.length > 0 ? (
            <span className="flex items-center gap-1">
              {tokens.map((t, idx) => (
                <kbd
                  key={idx}
                  className="px-1.5 py-0.5 rounded text-[11px] font-mono border"
                  style={{
                    background: "var(--bg-surface)",
                    borderColor: "var(--border-strong)",
                    color: "var(--text-primary)",
                  }}
                >
                  {t}
                </kbd>
              ))}
            </span>
          ) : (
            <span style={{ color: "var(--text-muted)" }}>{placeholder}</span>
          )}
        </button>

        {mode === "chord" && value && !recording && !disabled && (
          <button
            type="button"
            onClick={() => onChange("")}
            className="p-1.5 rounded-lg border hover:opacity-80 cursor-pointer"
            style={{
              background: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
              color: "var(--text-muted)",
            }}
            title="Clear shortcut"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        )}
      </div>

      {hint && (
        <span className="text-[11px]" style={{ color: "var(--warn)" }}>
          {hint}
        </span>
      )}
    </div>
  );
}
