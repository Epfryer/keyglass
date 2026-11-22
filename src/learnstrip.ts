import type { Row } from "./browse";

export interface ProgressInfo {
  today: string[];
  gold: string[];
  queue: string[];
  streakWeeks: number;
  /** [keys, times looked up] for shortcuts looked up 3+ times but never pressed. */
  nudges?: [string, number][];
}

export interface StripModel {
  streak: string | null;
  known: string | null;
  nudge: { row: Row; times: number } | null;
}

const find = (rows: Row[], keys: string) => rows.find((r) => r.b.kind === "shortcut" && r.b.trigger.toLowerCase() === keys.toLowerCase());

/** What the learning strip says: the streak, how many you know, and one nudge. */
export function stripModel(p: ProgressInfo, rows: Row[]): StripModel {
  const streak = p.streakWeeks >= 1 ? `${p.streakWeeks}-week streak` : null;
  const known = p.gold.length ? `You know ${p.gold.length} shortcut${p.gold.length === 1 ? "" : "s"} here` : null;
  let nudge: StripModel["nudge"] = null;
  for (const [k, n] of [...(p.nudges ?? [])].sort((a, b) => b[1] - a[1])) {
    const row = find(rows, k);
    if (row) {
      nudge = { row, times: n };
      break;
    }
  }
  return { streak, known, nudge };
}

/** Render the strip. onShow: light the key up on the keyboard; onMute: stop suggesting it. */
export function renderStrip(el: HTMLElement, m: StripModel, onShow: (r: Row) => void, onMute: (r: Row) => void): void {
  const parts: HTMLElement[] = [];
  // Today's 3 has its own widget card; the strip only adds what's new: streak, known count, one nudge.
  for (const t of [m.streak, m.known]) {
    if (!t) continue;
    const s = document.createElement("span");
    s.className = "strip-stat";
    s.textContent = t;
    parts.push(s);
  }
  if (m.nudge) {
    const { row, times } = m.nudge;
    const n = document.createElement("span");
    n.className = "strip-nudge";
    n.textContent = `You've looked up “${row.ex.title}” ${times} times. Next time, try pressing ${row.b.trigger}. `;
    const show = document.createElement("button");
    show.className = "strip-key";
    show.textContent = "Show me";
    show.addEventListener("click", () => onShow(row));
    const ok = document.createElement("button");
    ok.className = "strip-mute";
    ok.textContent = "Stop reminding me";
    ok.addEventListener("click", () => onMute(row));
    n.append(show, " ", ok);
    parts.push(n);
  }
  el.replaceChildren(...parts);
  el.hidden = !parts.length;
}
