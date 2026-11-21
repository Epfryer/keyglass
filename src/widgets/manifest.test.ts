import { describe, expect, it } from "vitest";
import bundled from "../../public/widgets/today3/widget.json";
import { validateManifest, type WidgetManifest } from "./manifest";

const valid: WidgetManifest = {
  schema: 1,
  id: "today3",
  name: "Today's 3 keys",
  version: "1.0.0",
  author: "D.EF",
  description: "Three useful shortcuts for today.",
  entry: "index.html",
  permissions: ["active-app", "read-progress", "read-shortcuts"],
  size: { w: 260, h: 150 },
};

describe("validateManifest", () => {
  it("accepts a valid manifest", () => {
    expect(validateManifest(valid)).toEqual({ ok: true, manifest: valid });
  });

  it("accepts the bundled widget manifest", () => {
    const result = validateManifest(bundled);
    expect(result.ok).toBe(true);
    if (result.ok) expect(result.manifest.id).toBe("today3");
  });

  it("reports unknown permissions and fields", () => {
    const result = validateManifest({ ...valid, permissions: ["network"], extra: true });
    expect(result.ok).toBe(false);
    if (!result.ok) {
      expect(result.errors).toContain("unknown permission: network");
      expect(result.errors).toContain("unknown field: extra");
    }
  });

  it("rejects unsafe ids, entries, versions, and sizes", () => {
    const result = validateManifest({ ...valid, id: "Bad_ID", entry: "../app.html", version: "next", size: { w: 601, h: 59 } });
    expect(result.ok).toBe(false);
    if (!result.ok) {
      expect(result.errors).toEqual(expect.arrayContaining([
        "id must be 3-40 lowercase letters, numbers, or hyphens",
        "entry must be a relative .html path without '..', a leading '/', or a URL scheme",
        "version must be semantic versioning like 1.0.0",
        "size width must be between 120 and 600",
        "size height must be between 60 and 400",
      ]));
    }
  });
});
