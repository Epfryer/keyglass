// Exports the plain-English explanations for each app out of the rule dictionary into
// reviewable data files (packs/explain/<app>.json), so packs can carry their own wording
// and an AI can fill the gaps later. Run it with:
//
//   EXPORT=1 npx vitest run tools/export.test.ts
//
// It is a vitest file because this repo ships neither tsx nor vite-node. Its unit tests
// (pgp / Rhino parsing) run in a normal `npm test`; the file-writing part only runs when
// EXPORT=1 is set, so ordinary test runs never touch the disk.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { explain, explainId, type Binding, type ExplainData, type ExplainDataEntry } from "../src/plain";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const APPS = ["autocad", "rhino", "photoshop"] as const;
type App = (typeof APPS)[number];

/** AutoCAD acad.pgp / acad*.pgp: `ALIAS, *COMMAND`; `;` starts a comment, 2 fields only. */
export function parsePgp(text: string): string[] {
  const out: string[] = [];
  for (const raw of text.split(/\r?\n/)) {
    const line = (raw.split(";")[0] ?? "").trim();
    if (!line) continue;
    const parts = line.split(",").map((s) => s.trim());
    if (parts.length !== 2) continue;
    const cmd = parts[1].startsWith("*") ? parts[1].slice(1).trim() : "";
    if (cmd) out.push(cmd);
  }
  return out;
}

/** Rhino settings XML: alias macros inside the <child key="AliasList"> section. Real files use
 *  <value key="X">macro</value>; <entry key="X">macro</entry> is accepted too (empty ones skipped). */
export function parseRhinoAliases(text: string): string[] {
  const start = text.indexOf('key="AliasList"');
  if (start < 0) return [];
  const close = text.indexOf("</child>", start);
  const section = text.slice(start, close < 0 ? text.length : close);
  const out: string[] = [];
  const re = /<(?:value|entry)\s+key="[^"]*">([^<]*)<\/(?:value|entry)>/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(section))) {
    const cmd = (m[1] ?? "").trim();
    if (cmd) out.push(cmd);
  }
  return out;
}

/** "! _-Grid _ShowGrid" -> "Grid ShowGrid" (mirrors the Rust display_name). */
export function displayName(macro: string): string {
  return macro
    .split(/\s+/)
    .map((w) => w.replace(/^[*_!'\-]+/, ""))
    .filter(Boolean)
    .join(" ");
}

function walk(root: string, match: (name: string) => boolean, out: string[]): void {
  let entries: fs.Dirent[];
  try {
    entries = fs.readdirSync(root, { withFileTypes: true });
  } catch {
    return; // path (or a parent) doesn't exist on this machine
  }
  for (const e of entries) {
    const full = path.join(root, e.name);
    if (e.isDirectory()) walk(full, match, out);
    else if (match(e.name)) out.push(full);
  }
}

/** Files named acad*.pgp under %APPDATA%/Autodesk/AutoCAD* (includes the LT pgp and the synonym DBs). */
function acadPgps(appdata: string): string[] {
  const autodesk = path.join(appdata, "Autodesk");
  let dirs: string[];
  try {
    dirs = fs.readdirSync(autodesk, { withFileTypes: true }).filter((d) => d.isDirectory() && /^AutoCAD/i.test(d.name)).map((d) => d.name);
  } catch {
    return [];
  }
  const out: string[] = [];
  for (const d of dirs) walk(path.join(autodesk, d), (n) => /^acad.*\.pgp$/i.test(n), out);
  return out;
}

/** Rhino settings files named settings-Scheme__Default.xml under %APPDATA%/McNeel/Rhinoceros. */
function rhinoSettings(appdata: string): string[] {
  const base = path.join(appdata, "McNeel", "Rhinoceros");
  const out: string[] = [];
  walk(base, (n) => n === "settings-Scheme__Default.xml", out);
  return out;
}

function asAlias(command: string, description: string | null): Binding {
  return { kind: "alias", trigger: "", command, description, source: "user" };
}

/** Every command we know about for an app: its bundled pack plus the user's real alias files. */
export function collect(app: App, appdata: string): Binding[] {
  const out: Binding[] = [];
  const packPath = path.join(ROOT, "packs", `${app}-default.json`);
  const pack = JSON.parse(fs.readFileSync(packPath, "utf8")) as { bindings?: Binding[] };
  for (const b of pack.bindings ?? []) out.push({ ...b, source: "bundled" });

  if (app === "autocad") {
    for (const f of acadPgps(appdata)) for (const cmd of parsePgp(fs.readFileSync(f, "utf8"))) out.push(asAlias(cmd, null));
  } else if (app === "rhino") {
    for (const f of rhinoSettings(appdata)) for (const cmd of parseRhinoAliases(fs.readFileSync(f, "utf8"))) out.push(asAlias(cmd, displayName(cmd)));
  }
  return out;
}

export interface BuildResult {
  data: ExplainData;
  total: number;
  known: number;
}

/** Builds the explain file for an app. Known commands keep the rules' wording (status "rules");
 *  unknown ones get plain=null so the AI author can pick them up. */
export function buildExplain(app: App, appdata: string): BuildResult {
  const byId = new Map<string, Binding>();
  for (const b of collect(app, appdata)) {
    const id = explainId(b.command);
    if (!id) continue;
    const prev = byId.get(id);
    if (!prev || (prev.source === "user" && b.source === "bundled")) byId.set(id, b); // prefer a bundled, described binding
  }
  const entries: Record<string, ExplainDataEntry> = {};
  let known = 0;
  const ids = [...byId.keys()].sort();
  for (const id of ids) {
    const ex = explain(byId.get(id)!);
    if (ex.known) {
      known++;
      entries[id] = { title: ex.title, plain: ex.plain, topic: ex.topic, steps: [], status: "rules" };
    } else {
      entries[id] = { title: null, plain: null, topic: null, steps: [], status: "unknown" };
    }
  }
  return { data: { schema: 1, app, generated: "rules", entries }, total: ids.length, known };
}

/** Writes packs/explain/<app>.json and returns a one-line summary for the console. */
export function writeExplain(app: App, appdata: string, outDir = path.join(ROOT, "packs", "explain")): string {
  const { data, total, known } = buildExplain(app, appdata);
  fs.mkdirSync(outDir, { recursive: true });
  fs.writeFileSync(path.join(outDir, `${app}.json`), JSON.stringify(data, null, 2) + "\n");
  return `${app}: total ${total}, rules-known ${known}, unknown ${total - known}`;
}

describe("export parsing helpers", () => {
  it("parses AutoCAD pgp aliases, skipping comments, external commands and garbage", () => {
    const fixture = [
      "; comment line",
      "DEL,   DEL,  8,File to delete: ,",
      "SH,    ,     1,*OS Command: ,",
      "",
      "A,     *ARC",
      "-ARS,  *-ACTSTOP",
      "c,  *circle",
      "L,     *LINE",
      "L,     *PLINE",
      "BAD,   NOSTAR",
    ].join("\r\n");
    expect(parsePgp(fixture)).toEqual(["ARC", "-ACTSTOP", "circle", "LINE", "PLINE"]);
  });

  it("parses Rhino alias macros out of the AliasList section", () => {
    const fixture =
      '<settings>\r\n<child key="OpenGL"><entry key="AntialiasMode">3</entry></child>\r\n' +
      '<child key="AliasList"><entry key="AliasDictionary"><dictionary>\r\n' +
      '<value key="Z">\'_Zoom</value>\r\n<value key="ZE">\'_Zoom _Extents</value>\r\n' +
      '<value key="G">! _-Grid _ShowGrid _Toggle _Enter</value>\r\n' +
      "</dictionary></entry></child>\r\n</settings>\r\n";
    expect(parseRhinoAliases(fixture)).toEqual(["'_Zoom", "'_Zoom _Extents", "! _-Grid _ShowGrid _Toggle _Enter"]);
    expect(parseRhinoAliases("<settings></settings>")).toEqual([]);
  });

  it("turns a macro into a readable name", () => {
    expect(displayName("! _-Grid _ShowGrid")).toBe("Grid ShowGrid");
  });
});

const EXPORT = process.env.EXPORT === "1";

describe.skipIf(!EXPORT)("export explanations", () => {
  const appdata = process.env.APPDATA ?? "";

  it("writes packs/explain/<app>.json for AutoCAD, Rhino and Photoshop", () => {
    const outDir = path.join(ROOT, "packs", "explain");
    for (const app of APPS) {
      console.log(writeExplain(app, appdata, outDir));
    }
    for (const app of APPS) {
      const written = JSON.parse(fs.readFileSync(path.join(outDir, `${app}.json`), "utf8")) as ExplainData;
      const ids = Object.keys(written.entries);
      expect(written, app).toMatchObject({ schema: 1, app, generated: "rules" });
      expect(ids.length, app).toBeGreaterThan(0);
      // Every key is the canonical id of a real command, and every entry is honest about status.
      for (const id of ids) {
        const e = written.entries[id];
        expect(e.status, `${app}/${id}`).toBe(e.plain ? "rules" : "unknown");
        expect(e.plain === null || typeof e.plain === "string").toBe(true);
        expect(e.steps).toEqual([]);
      }
    }
  });

  it("carries the rule wording for known commands and nulls for unknown ones", () => {
    const rhino = buildExplain("rhino", appdata);
    expect(rhino.data.entries.fillet).toMatchObject({ status: "rules", topic: "Changing shapes" });
    expect(rhino.data.entries.fillet.plain).toMatch(/corner/);

    const autocad = buildExplain("autocad", appdata);
    const unknowns = Object.values(autocad.data.entries).filter((e) => e.plain === null);
    expect(unknowns.length).toBeGreaterThan(0); // real alias files have commands the rules don't know
    expect(unknowns.every((e) => e.status === "unknown" && e.title === null && e.topic === null)).toBe(true);
    expect(autocad.known + unknowns.length).toBe(autocad.total);
  });
});
