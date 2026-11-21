export type Mod = "Ctrl" | "Alt" | "Shift" | "Win";
export type Layer = "none" | "Ctrl" | "Shift" | "Alt" | "Ctrl+Shift" | "Ctrl+Alt" | "Other";

export interface Binding {
  kind: "shortcut" | "alias";
  trigger: string;
  command: string;
  description?: string | null;
  category?: string | null;
  source: "bundled" | "user";
}

/** One physical key. x/y/w/h are in key units (1u = one letter key); y=0 is the F-row. */
export interface KeySpec {
  id: string;
  label: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

type Item = string | [string, number] | number; // key (1u) | [key, width] | gap width

const LABELS: Record<string, string> = {
  ESC: "Esc", BACKSPACE: "Backspace", TAB: "Tab", CAPS: "Caps Lock", ENTER: "Enter", SHIFT: "Shift",
  RSHIFT: "Shift", CTRL: "Ctrl", RCTRL: "Ctrl", WIN: "Win", RWIN: "Win", ALT: "Alt", RALT: "Alt",
  MENU: "Menu", SPACE: "Space", PRINTSCREEN: "PrtSc", SCROLLLOCK: "ScrLk", PAUSE: "Pause",
  INSERT: "Ins", HOME: "Home", PAGEUP: "PgUp", DELETE: "Del", END: "End", PAGEDOWN: "PgDn",
  UP: "↑", DOWN: "↓", LEFT: "←", RIGHT: "→", NUMLOCK: "Num", "NUM/": "/", "NUM*": "*", "NUM-": "−",
  "NUM+": "+", NUMENTER: "Enter", "NUM.": ".",
};
for (let i = 0; i <= 9; i++) LABELS[`NUM${i}`] = String(i);

function row(y: number, x: number, items: Item[], out: KeySpec[]): void {
  for (const it of items) {
    if (typeof it === "number") {
      x += it;
      continue;
    }
    const [id, w] = typeof it === "string" ? [it, 1] : it;
    const h = id === "NUM+" || id === "NUMENTER" ? 2 : 1;
    out.push({ id, label: LABELS[id] ?? id, x, y, w, h });
    x += w;
  }
}

const NAV_X = 15.25;
const PAD_X = 18.5;

/** Standard US ANSI full-size (104-key) QWERTY layout. */
export const LAYOUT: KeySpec[] = (() => {
  const k: KeySpec[] = [];
  row(0, 0, ["ESC", 1, "F1", "F2", "F3", "F4", 0.5, "F5", "F6", "F7", "F8", 0.5, "F9", "F10", "F11", "F12"], k);
  row(0, NAV_X, ["PRINTSCREEN", "SCROLLLOCK", "PAUSE"], k);
  row(1.5, 0, ["`", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "=", ["BACKSPACE", 2]], k);
  row(1.5, NAV_X, ["INSERT", "HOME", "PAGEUP"], k);
  row(1.5, PAD_X, ["NUMLOCK", "NUM/", "NUM*", "NUM-"], k);
  row(2.5, 0, [["TAB", 1.5], "Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P", "[", "]", ["\\", 1.5]], k);
  row(2.5, NAV_X, ["DELETE", "END", "PAGEDOWN"], k);
  row(2.5, PAD_X, ["NUM7", "NUM8", "NUM9", "NUM+"], k);
  row(3.5, 0, [["CAPS", 1.75], "A", "S", "D", "F", "G", "H", "J", "K", "L", ";", "'", ["ENTER", 2.25]], k);
  row(3.5, PAD_X, ["NUM4", "NUM5", "NUM6"], k);
  row(4.5, 0, [["SHIFT", 2.25], "Z", "X", "C", "V", "B", "N", "M", ",", ".", "/", ["RSHIFT", 2.75]], k);
  row(4.5, NAV_X + 1, ["UP"], k);
  row(4.5, PAD_X, ["NUM1", "NUM2", "NUM3", "NUMENTER"], k);
  const mod = 1.25;
  row(5.5, 0, [["CTRL", mod], ["WIN", mod], ["ALT", mod], ["SPACE", 6.25], ["RALT", mod], ["RWIN", mod], ["MENU", mod], ["RCTRL", mod]], k);
  row(5.5, NAV_X, ["LEFT", "DOWN", "RIGHT"], k);
  row(5.5, PAD_X, [["NUM0", 2], "NUM."], k);
  return k;
})();

export const LAYOUT_WIDTH = PAD_X + 4; // 22.5u
export const LAYOUT_HEIGHT = 6.5;

/** Key ids grouped by row. Key ids used by packs (last token of a trigger, uppercased) must appear here. */
export const ROWS: string[][] = [...new Set(LAYOUT.map((k) => k.y))].map((y) =>
  LAYOUT.filter((k) => k.y === y).map((k) => k.id),
);

/** Alternative spellings people use in triggers -> layout id. */
const KEY_ALIASES: Record<string, string> = {
  ESCAPE: "ESC", DEL: "DELETE", INS: "INSERT", PGUP: "PAGEUP", PGDN: "PAGEDOWN", PAGEDN: "PAGEDOWN",
  RETURN: "ENTER", PRTSC: "PRINTSCREEN", CAPSLOCK: "CAPS", BKSP: "BACKSPACE",
};

const MOD_ORDER: Mod[] = ["Ctrl", "Alt", "Shift", "Win"];
const NAMED_LAYERS: Layer[] = ["Ctrl", "Shift", "Alt", "Ctrl+Shift", "Ctrl+Alt"];

function normMod(p: string): Mod | null {
  switch (p.toLowerCase()) {
    case "ctrl":
    case "control":
      return "Ctrl";
    case "alt":
      return "Alt";
    case "shift":
      return "Shift";
    case "win":
    case "meta":
      return "Win";
    default:
      return null;
  }
}

export function parseTrigger(t: string): { mods: Mod[]; key: string } | null {
  const parts = t.split("+").map((p) => p.trim()).filter(Boolean);
  const last = parts.pop();
  if (!last) return null;
  const mods: Mod[] = [];
  for (const p of parts) {
    const m = normMod(p);
    if (!m) return null;
    if (!mods.includes(m)) mods.push(m);
  }
  mods.sort((a, b) => MOD_ORDER.indexOf(a) - MOD_ORDER.indexOf(b));
  const key = last.toUpperCase();
  return { mods, key: KEY_ALIASES[key] ?? key };
}

export function layerOf(mods: Mod[]): Layer {
  const k = mods.join("+");
  if (k === "") return "none";
  return (NAMED_LAYERS as string[]).includes(k) ? (k as Layer) : "Other";
}

export function keyMap(bindings: Binding[], layer: Layer): Map<string, Binding> {
  const m = new Map<string, Binding>();
  for (const b of bindings) {
    if (b.kind !== "shortcut") continue;
    const p = parseTrigger(b.trigger);
    if (p && layerOf(p.mods) === layer) m.set(p.key, b);
  }
  return m;
}

// ---- Teaching helpers: one color per modifier, used on keys, tabs, chips and sentences. ----

export const MOD_COLOR: Record<Mod, string> = { Ctrl: "#4ea1ff", Shift: "#3ccf7a", Alt: "#ffb547", Win: "#b98cff" };
export const PLAIN_COLOR = "#e6e6e6";
export const MOD_KEYS: Record<Mod, string[]> = {
  Ctrl: ["CTRL", "RCTRL"],
  Shift: ["SHIFT", "RSHIFT"],
  Alt: ["ALT", "RALT"],
  Win: ["WIN", "RWIN"],
};
/** Tab order, simplest first. "Other" (3+ modifiers) is not shown as a tab. */
export const LAYER_ORDER: Layer[] = ["none", "Ctrl", "Shift", "Alt", "Ctrl+Shift", "Ctrl+Alt"];

export function layerMods(layer: Layer): Mod[] {
  return layer === "none" || layer === "Other" ? [] : (layer.split("+") as Mod[]);
}

/** Colors for a layer's lit keys: one per modifier, or neutral for single keys. */
export function layerColors(layer: Layer): string[] {
  const mods = layerMods(layer);
  return mods.length ? mods.map((m) => MOD_COLOR[m]) : [PLAIN_COLOR];
}

/** How many shortcuts live on each layer; layers with 0 are hidden. */
export function layerCounts(bindings: Binding[]): Map<Layer, number> {
  const counts = new Map<Layer, number>();
  for (const layer of LAYER_ORDER) {
    const n = keyMap(bindings, layer).size;
    if (n > 0) counts.set(layer, n);
  }
  return counts;
}

export type Part = { text: string } | { mod: Mod } | { key: string };

/** Plain-English instruction for a layer, as text + keycap parts. */
export function instructionParts(layer: Layer): Part[] {
  const mods = layerMods(layer);
  if (!mods.length) return [{ text: "Just tap a lit key." }];
  const parts: Part[] = [{ text: "Hold " }];
  mods.forEach((m, i) => {
    if (i) parts.push({ text: " + " });
    parts.push({ mod: m });
  });
  parts.push({ text: ", then tap a lit key." });
  return parts;
}

/** How to perform a binding, as keycap parts: Ctrl+S -> [Ctrl] + [S]; alias ZE -> Type [ZE], then [Enter]. */
export function triggerParts(b: Binding): Part[] {
  if (b.kind === "alias") return [{ text: "Type " }, { key: b.trigger }, { text: ", then " }, { key: "Enter" }];
  const p = parseTrigger(b.trigger);
  if (!p) return [{ key: b.trigger }];
  const label = LAYOUT.find((k) => k.id === p.key)?.label ?? p.key;
  const parts: Part[] = [];
  for (const m of p.mods) parts.push({ mod: m }, { text: " + " });
  parts.push({ key: label });
  return parts;
}

/** Full sentence for a key, e.g. "Hold Ctrl, tap S → Save". */
export function sentence(b: Binding): string {
  const what = b.description ?? b.command;
  if (b.kind === "alias") return `Type ${b.trigger}, then press Enter → ${what}`;
  const p = parseTrigger(b.trigger);
  if (!p) return `${b.trigger} → ${what}`;
  const label = LAYOUT.find((k) => k.id === p.key)?.label ?? p.key;
  return p.mods.length ? `Hold ${p.mods.join(" + ")}, tap ${label} → ${what}` : `Tap ${label} → ${what}`;
}
