import { describe, expect, it } from "vitest";
import { CtrlDoubleTap } from "./ctrltap";

describe("CtrlDoubleTap", () => {
  it("fires on two quick taps", () => {
    const k = new CtrlDoubleTap();
    k.down(0);
    expect(k.up(60)).toBe(false);
    k.down(200);
    expect(k.up(250)).toBe(true);
  });
  it("ignores Ctrl+key, slow taps and holds", () => {
    const k = new CtrlDoubleTap();
    k.down(0);
    k.other();
    expect(k.up(80)).toBe(false);
    k.down(150);
    expect(k.up(200)).toBe(false);
    k.down(1000);
    expect(k.up(1050)).toBe(false);
    k.down(1100);
    expect(k.up(1800)).toBe(false);
  });
  it("recovers from a missed key-up (window hidden while Ctrl was held)", () => {
    const k = new CtrlDoubleTap();
    k.down(0); // up never arrives
    k.down(5000);
    expect(k.up(5050)).toBe(false);
    k.down(5200);
    expect(k.up(5250)).toBe(true);
  });
  it("reset clears a pending first tap", () => {
    const k = new CtrlDoubleTap();
    k.down(0);
    k.up(50);
    k.reset();
    k.down(150);
    expect(k.up(200)).toBe(false);
  });
});
