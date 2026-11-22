import { describe, expect, it } from "vitest";
import type { Binding } from "./keys";
import { explain, explainFromData, explainId, moreLines, type ExplainData } from "./plain";
import autocadData from "../packs/explain/autocad.json";

const al = (command: string, description?: string | null): Binding => ({ kind: "alias", trigger: "X", command, description, source: "user" });
const sc = (trigger: string, description: string, command = description): Binding => ({ kind: "shortcut", trigger, command, description, source: "bundled" });

describe("explainId", () => {
  it("canonicalises commands the way the export keys them", () => {
    expect(explainId("_Zoom _Extents")).toBe("zoom extents");
    expect(explainId("'_Zoom _Extents")).toBe("zoom extents");
    expect(explainId("*FILLET")).toBe("fillet");
    expect(explainId("-ACTSTOP")).toBe("actstop");
    expect(explainId("! _-Grid _ShowGrid _Toggle _Enter")).toBe("grid showgrid toggle enter");
    expect(explainId("Move tool")).toBe("move tool");
    expect(explainId("  HELLO   World ")).toBe("hello world");
    expect(explainId("")).toBe("");
  });
});

describe("explainFromData", () => {
  const data: ExplainData = {
    schema: 1,
    app: "rhino",
    generated: "rules",
    entries: {
      fillet: { title: "Fillet (round a corner)", plain: "Rounds off a sharp corner.", topic: "Changing shapes", steps: [], status: "rules" },
      zzfrobnicate: { title: null, plain: null, topic: null, steps: [], status: "unknown" },
      badtopic: { title: "Bad", plain: "Something.", topic: "Not a real topic", steps: [], status: "rules" },
    },
  };

  it("prefers a data entry when it carries an explanation", () => {
    const e = explainFromData(al("_Fillet"), data);
    expect(e).toMatchObject({ title: "Fillet (round a corner)", plain: "Rounds off a sharp corner.", topic: "Changing shapes", known: true });
  });

  it("falls back to the rules when the data entry has no explanation", () => {
    expect(explainFromData(al("*ZZFROBNICATE"), data).known).toBe(false);
    expect(explainFromData(al("_Fillet"), null).plain).toMatch(/corner/);
    expect(explainFromData(al("_Fillet"), { ...data, entries: {} })).toMatchObject({ topic: "Changing shapes" });
  });

  it("keeps the rule title when a data entry has no title", () => {
    const d: ExplainData = { ...data, entries: { circle: { title: null, plain: "Draws a circle.", topic: "Drawing", steps: [], status: "rules" } } };
    expect(explainFromData(al("*CIRCLE"), d)).toMatchObject({ title: "Circle", plain: "Draws a circle.", topic: "Drawing" });
  });

  it("ignores a data entry whose topic is not one of ours", () => {
    const d: ExplainData = { ...data, entries: { circle: { title: null, plain: "Draws a circle.", topic: "Not a real topic", steps: [], status: "rules" } } };
    const e = explainFromData(al("*CIRCLE"), d);
    expect(e.plain).toBe("Draws a circle."); // the entry still wins
    expect(e.topic).toBe("Drawing"); // but the topic comes from the rules
  });

  it("keeps shortcut descriptions the rules would show", () => {
    expect(explainFromData(sc("Ctrl+S", "Save"), null).title).toBe("Save");
    expect(explain(sc("Ctrl+S", "Save")).title).toBe("Save");
  });
});

describe("steps and tips from data", () => {
  const data: ExplainData = { schema: 1, app: "autocad", generated: "t", entries: {
    oops: { title: "Bring back erased objects", plain: "Restores what you last erased.", topic: "Undo, copy & paste",
      steps: ["Type OOPS and press Enter."], tip: "Works after BLOCK too.", status: "ai-checked" } } };
  it("carries steps and tip through", () => {
    const ex = explainFromData(al("OOPS"), data);
    expect(ex.steps).toEqual(["Type OOPS and press Enter."]);
    expect(moreLines(ex)).toEqual(["Then: Type OOPS and press Enter", "Tip: Works after BLOCK too."]);
  });
  it("says when a command is full AutoCAD only", () => {
    const d: ExplainData = { ...data, entries: { surfoffset: { title: "Offset a surface", plain: "Makes a parallel surface.", topic: "Drawing", steps: [], status: "ai-checked", editions: "AutoCAD (not LT)" } } };
    expect(moreLines(explainFromData(al("SURFOFFSET"), d))).toEqual(["Only in full AutoCAD, not AutoCAD LT."]);
  });
  it("no extra lines when the entry has none", () => {
    expect(moreLines(explain(al("LINE")))).toEqual([]);
  });
  it("every documented AutoCAD entry is beginner-sized", () => {
    const entries = Object.entries((autocadData as unknown as ExplainData).entries).filter(([, e]) => e.status === "ai-checked" || e.status === "ai-unreviewed");
    expect(entries.length).toBeGreaterThanOrEqual(300);
    for (const [id, e] of entries) {
      expect(e.title && e.title.length <= 60, id).toBe(true);
      expect((e.plain ?? "").split(/\s+/).length <= 40, id).toBe(true);
      expect(e.steps.length <= 4, id).toBe(true);
    }
  });
});

describe("menu-only guesses", () => {
  it("are labelled as guesses", () => {
    const data = { schema: 1, app: "exe:notepad.exe", entries: { "word wrap": { title: "Wrap long lines", plain: "Fits long lines inside the window.", topic: "Looking around", status: "ai-guess" as const } } };
    const ex = explainFromData(sc("Alt+O W", "Word Wrap", "Word Wrap"), data as never);
    expect(ex.title).toBe("Wrap long lines");
    expect(moreLines(ex)).toContain("Best guess from the menu name, not from the app's help.");
  });
});

describe("unchecked explanations are labelled", () => {
  it("says when the text hasn't been double-checked", () => {
    const b = { kind: "shortcut" as const, trigger: "Ctrl+Q", command: "Quux", source: "bundled" as const };
    const data = { schema: 1, app: "x", generated: "t", entries: { quux: { title: "Quux it", plain: "Does quux.", topic: "Other", steps: [], status: "ai-unreviewed" as const } } };
    const ex = explainFromData(b, data);
    expect(ex.unchecked).toBe(true);
    expect(moreLines(ex).join(" ")).toMatch(/not yet double-checked/);
    data.entries.quux.status = "ai-checked" as never;
    expect(moreLines(explainFromData(b, data))).toEqual([]);
  });
});
