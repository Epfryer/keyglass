import { describe, expect, it } from "vitest";
import { normalizeSettings } from "./textsize";
import { HELP, openWays, plainEnough } from "./helptext";

const all = normalizeSettings(null);

describe("how to open KeyGlass (help wording)", () => {
  it("lists all four ways", () => {
    const ways = openWays(all).map((w) => w.how).join(" | ");
    expect(ways).toContain("Double-tap Ctrl");
    expect(ways).toContain("Ctrl + Shift + /");
    expect(ways).toContain("star");
    expect(ways).toContain("icon");
  });

  it("says when a way is turned off, and how to turn it back on", () => {
    const ways = openWays({ ...all, star_gesture: false, double_tap_ctrl: false });
    const star = ways.find((w) => w.how.includes("star"))!;
    const ctrl = ways.find((w) => w.how.includes("Double-tap"))!;
    expect(star.off).toBe(true);
    expect(star.detail).toContain("turned off");
    expect(ctrl.off).toBe(true);
    expect(ways.find((w) => w.how.includes("icon"))!.off).toBe(false);
  });

  it("every help line is plain: short sentences, no jargon", () => {
    const lines = [
      ...openWays(all).flatMap((w) => [w.how, w.detail]),
      ...openWays({ ...all, star_gesture: false, double_tap_ctrl: false }).map((w) => w.detail),
      ...Object.values(HELP),
    ];
    for (const line of lines) expect(plainEnough(line), line).toBe(true);
  });

  it("the plain-words check catches jargon and long sentences", () => {
    expect(plainEnough("Toggle the hotkey in settings.json")).toBe(false);
    expect(plainEnough(Array(30).fill("word").join(" ") + ".")).toBe(false);
    expect(plainEnough("Press Esc to close it.")).toBe(true);
  });

  it("the reset warning says what is lost and what stays", () => {
    expect(HELP.resetWarning).toMatch(/forgets/i);
    expect(HELP.resetWarning).toMatch(/settings stay/i);
  });
});
