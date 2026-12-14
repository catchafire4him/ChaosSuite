import { describe, expect, it } from "vitest";
import {
  jsonMinify,
  jsonPretty,
  parseColorFormats,
  safeBase64Decode,
  safeBase64Encode,
  stripTrackingParams,
  toCamelCase,
  toSnakeCase,
  toTitleCase,
} from "./transforms";

describe("Quick Transforms", () => {
  it("converts casing cleanly", () => {
    expect(toTitleCase("hello world")).toBe("Hello World");
    expect(toCamelCase("hello_world_test")).toBe("helloWorldTest");
    expect(toSnakeCase("helloWorldTest")).toBe("hello_world_test");
  });

  it("formats and minifies JSON", () => {
    expect(jsonPretty('{"a":1,"b":2}')).toBe('{\n  "a": 1,\n  "b": 2\n}');
    expect(jsonMinify('{\n  "a": 1\n}')).toBe('{"a":1}');
  });

  it("encodes and decodes Base64 UTF-8", () => {
    const enc = safeBase64Encode("Winclip 🚀");
    expect(safeBase64Decode(enc)).toBe("Winclip 🚀");
  });

  it("strips tracking parameters from URLs", () => {
    expect(
      stripTrackingParams("https://example.com/page?id=42&utm_source=twitter&fbclid=abc123")
    ).toBe("https://example.com/page?id=42");
  });

  it("parses HEX and RGB color formats", () => {
    const parsed = parseColorFormats("#3B82F6");
    expect(parsed).not.toBeNull();
    expect(parsed?.hex).toBe("#3B82F6");
    expect(parsed?.rgb).toBe("rgb(59, 130, 246)");
    expect(parsed?.hsl).toBe("hsl(217, 91%, 60%)");
  });
});
