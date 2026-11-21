import { describe, expect, it } from "vitest";
import type { Binding } from "./keys";
import { explain, explainFromData, explainId, type ExplainData } from "./plain";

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
