// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { applyTextSize, fitKeyUnit, normalizeSettings, normalizeTextSize, textSizeLabel, TEXT_SIZES } from "./textsize";

describe("text size setting", () => {
  it("offers three sizes", () => {
    expect([...TEXT_SIZES]).toEqual([100, 125, 150]);
  });
  it("keeps valid sizes and snaps anything else to the nearest one (missing = 100)", () => {
    expect(normalizeTextSize(125)).toBe(125);
    expect(normalizeTextSize(130)).toBe(125);
    expect(normalizeTextSize(140)).toBe(150);
    expect(normalizeTextSize(400)).toBe(150);
    expect(normalizeTextSize(10)).toBe(100);
    expect(normalizeTextSize(undefined)).toBe(100);
    expect(normalizeTextSize("big")).toBe(100);
  });
  it("names the sizes in plain words", () => {
    expect(textSizeLabel(100)).toBe("Normal");
    expect(textSizeLabel(125)).toBe("Large");
    expect(textSizeLabel(150)).toBe("Extra large");
  });
  it("scales the whole guide through the root font size", () => {
    const root = document.createElement("html");
    applyTextSize(150, root);
    expect(root.style.fontSize).toBe("150%");
    expect(root.dataset.textSize).toBe("150");
  });
});

describe("settings from older versions", () => {
  it("an old settings object without text_size gets 100% and keeps everything else", () => {
    const s = normalizeSettings({ star_gesture: false, double_tap_ctrl: true, first_run_done: true, track_usage: true, ai_explain: false });
    expect(s.text_size).toBe(100);
    expect(s.star_gesture).toBe(false);
    expect(s.track_usage).toBe(true);
  });
  it("nothing at all gives the defaults", () => {
    expect(normalizeSettings(null)).toEqual({ star_gesture: true, double_tap_ctrl: true, first_run_done: false, track_usage: false, ai_explain: false, text_size: 100 });
  });
});

describe("the on-screen keyboard grows with the text but always fits", () => {
  // 22.5 x 6.5 key units; 46px per unit at normal size.
  it("is 46px per key at normal size when there is room", () => {
    expect(fitKeyUnit(100, 2000, 2000, 22.5, 6.5)).toBe(46);
  });
  it("grows with the text size", () => {
    expect(fitKeyUnit(150, 2000, 2000, 22.5, 6.5)).toBe(69);
  });
  it("shrinks to the space there is (width or height)", () => {
    expect(fitKeyUnit(150, 1035, 2000, 22.5, 6.5)).toBe(46);
    expect(fitKeyUnit(150, 2000, 260, 22.5, 6.5)).toBe(40);
  });
  it("never collapses to nothing", () => {
    expect(fitKeyUnit(100, 0, 0, 22.5, 6.5)).toBe(20);
  });
});
