import { describe, expect, it } from "vitest";
import { explainFileName, explainFor, mergeExplain } from "./explainfiles";
import type { ExplainData } from "./plain";

describe("explanation files", () => {
  it("maps app keys to file names", () => {
    expect(explainFileName("rhino")).toBe("rhino.json");
    expect(explainFileName("exe:winword.exe")).toBe("exe_winword.exe.json");
  });
  it("loads bundled files and returns null for unknown apps", () => {
    expect(explainFor("autocad")?.app).toBe("autocad");
    expect(explainFor("photoshop")?.entries).toBeTruthy();
    expect(explainFor("exe:nothing-here.exe")).toBeNull();
    expect(explainFor(null)).toBeNull();
  });
});

describe("merging guessed explanations", () => {
  const e = (title: string, status: "ai-checked" | "ai-guess") => ({ title, plain: title, topic: "Other", steps: [], status });
  const bundled: ExplainData = { schema: 1, app: "paint", generated: "docs", entries: { save: e("Docs save", "ai-checked") } } as ExplainData;
  const guessed: ExplainData = { schema: 1, app: "paint", generated: "menus", entries: { save: e("Guess save", "ai-guess"), crop: e("Guess crop", "ai-guess") } } as ExplainData;
  it("lets doc-checked entries win and fills gaps with guesses", () => {
    const m = mergeExplain(bundled, guessed)!;
    expect(m.entries.save.title).toBe("Docs save");
    expect(m.entries.crop.title).toBe("Guess crop");
  });
  it("works when either side is missing", () => {
    expect(mergeExplain(null, guessed)).toBe(guessed);
    expect(mergeExplain(bundled, null)).toBe(bundled);
    expect(mergeExplain(null, null)).toBeNull();
  });
});
