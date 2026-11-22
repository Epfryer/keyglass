import { describe, expect, it } from "vitest";
import { toRows } from "./browse";
import { stripModel } from "./learnstrip";
import type { Binding } from "./keys";

const sc = (trigger: string, command: string): Binding => ({ kind: "shortcut", trigger, command, description: command, source: "bundled" });
const rows = toRows([sc("Ctrl+Z", "Undo"), sc("Ctrl+S", "Save"), sc("Ctrl+J", "Join"), sc("F3", "Properties")]);

describe("learning strip", () => {
  it("shows the streak and how many you know", () => {
    const m = stripModel({ today: ["ctrl+z"], gold: ["Ctrl+Z"], queue: [], streakWeeks: 2 }, rows);
    expect(m.streak).toBe("2-week streak");
    expect(m.known).toBe("You know 1 shortcut here");
  });
  it("nudges the most looked-up shortcut you never pressed", () => {
    const m = stripModel({ today: [], gold: [], queue: [], streakWeeks: 0, nudges: [["F3", 3], ["Ctrl+J", 5]] }, rows);
    expect(m.nudge?.row.b.trigger).toBe("Ctrl+J");
    expect(m.nudge?.times).toBe(5);
    expect(m.streak).toBeNull();
  });
  it("is empty when there is nothing to say", () => {
    const m = stripModel({ today: [], gold: [], queue: [], streakWeeks: 0 }, rows);
    expect([m.streak, m.known, m.nudge]).toEqual([null, null, null]);
  });
});
