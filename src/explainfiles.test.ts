import { describe, expect, it } from "vitest";
import { explainFileName, explainFor } from "./explainfiles";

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
