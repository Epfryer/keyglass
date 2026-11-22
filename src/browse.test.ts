import { describe, expect, it } from "vitest";
import rhino from "../packs/rhino-default.json";
import autocad from "../packs/autocad-default.json";
import photoshop from "../packs/photoshop-default.json";
import type { Binding } from "./keys";
import { explain, prettyCommand } from "./plain";
import { browse, howCounts, howOf, toRows, topicCounts } from "./browse";

const pack = (p: unknown): Binding[] =>
  ((p as { bindings?: Binding[] }).bindings ?? (p as Binding[])).map((b) => ({ ...b, source: "bundled" }));
const sc = (trigger: string, description: string, command = description): Binding => ({ kind: "shortcut", trigger, command, description, source: "bundled" });
const al = (trigger: string, command: string): Binding => ({ kind: "alias", trigger, command, source: "user" });

describe("plain-English explanations", () => {
  it("explains every bundled shortcut in AutoCAD, Rhino and Photoshop", () => {
    for (const [name, p] of [["rhino", rhino], ["autocad", autocad], ["photoshop", photoshop]] as const) {
      const unknown = pack(p).filter((b) => !explain(b).known).map((b) => `${b.trigger}=${b.description ?? b.command}`);
      expect(unknown, name).toEqual([]);
    }
  });

  it("picks the right meaning, not just the first word", () => {
    expect(explain(sc("Ctrl+9", "Command line", "COMMANDLINE")).topic).toBe("Panels & help");
    expect(explain(sc("Ctrl+J", "Dup layer", "Layer via copy")).title).toBe("Dup layer");
    expect(explain(sc("Ctrl+J", "Dup layer", "Layer via copy")).topic).toBe("Layers & groups");
    expect(explain(sc("Ctrl+Shift+S", "Save as")).plain).toMatch(/new name/);
    expect(explain(sc("Ctrl+Alt+L", "Unlock")).plain).toMatch(/locked things again/);
    expect(explain(sc("Ctrl+Shift+H", "Show selected")).title).toBe("Show selected");
    expect(explain(sc("Ctrl+C", "Copy")).topic).toBe("Undo, copy & paste");
  });

  it("keeps everyday shortcuts on their everyday meaning", () => {
    const ex = (trig: string, d: string, c = d) => explain(sc(trig, d, c));
    expect(ex("Ctrl+F1", "Top view", "_SetView _World _Top")).toMatchObject({ topic: "Looking around", title: "Top view" });
    expect(ex("Ctrl+F1", "Top view", "_SetView _World _Top").plain).toMatch(/from above/);
    expect(ex("Ctrl+A", "Select all").plain).toMatch(/everything/);
    expect(ex("Ctrl+Alt+Z", "Toggle state").topic).toBe("Undo, copy & paste");
    expect(ex("Ctrl+M", "Curves").topic).toBe("Color & light");
    expect(ex("Ctrl+R", "Next viewport").topic).toBe("Looking around");
    expect(ex("T", "Type", "Type tool").topic).toBe("Measuring & notes");
    expect(explain(al("tt", "tweencurves sample points")).title).toBe("In-between curves");
    expect(explain(al("V", "*VIEW")).title).toBe("Saved views");
    expect(explain(al("MA", "*MATCHPROP")).title).toBe("Match properties");
    expect(explain(al("PU", "*PURGE")).plain).toMatch(/smaller/);
    expect(explain(al("d", "delete")).title).toBe("Delete");
    expect(explain({ ...al("F", "_Fillet"), description: "FILLET" }).title).toBe("Fillet (round a corner)");
    expect(explain(al("E", "*ERASE"))).toMatchObject({ title: "Delete", topic: "Changing shapes" });
    expect(explain(sc("E", "Eraser", "Eraser tool")).topic).toBe("Painting & touch-up");
    expect(explain(al("in", "invert hide")).title).toBe("Hide everything else");
  });

  it("describes multi-step macros step by step", () => {
    expect(explain(al("DBB", "group EXPLODE JOIN DUPBORDER PLANARSRF DELETE")).plain).toBe(
      "Your own shortcut that does several steps in a row: group → explode → join → dupborder → planarsrf → delete.",
    );
    expect(explain(al("ZE", "'_Zoom _Extents")).title).not.toBe("Your combo");
  });

  it("explains typed commands (aliases) from the raw command name", () => {
    expect(explain(al("C", "*CIRCLE"))).toMatchObject({ title: "Circle", topic: "Drawing", known: true });
    expect(explain(al("CO", "*COPY"))).toMatchObject({ topic: "Moving & arranging", known: true });
    expect(explain(al("ZE", "'_Zoom _Extents")).plain).toMatch(/see everything/);
    expect(explain(al("3DO", "*3DORBIT")).topic).toBe("Looking around");
    expect(explain(al("F", "*FILLET")).plain).toMatch(/corner/);
  });

  it("falls back to an honest generic sentence", () => {
    const e = explain(al("XYZ", "*ZZFROBNICATE"));
    expect(e.known).toBe(false);
    expect(e.topic).toBe("Other");
    expect(e.plain).toBe("A shortcut that starts the Zzfrobnicate command.");
  });

  it("prettifies command names", () => {
    expect(prettyCommand("_CommandHistory")).toBe("Command History");
    expect(prettyCommand("*3DORBIT")).toBe("3dorbit");
    expect(prettyCommand("'_Zoom _Extents")).toBe("Zoom Extents");
    expect(prettyCommand("*-ACTUSERMESSAGE")).toBe("Actusermessage");
  });
});

describe("browse", () => {
  const rows = toRows([
    sc("Ctrl+S", "Save"),
    sc("Ctrl+Shift+S", "Save as"),
    sc("Ctrl+C", "Copy"),
    sc("F7", "Grid"),
    al("CO", "*COPY"),
    al("F", "*FILLET"),
    al("ZE", "'_Zoom _Extents"),
  ]);

  it("knows how each one is done", () => {
    expect(rows.map((r) => r.how)).toEqual(["Ctrl", "Ctrl+Shift", "Ctrl", "none", "typed", "typed", "typed"]);
    expect(howOf(sc("Ctrl+Alt+Shift+E", "Stamp visible"))).toBe("Other");
  });

  it("counts filters in display order and skips empty ones", () => {
    expect(howCounts(rows)).toEqual([["none", 1], ["Ctrl", 2], ["Ctrl+Shift", 1], ["typed", 3]]);
    expect(topicCounts(rows).map(([t]) => t)).toEqual([
      "Files & saving", "Undo, copy & paste", "Looking around", "Changing shapes", "Moving & arranging", "Drawing helpers",
    ]);
  });

  it("filters by how and by topic", () => {
    expect(browse(rows, { how: "typed", topic: "all", query: "" }).map((r) => r.b.trigger)).toEqual(["ZE", "F", "CO"]);
    expect(browse(rows, { how: "all", topic: "Files & saving", query: "" }).map((r) => r.b.trigger)).toEqual(["Ctrl+S", "Ctrl+Shift+S"]);
  });

  it("finds things from everyday words, not just command names", () => {
    expect(browse(rows, { how: "all", topic: "all", query: "round a corner" })[0].b.trigger).toBe("F");
    expect(browse(rows, { how: "all", topic: "all", query: "see everything" })[0].b.trigger).toBe("ZE");
    expect(browse(rows, { how: "all", topic: "all", query: "duplicate" }).map((r) => r.b.trigger)).toContain("CO");
  });

  it("puts an exact shortcut or alias first", () => {
    expect(browse(rows, { how: "all", topic: "all", query: "ze" })[0].b.trigger).toBe("ZE");
    expect(browse(rows, { how: "all", topic: "all", query: "save" }).map((r) => r.b.trigger)).toEqual(["Ctrl+S", "Ctrl+Shift+S"]);
  });

  it("returns nothing for nonsense", () => {
    expect(browse(rows, { how: "all", topic: "all", query: "qqqzzz" })).toEqual([]);
  });
});

describe("everyday search over docs-based explanations", () => {
  it("still finds Fillet for 'round corner' with the Rhino docs pack", async () => {
    const data = (await import("../packs/explain/rhino.json")).default as never;
    const rows = toRows([...pack(rhino), al("F", "_Fillet")], data);
    const hits = browse(rows, { how: "all", topic: "all", query: "round corner" });
    expect(hits.length).toBeGreaterThan(0);
    expect(hits.slice(0, 5).map((r) => r.b.command.toLowerCase().replace(/^_/, ""))).toContain("fillet");
  });
});

describe("Start here", () => {
  it("shows only the app's beginner essentials, in any case", () => {
    const rows = toRows(pack(rhino));
    const start = new Set(["ctrl+z", "ctrl+s", "f3"]);
    const got = browse(rows, { how: "all", topic: "all", query: "", start }).map((r) => r.b.trigger);
    expect(got.sort()).toEqual(["Ctrl+S", "Ctrl+Z", "F3"]);
    expect(browse(rows, { how: "all", topic: "all", query: "", start: null }).length).toBe(rows.length);
  });
});
