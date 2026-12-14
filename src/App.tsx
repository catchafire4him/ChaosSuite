import { useEffect, useState } from "react";
import { useTheme } from "./lib/theme";
import { HubLayout } from "./hub/HubLayout";
import ClipPalette from "./clip/ClipPalette";
import { CaptureOverlay } from "./snip/windows/CaptureOverlay";
import { CornerToast } from "./snip/windows/CornerToast";
import { ScrollBorder } from "./snip/windows/ScrollBorder";
import { ScrollHud } from "./snip/windows/ScrollHud";
import { MarkupEditor } from "./snip/windows/MarkupEditor";
import { PinWindow } from "./snip/windows/PinWindow";
import { Overlay as VoiceOverlay } from "./voice/overlay/Overlay";
import { TouchButton } from "./voice/touch/TouchButton";
import { TouchTarget } from "./voice/touch/TouchTarget";

function parseHash() {
  const raw = window.location.hash.replace(/^#/, "") || "/hub";
  const [path, query] = raw.split("?");
  const params = new URLSearchParams(query || "");
  return { path, params };
}

export default function App() {
  useTheme();
  const [route, setRoute] = useState(parseHash);

  useEffect(() => {
    const onHashChange = () => setRoute(parseHash());
    window.addEventListener("hashchange", onHashChange);
    return () => window.removeEventListener("hashchange", onHashChange);
  }, []);

  const id = route.params.get("id") || "";

  switch (route.path) {
    case "/clip/palette":
      return <ClipPalette />;
    case "/snip/overlay":
      return <CaptureOverlay />;
    case "/snip/toast":
      return <CornerToast captureId={id} />;
    case "/snip/scroll-border":
      return <ScrollBorder />;
    case "/snip/scroll-hud":
      return <ScrollHud />;
    case "/snip/editor":
      return <MarkupEditor captureId={id} />;
    case "/snip/pin":
      return <PinWindow captureId={id} />;
    case "/voice/overlay":
      return <VoiceOverlay />;
    case "/voice/touch":
      return <TouchButton />;
    case "/voice/touch-target":
      return <TouchTarget />;
    case "/hub":
    default:
      return <HubLayout />;
  }
}
