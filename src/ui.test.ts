import { describe, expect, it } from "vitest";
import { appTitle, goldTriggerSet, widgetVisible } from "./ui";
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
