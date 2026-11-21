import { describe, expect, it } from "vitest";
import {
  parseTrigger, layerOf, keyMap, ROWS, LAYOUT, layerCounts, layerColors, instructionParts, triggerParts, sentence,
  MOD_COLOR, PLAIN_COLOR, type Binding,
} from "./keys";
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

describe("full-size QWERTY layout", () => {
  it("has 104 keys (US ANSI full-size)", () => {
    expect(LAYOUT.length).toBe(104);
  });
  it("main block rows are each 15 units wide", () => {
    for (const y of [1.5, 2.5, 3.5, 4.5, 5.5]) {
      const main = LAYOUT.filter((k) => k.y === y && k.x < 15);
      expect(main.reduce((s, k) => s + k.w, 0), `row y=${y}`).toBe(15);
    }
  });
  it("no two keys overlap", () => {
    const cells = new Set<string>();
    for (const k of LAYOUT)
      for (let x = k.x; x < k.x + k.w; x += 0.25)
        for (let y = k.y; y < k.y + k.h; y += 0.25) {
          const c = `${x},${y}`;
          expect(cells.has(c), `${k.id} overlaps at ${c}`).toBe(false);
          cells.add(c);
        }
  });
  it("normalizes common key-name spellings", () => {
    expect(parseTrigger("Ctrl+Esc")?.key).toBe("ESC");
    expect(parseTrigger("Del")?.key).toBe("DELETE");
    expect(parseTrigger("Shift+PgUp")?.key).toBe("PAGEUP");
  });
});

describe("teaching helpers", () => {
  const b: Binding[] = [
    { kind: "shortcut", trigger: "Ctrl+S", command: "QSAVE", description: "Save", source: "bundled" },
    { kind: "shortcut", trigger: "Ctrl+Shift+S", command: "SAVEAS", description: "Save as", source: "bundled" },
    { kind: "shortcut", trigger: "F8", command: "ORTHO", source: "bundled" },
    { kind: "alias", trigger: "ZE", command: "'_Zoom _Extents", description: "Zoom Extents", source: "user" },
  ];
  it("counts shortcuts per layer and hides empty layers", () => {
    expect([...layerCounts(b)]).toEqual([["none", 1], ["Ctrl", 1], ["Ctrl+Shift", 1]]);
  });
  it("colors a layer by its modifiers", () => {
    expect(layerColors("Ctrl+Shift")).toEqual([MOD_COLOR.Ctrl, MOD_COLOR.Shift]);
    expect(layerColors("none")).toEqual([PLAIN_COLOR]);
  });
  it("writes plain-English instructions", () => {
    expect(instructionParts("none")).toEqual([{ text: "Just tap a lit key." }]);
    expect(instructionParts("Ctrl+Shift")).toEqual([
      { text: "Hold " }, { mod: "Ctrl" }, { text: " + " }, { mod: "Shift" }, { text: ", then tap a lit key." },
    ]);
  });
  it("explains how to perform shortcuts and aliases", () => {
    expect(triggerParts(b[0])).toEqual([{ mod: "Ctrl" }, { text: " + " }, { key: "S" }]);
    expect(triggerParts(b[3])).toEqual([{ text: "Type " }, { key: "ZE" }, { text: ", then " }, { key: "Enter" }]);
    expect(sentence(b[0])).toBe("Hold Ctrl, tap S → Save");
    expect(sentence(b[2])).toBe("Tap F8 → ORTHO");
    expect(sentence(b[3])).toBe("Type ZE, then press Enter → Zoom Extents");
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
