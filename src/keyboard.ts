import {
  LAYOUT, LAYOUT_HEIGHT, LAYOUT_WIDTH, MOD_COLOR, MOD_KEYS, keyMap, layerColors, layerMods,
  type Binding, type Layer,
} from "./keys";

/** Pixels per key unit. 22.5u x 46px = 1035px, which fits the 1100px overlay window. */
const U = 46;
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
        if (onHover) {
          k.addEventListener("mouseenter", () => onHover(b));
          k.addEventListener("mouseleave", () => onHover(null));
        }
      }
      return k;
    }),
  );
}
