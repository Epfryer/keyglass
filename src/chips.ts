import { MOD_COLOR, type Part } from "./keys";

/** Render text + colored keycap chips, e.g. "Hold [Ctrl], then tap a lit key." */
export function renderParts(parts: Part[]): HTMLSpanElement {
  const s = document.createElement("span");
  s.className = "parts";
  for (const p of parts) {
    if ("text" in p) {
      s.append(p.text);
      continue;
    }
    const k = document.createElement("kbd");
    k.className = "chip";
    if ("mod" in p) {
      k.textContent = p.mod;
      k.classList.add("mod");
      k.style.setProperty("--mc", MOD_COLOR[p.mod]);
    } else {
      k.textContent = p.key;
    }
    s.append(k);
  }
  return s;
}
