import type { ExplainData } from "./plain";

// Every packs/explain/<file>.json is bundled. File name = app key with ":" written as "_"
// ("autocad.json", "notepad.json", "exe_winword.exe.json").
const files = import.meta.glob<ExplainData>("../packs/explain/*.json", { eager: true, import: "default" });

/** File name used for an app key's explanation file. */
export function explainFileName(app: string): string {
  return `${app.replace(/:/g, "_")}.json`;
}

const byName = new Map(Object.entries(files).map(([path, data]) => [path.split("/").pop() ?? path, data]));

/** Explanations for an app, or null when no file exists. */
export function explainFor(app: string | null | undefined): ExplainData | null {
  return app ? (byName.get(explainFileName(app)) ?? null) : null;
}

/** Bundled (doc-checked) entries win; the app's own "best guess" file only fills the gaps. */
export function mergeExplain(bundled: ExplainData | null, guessed: ExplainData | null | undefined): ExplainData | null {
  if (!guessed?.entries) return bundled;
  if (!bundled) return guessed;
  return { ...bundled, entries: { ...guessed.entries, ...bundled.entries } };
}
