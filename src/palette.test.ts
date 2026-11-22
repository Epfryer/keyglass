// @vitest-environment happy-dom
import { beforeEach, describe, expect, it } from "vitest";
import type { Binding } from "./keys";
import type { ExplainData } from "./plain";
import type { Lesson } from "./lessons";
import { lessonsFor } from "./lessons";
import { setupPalette } from "./palette";

const entry = (title: string) => ({ title, plain: title, topic: "Drawing", steps: [], status: "ai-checked" as const });
const data = { schema: 1, app: "autocad", generated: "docs", entries: { line: entry("Draw lines"), offset: entry("Copy at a distance"), fillet: entry("Round a corner") } } as unknown as ExplainData;
const lesson: Lesson = {
  id: "room", title: "Draw a simple room", goal: "Four walls with thickness.", level: "first steps", status: "ai-checked",
  steps: [{ command: "line", say: "Draw the outside walls." }, { command: "offset", say: "Copy them inward." }, { command: "fillet", say: "Round the corners." }],
};
const bind = (trigger: string, command: string): Binding => ({ kind: "alias", trigger, command, source: "bundled" });

function mount() {
  document.body.innerHTML = `<input id="search" /><div id="dropdown"><div id="how-filters"></div><div id="topic-filters"></div><ul id="results"></ul><p id="summary"></p></div>`;
  const picked: string[] = [];
  const input = document.getElementById("search") as HTMLInputElement;
  const p = setupPalette(input, document.getElementById("dropdown")!, (r) => picked.push(r.b.command), data);
  p.setBindings([bind("L", "LINE"), bind("O", "OFFSET"), bind("F", "FILLET")], data, [lesson]);
  return { p, input, picked, results: () => document.getElementById("results")! };
}
const down = (el: Element) => el.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, cancelable: true }));

describe("lessons in the guide", () => {
  beforeEach(() => { document.body.innerHTML = ""; });

  it("welcome action starts the first lesson without typing a search", () => {
    const { p, results } = mount();
    expect(p.startLesson()).toBe(true);
    expect(p.isOpen()).toBe(true);
    expect(results().querySelectorAll('.lesson-step')).toHaveLength(3);
  });

  it("shows lesson cards first when nothing is typed", () => {
    const { p, results } = mount();
    p.open();
    const first = results().children;
    expect(first[0].textContent).toContain("Start here");
    expect(first[1].className).toBe("lesson-card");
    expect(first[1].textContent).toContain("Draw a simple room");
  });

  it("finds a lesson by searching for the task", () => {
    const { input, results } = mount();
    input.value = "simple room";
    input.dispatchEvent(new Event("input"));
    expect(results().querySelector(".lesson-card")?.textContent).toContain("Draw a simple room");
  });

  it("opens a lesson as numbered steps with their keys, and a step shows its shortcut", () => {
    const { p, picked, results } = mount();
    p.open();
    down(results().querySelector(".lesson-card")!);
    const steps = results().querySelectorAll(".lesson-step");
    expect(steps).toHaveLength(3);
    expect(steps[1].textContent).toContain("Copy them inward.");
    expect(steps[1].textContent).toContain("O");
    down(steps[1]);
    expect(picked).toEqual(["OFFSET"]);
  });

  it("keeps the lesson open (with the step ticked) after you go try it, until Back", () => {
    const { p, results } = mount();
    p.open();
    down(results().querySelector(".lesson-card")!);
    down(results().querySelectorAll(".lesson-step")[0]);
    p.reset();
    p.open();
    const steps = results().querySelectorAll(".lesson-step");
    expect(steps[0].className).toContain("done");
    down(results().querySelector(".lesson-head button")!);
    expect(results().querySelector(".lesson-step")).toBeNull();
    expect(results().querySelector(".lesson-card")).not.toBeNull();
  });
});

describe("lessons by keyboard", () => {
  it("Enter on a typed task opens the lesson, Enter again walks the steps, Backspace goes back", () => {
    const { input, picked, results } = mount();
    const key = (k: string) => input.dispatchEvent(new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true }));
    input.value = "simple room";
    input.dispatchEvent(new Event("input"));
    key("Enter");
    expect(results().querySelectorAll(".lesson-step")).toHaveLength(3);
    key("Enter");
    expect(picked).toEqual(["LINE"]);
    input.dispatchEvent(new MouseEvent("mousedown"));
    key("Enter");
    expect(picked).toEqual(["LINE", "OFFSET"]);
    input.value = "";
    key("Backspace");
    expect(results().querySelector(".lesson-step")).toBeNull();
  });
});

describe("bundled lesson files", () => {
  it("only shows checked lessons, and every step uses an explained command", async () => {
    const { explainFor } = await import("./explainfiles");
    const { validateLessons } = await import("./lessons");
    for (const app of ["autocad", "rhino", "photoshop"]) {
      const ls = lessonsFor(app);
      expect(ls.length, app).toBeGreaterThan(3);
      expect(ls.every((l) => l.status === "ai-checked" || l.status === "reviewed")).toBe(true);
      expect(validateLessons({ schema: 1, app, lessons: ls }, explainFor(app))).toEqual([]);
    }
  });
});

describe("search box by keyboard", () => {
  it("Enter with the list closed opens the full list", () => {
    const { p, input } = mount();
    expect(p.isOpen()).toBe(false);
    const e = new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true });
    input.dispatchEvent(e);
    expect(p.isOpen()).toBe(true);
    expect(input.getAttribute("aria-expanded")).toBe("true");
  });
});
