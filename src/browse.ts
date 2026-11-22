// Browsing and searching the shortcut list: filters by "how you do it" and by topic, and a
// forgiving search over plain-English text (so "make a copy" or "round corner" works).
import { layerOf, parseTrigger, type Binding, type Layer } from "./keys";
import { explainFromData, TOPICS, type ExplainData, type Explained, type Topic } from "./plain";

/** How you perform it: a keyboard layer, or typing a command alias. */
export type How = Layer | "typed";
export const HOW_ORDER: How[] = ["none", "Ctrl", "Shift", "Alt", "Ctrl+Shift", "Ctrl+Alt", "Other", "typed"];

export interface Row {
  b: Binding;
  how: How;
  ex: Explained;
}

export function howOf(b: Binding): How {
  if (b.kind === "alias") return "typed";
  const p = parseTrigger(b.trigger);
  return p ? layerOf(p.mods) : "Other";
}

export function toRows(bindings: Binding[], data?: ExplainData | null): Row[] {
  return bindings.map((b) => ({ b, how: howOf(b), ex: explainFromData(b, data) }));
}

/** Counts per filter value, in display order, empty ones left out. */
export function howCounts(rows: Row[]): [How, number][] {
  return HOW_ORDER.map((h) => [h, rows.filter((r) => r.how === h).length] as [How, number]).filter(([, n]) => n > 0);
}

export function topicCounts(rows: Row[]): [Topic, number][] {
  return TOPICS.map((t) => [t, rows.filter((r) => r.ex.topic === t).length] as [Topic, number]).filter(([, n]) => n > 0);
}

export interface Filter {
  /** "Start here": only the app's beginner essentials (triggers, as in Binding.trigger). */
  start?: Set<string> | null;
  how: How | "all";
  topic: Topic | "all";
  query: string;
}

const norm = (s: string) => s.toLowerCase().replace(/[^a-z0-9%+ ]/g, " ").replace(/\s+/g, " ").trim();
const STOP = new Set(["a", "an", "the", "to", "i", "my", "how", "do", "want", "make", "of", "it", "is", "can"]);

function score(r: Row, words: string[], raw: string): number {
  const title = norm(r.ex.title);
  const trig = norm(r.b.trigger);
  const hay = `${title} ${norm(r.ex.plain)} ${norm(r.b.command)} ${trig} ${norm(r.ex.topic)} ${norm(r.ex.words ?? "")}`;
  let s = 0;
  for (const w of words) {
    if (!hay.includes(w)) return 0; // every word must appear somewhere
    if (title.split(" ").some((t) => t.startsWith(w))) s += 10;
    else if (norm(r.b.command).includes(w)) s += 5;
    else s += 2;
  }
  if (trig === raw) s += 50; // typed the exact shortcut or alias, e.g. "ze"
  if (title === raw) s += 30;
  return s;
}

/** Rows to show for a filter. With a query: best matches first. Without: grouped by topic. */
export function browse(rows: Row[], f: Filter): Row[] {
  let out = rows.filter((r) => (!f.start || f.start.has(r.b.trigger.toLowerCase())) && (f.how === "all" || r.how === f.how) && (f.topic === "all" || r.ex.topic === f.topic));
  const raw = norm(f.query);
  if (raw) {
    let words = raw.split(" ").filter((w) => !STOP.has(w));
    if (!words.length) words = raw.split(" ");
    const scored = out.map((r) => [r, score(r, words, raw)] as const).filter(([, s]) => s > 0);
    scored.sort((a, b) => b[1] - a[1]);
    return scored.map(([r]) => r);
  }
  const ti = (t: Topic) => TOPICS.indexOf(t);
  const hi = (h: How) => HOW_ORDER.indexOf(h);
  return [...out].sort((a, b) => ti(a.ex.topic) - ti(b.ex.topic) || hi(a.how) - hi(b.how) || a.ex.title.localeCompare(b.ex.title));
}
