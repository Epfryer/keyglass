import { describe, expect, it } from "vitest";
import { parseTrigger, layerOf, keyMap, ROWS, type Binding } from "./keys";
import autocad from "../packs/autocad-default.json";
import rhino from "../packs/rhino-default.json";
import photoshop from "../packs/photoshop-default.json";

describe("parseTrigger", () => {
  it("normalizes modifier order and case", () => {
    expect(parseTrigger("shift+ctrl+s")).toEqual({ mods: ["Ctrl", "Shift"], key: "S" });
  });
  it("parses bare keys", () => {
    expect(parseTrigger("F8")).toEqual({ mods: [], key: "F8" });
  });
  it("parses punctuation keys", () => {
    expect(parseTrigger("Ctrl+-")).toEqual({ mods: ["Ctrl"], key: "-" });
  });
  it("rejects unknown modifiers", () => {
    expect(parseTrigger("Hyper+S")).toBeNull();
  });
});

describe("layerOf", () => {
  it("names layers", () => {
    expect(layerOf([])).toBe("none");
    expect(layerOf(["Ctrl", "Shift"])).toBe("Ctrl+Shift");
    expect(layerOf(["Ctrl", "Alt", "Shift"])).toBe("Other");
  });
});

describe("keyMap", () => {
  const b: Binding[] = [
    { kind: "shortcut", trigger: "Ctrl+S", command: "QSAVE", source: "bundled" },
    { kind: "shortcut", trigger: "F8", command: "ORTHO", source: "bundled" },
    { kind: "alias", trigger: "L", command: "LINE", source: "user" },
  ];
  it("buckets shortcuts by layer and ignores aliases", () => {
    expect([...keyMap(b, "Ctrl").keys()]).toEqual(["S"]);
    expect([...keyMap(b, "none").keys()]).toEqual(["F8"]);
  });
});

describe("bundled packs", () => {
  const all = new Set(ROWS.flat());
  for (const pack of [autocad, rhino, photoshop]) {
    it(`${pack.id}: every shortcut maps to an on-screen key`, () => {
      for (const b of pack.bindings) {
        if (b.kind !== "shortcut") continue;
        const p = parseTrigger(b.trigger);
        expect(p, b.trigger).not.toBeNull();
        expect(all.has(p!.key), b.trigger).toBe(true);
      }
    });
  }
});
