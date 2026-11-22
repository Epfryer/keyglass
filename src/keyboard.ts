import {
  LAYOUT, LAYOUT_HEIGHT, LAYOUT_WIDTH, MOD_COLOR, MOD_KEYS, keyMap, layerColors, layerMods,
  type Binding, type Layer,
} from "./keys";

/** Pixels per key unit. 22.5u x 46px = 1035px, which fits the 1100px overlay window at normal
 *  text size; bigger text sizes make the keys bigger (see textsize.ts fitKeyUnit / setKeyUnit). */
let U = 46;
/** Key size in px per key unit for the next renderKeyboard() call. */
export function setKeyUnit(px: number): void {
  U = px;
}
export function keyUnit(): number {
  return U;
}
const GAP = 4;

/**
 * Draws the full keyboard for one layer:
 * - the layer's modifier keys are solid in their color and say HOLD,
 * - keys that do something are tinted the same color,
 * - every other key fades back.
 */
export function renderKeyboard(
  el: HTMLElement,
  bindings: Binding[],
  layer: Layer,
  onHover?: (b: Binding | null) => void,
  gold: ReadonlySet<string> = new Set(),
  speak: (b: Binding) => string = (b) => `${spoken(b.trigger)}: ${b.description ?? b.command}`,
): void {
  const map = keyMap(bindings, layer);
  const colors = layerColors(layer);
  const held = new Map<string, string>();
  for (const m of layerMods(layer)) for (const id of MOD_KEYS[m]) held.set(id, MOD_COLOR[m]);
  el.style.width = `${LAYOUT_WIDTH * U}px`;
  el.style.height = `${LAYOUT_HEIGHT * U}px`;
  el.style.setProperty("--c1", colors[0]);
  el.style.setProperty("--c2", colors[colors.length - 1]);
  el.replaceChildren(
    ...LAYOUT.map((spec) => {
      const b = map.get(spec.id);
      const heldColor = held.get(spec.id);
      const k = document.createElement("div");
      k.className = "key" + (b ? " bound" : heldColor ? " held" : " dim") + (b && gold.has(b.trigger) ? " gold" : "");
      k.dataset.key = spec.id;
      k.style.left = `${spec.x * U}px`;
      k.style.top = `${spec.y * U}px`;
      k.style.width = `${spec.w * U - GAP}px`;
      k.style.height = `${spec.h * U - GAP}px`;
      const cap = document.createElement("span");
      cap.className = "cap";
      cap.textContent = spec.label;
      k.append(cap);
      if (heldColor) {
        k.style.setProperty("--mc", heldColor);
        const hold = document.createElement("span");
        hold.className = "hold";
        hold.textContent = "HOLD";
        k.append(hold);
      }
      if (b) {
        const label = document.createElement("span");
        label.className = "label";
        label.textContent = b.description ?? b.command;
        k.append(label);
        k.tabIndex = -1;
        k.setAttribute("role", "button");
        k.setAttribute("aria-label", speak(b));
        if (onHover) {
          k.addEventListener("mouseenter", () => onHover(b));
          k.addEventListener("mouseleave", () => onHover(null));
          k.addEventListener("focus", () => onHover(b));
        }
      }
      return k;
    }),
  );
  // One Tab stop for the whole keyboard; arrow keys move between keys that do something.
  const keys = [...el.querySelectorAll<HTMLElement>(".key.bound")];
  if (keys[0]) keys[0].tabIndex = 0;
  el.setAttribute("role", "group");
  el.setAttribute("aria-label", "Keyboard. Use the arrow keys to hear what each lit key does.");
  el.onkeydown = (e) => {
    const cur = e.target as HTMLElement;
    const next = nextKey(keys.map(box), keys.indexOf(cur), e.key);
    if (next < 0) return;
    e.preventDefault();
    cur.tabIndex = -1;
    keys[next].tabIndex = 0;
    keys[next].focus();
  };
}

const box = (k: HTMLElement) => ({ x: parseFloat(k.style.left), y: parseFloat(k.style.top) });

/** "Ctrl+Shift+S" read aloud: "Ctrl plus Shift plus S". */
export function spoken(trigger: string): string {
  const plusKey = trigger.endsWith("++");
  const parts = (plusKey ? trigger.slice(0, -2) : trigger).split("+").map((p) => p.trim()).filter(Boolean);
  return [...parts, ...(plusKey ? ["Plus"] : [])].join(" plus ");
}

/** Arrow-key move between lit keys: Left/Right along the row, Up/Down to the nearest key in the next row. -1: no move. */
export function nextKey(pos: { x: number; y: number }[], i: number, key: string): number {
  if (i < 0 || !pos.length) return -1;
  const me = pos[i];
  const order = pos.map((_, j) => j).sort((a, b) => pos[a].y - pos[b].y || pos[a].x - pos[b].x);
  const at = order.indexOf(i);
  if (key === "ArrowRight") return order[Math.min(at + 1, order.length - 1)];
  if (key === "ArrowLeft") return order[Math.max(at - 1, 0)];
  if (key === "Home") return order[0];
  if (key === "End") return order[order.length - 1];
  if (key !== "ArrowUp" && key !== "ArrowDown") return -1;
  const down = key === "ArrowDown";
  const rows = [...new Set(pos.map((p) => p.y))].sort((a, b) => a - b);
  const row = rows[rows.indexOf(me.y) + (down ? 1 : -1)];
  if (row === undefined) return i;
  let best = -1;
  pos.forEach((p, j) => {
    if (p.y === row && (best < 0 || Math.abs(p.x - me.x) < Math.abs(pos[best].x - me.x))) best = j;
  });
  return best;
}
