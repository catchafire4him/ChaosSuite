export interface QuickTransform {
  id: string;
  label: string;
  apply: (input: string) => string;
}

const TRACKING_PARAMS = new Set([
  "utm_source",
  "utm_medium",
  "utm_campaign",
  "utm_term",
  "utm_content",
  "fbclid",
  "gclid",
  "dclid",
  "msclkid",
  "mc_cid",
  "mc_eid",
  "ref",
  "ref_src",
  "igshid",
]);

export function stripTrackingParams(input: string): string {
  try {
    const url = new URL(input.trim());
    for (const key of Array.from(url.searchParams.keys())) {
      if (TRACKING_PARAMS.has(key.toLowerCase()) || key.toLowerCase().startsWith("utm_")) {
        url.searchParams.delete(key);
      }
    }
    return url.toString();
  } catch {
    return input;
  }
}

export function toTitleCase(input: string): string {
  return input.replace(/\w\S*/g, (w) => w.charAt(0).toUpperCase() + w.slice(1).toLowerCase());
}

export function toCamelCase(input: string): string {
  return input
    .trim()
    .replace(/[^a-zA-Z0-9]+(.)/g, (_, chr: string) => chr.toUpperCase())
    .replace(/^[A-Z]/, (c) => c.toLowerCase());
}

export function toSnakeCase(input: string): string {
  return input
    .trim()
    .replace(/([a-z0-9])([A-Z])/g, "$1_$2")
    .replace(/[^a-zA-Z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "")
    .toLowerCase();
}

export function jsonPretty(input: string): string {
  try {
    return JSON.stringify(JSON.parse(input), null, 2);
  } catch {
    return input;
  }
}

export function jsonMinify(input: string): string {
  try {
    return JSON.stringify(JSON.parse(input));
  } catch {
    return input;
  }
}

export function safeUrlDecode(input: string): string {
  try {
    return decodeURIComponent(input);
  } catch {
    return input;
  }
}

export function safeBase64Encode(input: string): string {
  try {
    const bytes = new TextEncoder().encode(input);
    let binary = "";
    for (const b of bytes) binary += String.fromCharCode(b);
    return btoa(binary);
  } catch {
    return input;
  }
}

export function safeBase64Decode(input: string): string {
  try {
    const binary = atob(input.trim());
    const bytes = Uint8Array.from(binary, (c) => c.charCodeAt(0));
    return new TextDecoder().decode(bytes);
  } catch {
    return input;
  }
}

export const QUICK_TRANSFORMS: QuickTransform[] = [
  { id: "upper", label: "UPPER", apply: (s) => s.toUpperCase() },
  { id: "lower", label: "lower", apply: (s) => s.toLowerCase() },
  { id: "title", label: "Title Case", apply: toTitleCase },
  { id: "camel", label: "camelCase", apply: toCamelCase },
  { id: "snake", label: "snake_case", apply: toSnakeCase },
  { id: "trim", label: "Trim", apply: (s) => s.trim().replace(/[ \t]+/g, " ") },
  { id: "json-pretty", label: "JSON Pretty", apply: jsonPretty },
  { id: "json-minify", label: "JSON Minify", apply: jsonMinify },
  { id: "url-encode", label: "URL Encode", apply: (s) => encodeURIComponent(s) },
  { id: "url-decode", label: "URL Decode", apply: safeUrlDecode },
  { id: "b64-encode", label: "Base64 Enc", apply: safeBase64Encode },
  { id: "b64-decode", label: "Base64 Dec", apply: safeBase64Decode },
  { id: "strip-tracking", label: "Clean URL", apply: stripTrackingParams },
];

export interface ParsedColor {
  hex: string;
  rgb: string;
  hsl: string;
  isLight: boolean;
}

export function parseColorFormats(input: string): ParsedColor | null {
  const s = input.trim();
  let r = 0,
    g = 0,
    b = 0;

  if (s.startsWith("#")) {
    const hex = s.slice(1);
    if (hex.length === 3 || hex.length === 4) {
      r = parseInt(hex[0] + hex[0], 16);
      g = parseInt(hex[1] + hex[1], 16);
      b = parseInt(hex[2] + hex[2], 16);
    } else if (hex.length === 6 || hex.length === 8) {
      r = parseInt(hex.slice(0, 2), 16);
      g = parseInt(hex.slice(2, 4), 16);
      b = parseInt(hex.slice(4, 6), 16);
    } else {
      return null;
    }
  } else {
    const rgbMatch = s.match(/^rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)/i);
    if (!rgbMatch) return null;
    r = Math.min(255, parseInt(rgbMatch[1], 10));
    g = Math.min(255, parseInt(rgbMatch[2], 10));
    b = Math.min(255, parseInt(rgbMatch[3], 10));
  }

  if (Number.isNaN(r) || Number.isNaN(g) || Number.isNaN(b)) return null;

  const toHex = (n: number) => n.toString(16).padStart(2, "0").toUpperCase();
  const hex = `#${toHex(r)}${toHex(g)}${toHex(b)}`;
  const rgb = `rgb(${r}, ${g}, ${b})`;

  const rn = r / 255,
    gn = g / 255,
    bn = b / 255;
  const max = Math.max(rn, gn, bn),
    min = Math.min(rn, gn, bn);
  let h = 0,
    sat = 0;
  const l = (max + min) / 2;
  if (max !== min) {
    const d = max - min;
    sat = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    switch (max) {
      case rn:
        h = ((gn - bn) / d + (gn < bn ? 6 : 0)) / 6;
        break;
      case gn:
        h = ((bn - rn) / d + 2) / 6;
        break;
      case bn:
        h = ((rn - gn) / d + 4) / 6;
        break;
    }
  }
  const hsl = `hsl(${Math.round(h * 360)}, ${Math.round(sat * 100)}%, ${Math.round(l * 100)}%)`;
  const luminance = (0.299 * r + 0.587 * g + 0.114 * b) / 255;

  return { hex, rgb, hsl, isLight: luminance > 0.6 };
}
