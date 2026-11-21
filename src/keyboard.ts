import { LAYOUT, LAYOUT_HEIGHT, LAYOUT_WIDTH, keyMap, type Binding, type Layer } from "./keys";

/** Pixels per key unit. 22.5u x 46px = 1035px, which fits the 1100px overlay window. */
const U = 46;
const GAP = 4;

export function renderKeyboard(el: HTMLElement, bindings: Binding[], layer: Layer): void {
  const map = keyMap(bindings, layer);
  el.style.width = `${LAYOUT_WIDTH * U}px`;
  el.style.height = `${LAYOUT_HEIGHT * U}px`;
  el.replaceChildren(
    ...LAYOUT.map((spec) => {
      const b = map.get(spec.id);
      const k = document.createElement("div");
      k.className = "key" + (b ? " bound" : "");
      k.style.left = `${spec.x * U}px`;
      k.style.top = `${spec.y * U}px`;
      k.style.width = `${spec.w * U - GAP}px`;
      k.style.height = `${spec.h * U - GAP}px`;
      const cap = document.createElement("span");
      cap.className = "cap";
      cap.textContent = spec.label;
      k.append(cap);
      if (b) {
        const label = document.createElement("span");
        label.className = "label";
        label.textContent = b.description ?? b.command;
        k.title = `${b.trigger} → ${b.command}`;
        k.append(label);
      }
      return k;
    }),
  );
}
