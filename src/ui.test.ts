import { describe, expect, it } from "vitest";
import { appTitle, goldTriggerSet, widgetVisible } from "./ui";
import { aiNotice } from "./ui";
import type { Binding } from "./keys";

const shortcut = (trigger: string): Binding => ({ kind: "shortcut", trigger, command: trigger, source: "bundled" });

describe("overlay UI helpers", () => {
  it("names an exe app from the backend name or its key", () => {
    expect(appTitle("exe:winword.exe", "Microsoft Word")).toBe("Microsoft Word shortcuts ▾");
    expect(appTitle("exe:winword.exe")).toBe("Winword.exe shortcuts ▾");
  });

  it("builds the gold trigger set", () => {
    expect(goldTriggerSet(["Ctrl+S", "F7"])).toEqual(new Set(["Ctrl+S", "F7"]));
  });

  it("hides the widget while the dropdown is open", () => {
    expect(widgetVisible(false)).toBe(true);
    expect(widgetVisible(true)).toBe(false);
  });

  it("does not mistake a different trigger for gold", () => {
    const gold = goldTriggerSet(["Ctrl+S"]);
    expect(gold.has(shortcut("Ctrl+C").trigger)).toBe(false);
  });
});

describe("local AI notice", () => {
  const down = { ok: false, message: "KeyGlass can't reach your local AI at localhost:1234.", host: "localhost:1234", local: true };
  it("says when the local AI can't be reached, only for apps without a pack and only when it's on", () => {
    expect(aiNotice("notepad", ["rhino"], true, down)).toMatch(/can't reach/);
    expect(aiNotice("rhino", ["rhino"], true, down)).toBe("");
    expect(aiNotice("notepad", ["rhino"], false, down)).toBe("");
    expect(aiNotice(null, ["rhino"], true, down)).toBe("");
  });
  it("warns when explanations go to another computer", () => {
    expect(aiNotice("notepad", [], true, { ok: true, message: "", host: "openrouter.ai", local: false })).toMatch(/openrouter\.ai, not on this PC/);
    expect(aiNotice("notepad", [], true, { ok: true, message: "", host: "localhost:1234", local: true })).toBe("");
  });
});
