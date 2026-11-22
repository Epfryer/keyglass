import { describe, expect, it } from "vitest";
import type { Binding } from "./keys";
import type { ExplainData } from "./plain";
import { lessonForEnter, matchLessons, showSteps, validateLessons, type Lesson, type LessonFile } from "./lessons";

const entry = (title: string) => ({ title, plain: title, topic: "Drawing", steps: [], status: "ai-checked" as const });
const data = { schema: 1, app: "autocad", generated: "docs", entries: { line: entry("Draw lines"), fillet: entry("Round a corner"), offset: entry("Copy at a distance") } } as unknown as ExplainData;
const lesson: Lesson = {
  id: "floor-plan", title: "Draw a simple floor plan", goal: "Four walls with rounded corners.", level: "first steps",
  steps: [{ command: "line", say: "Draw the outside walls." }, { command: "offset", say: "Copy them inward for wall thickness." }, { command: "fillet", say: "Round the corners." }],
};
const b = (kind: "alias" | "shortcut", trigger: string, command: string): Binding => ({ kind, trigger, command, source: "bundled" });

describe("lessons", () => {
  it("accepts a lesson whose steps are all explained commands", () => {
    expect(validateLessons({ schema: 1, app: "autocad", lessons: [lesson] }, data)).toEqual([]);
  });
  it("rejects made-up commands, empty steps and repeated ids", () => {
    const bad: LessonFile = { schema: 1, app: "autocad", lessons: [
      { ...lesson, steps: [{ command: "magicwall", say: "x" }] },
      { ...lesson, steps: [] },
    ] };
    const errs = validateLessons(bad, data);
    expect(errs.some((e) => e.includes("magicwall"))).toBe(true);
    expect(errs.some((e) => e.includes("1-8 steps"))).toBe(true);
    expect(errs.some((e) => e.includes("repeated"))).toBe(true);
  });
  it("shows each step with its shortcut, preferring keys over typed aliases", () => {
    const shown = showSteps(lesson, [b("alias", "L", "LINE"), b("alias", "O", "OFFSET"), b("shortcut", "Ctrl+L", "Line")], data);
    expect(shown.map((s) => s.binding?.trigger ?? null)).toEqual(["Ctrl+L", "O", null]);
    expect(shown[2].title).toBe("Round a corner");
  });
  it("finds lessons from everyday searches", () => {
    expect(matchLessons([lesson], "floor plans")).toHaveLength(1);
    expect(matchLessons([lesson], "how do I draw a plan")).toHaveLength(1);
    expect(matchLessons([lesson], "photo")).toHaveLength(0);
    expect(matchLessons([lesson], "")).toHaveLength(0);
  });
  it("Enter opens a lesson only for a clear task, never for one word like save", () => {
    const saving: Lesson = { ...lesson, id: "s", title: "Render and save a study", goal: "Save it." };
    expect(lessonForEnter([lesson, saving], "save")).toBeNull();
    expect(lessonForEnter([lesson, saving], "floor plans")?.id).toBe("floor-plan");
    expect(lessonForEnter([lesson, saving], "room cats")).toBeNull();
  });
});
