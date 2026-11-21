import { ROWS, keyMap, type Binding, type Layer } from "./keys";

export function renderKeyboard(el: HTMLElement, bindings: Binding[], layer: Layer): void {
  const map = keyMap(bindings, layer);
  el.replaceChildren(
    ...ROWS.map((row) => {
      const r = document.createElement("div");
      r.className = "kb-row";
      for (const id of row) {
        const b = map.get(id);
        const k = document.createElement("div");
        k.className = "key" + (b ? " bound" : "") + (id === "SPACE" ? " space" : "");
        const cap = document.createElement("span");
        cap.className = "cap";
        cap.textContent = id;
        k.append(cap);
        if (b) {
          const label = document.createElement("span");
          label.className = "label";
          label.textContent = b.description ?? b.command;
          k.title = `${b.trigger} → ${b.command}`;
          k.append(label);
        }
        r.append(k);
      }
      return r;
    }),
  );
}
