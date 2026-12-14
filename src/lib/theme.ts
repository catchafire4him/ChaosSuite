import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { suiteApi, type ThemeMode } from "./suiteApi";

function applyThemeClass(mode: ThemeMode) {
  const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const resolved = mode === "system" ? (prefersDark ? "dark" : "light") : mode;
  const root = document.documentElement;
  if (resolved === "light") {
    root.classList.add("light");
    root.classList.remove("dark");
  } else {
    root.classList.add("dark");
    root.classList.remove("light");
  }
}

export function useTheme() {
  const [theme, setTheme] = useState<ThemeMode>("system");

  useEffect(() => {
    suiteApi
      .getSettings()
      .then((s) => {
        const mode = (s.theme as ThemeMode) || "system";
        setTheme(mode);
        applyThemeClass(mode);
      })
      .catch(() => applyThemeClass("system"));

    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onSystemChange = () => {
      setTheme((current) => {
        if (current === "system") applyThemeClass("system");
        return current;
      });
    };
    mq.addEventListener("change", onSystemChange);

    const unlisten = listen<string>("suite-theme-changed", (event) => {
      const next = (event.payload as ThemeMode) || "system";
      setTheme(next);
      applyThemeClass(next);
    });

    return () => {
      mq.removeEventListener("change", onSystemChange);
      unlisten.then((fn) => fn()).catch(() => {});
    };
  }, []);

  return theme;
}
