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

/** Key ids used by packs (last token of a trigger, uppercased) must appear here. */
export const ROWS: string[][] = [
  ["ESC", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "DELETE"],
  ["`", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "=", "BACKSPACE"],
  ["TAB", "Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P", "[", "]", "\\"],
  ["CAPS", "A", "S", "D", "F", "G", "H", "J", "K", "L", ";", "'", "ENTER"],
  ["SHIFT", "Z", "X", "C", "V", "B", "N", "M", ",", ".", "/", "RSHIFT"],
  ["CTRL", "WIN", "ALT", "SPACE", "RALT", "RCTRL"],
];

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
  return { mods, key: last.toUpperCase() };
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
