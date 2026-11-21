import { describe, expect, it } from "vitest";
import { clampPos, defaultPos, loadPos, savePos } from "./drag";

const size = { w: 260, h: 120 };

describe("clampPos", () => {
  it("leaves a position that fits alone", () => {
    expect(clampPos({ x: 100, y: 50 }, size, { w: 1100, h: 560 })).toEqual({ x: 100, y: 50 });
  });
  it("pulls a widget dragged off the right/bottom back inside", () => {
    expect(clampPos({ x: 5000, y: 5000 }, size, { w: 1100, h: 560 })).toEqual({ x: 834, y: 434 });
  });
  it("pulls a widget dragged off the left/top back inside", () => {
    expect(clampPos({ x: -300, y: -40 }, size, { w: 1100, h: 560 })).toEqual({ x: 6, y: 6 });
  });
  it("window smaller than the widget pins it to the top-left", () => {
    expect(clampPos({ x: 50, y: 50 }, size, { w: 200, h: 100 })).toEqual({ x: 6, y: 6 });
  });
});

describe("saved position", () => {
  const store = () => {
    const m = new Map<string, string>();
    return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
  };
  it("round-trips", () => {
    const s = store();
    savePos(s, "today3", { x: 12.4, y: 300.6 });
    expect(loadPos(s, "today3")).toEqual({ x: 12, y: 301 });
  });
  it("ignores missing or broken values", () => {
    const s = store();
    expect(loadPos(s, "today3")).toBeNull();
    s.setItem("widget-pos:today3", "{oops");
    expect(loadPos(s, "today3")).toBeNull();
    s.setItem("widget-pos:today3", JSON.stringify({ x: "a", y: 1 }));
    expect(loadPos(s, "today3")).toBeNull();
  });
});

describe("defaultPos", () => {
  it("goes beside the guide when the window has room", () => {
    expect(defaultPos({ left: 400, top: 200, w: 1100 }, 290, size, { w: 1920, h: 1040 })).toEqual({ x: 1116, y: 10 });
  });
  it("otherwise sits under the search box, never on top of it", () => {
    const p = defaultPos({ left: 0, top: 0, w: 1100 }, 70, size, { w: 1100, h: 560 });
    expect(p).toEqual({ x: 814, y: 78 });
    expect(p.y).toBeGreaterThan(70);
  });
});
