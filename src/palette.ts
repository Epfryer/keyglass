import { invoke } from "@tauri-apps/api/core";
import type { Binding } from "./keys";

export function setupPalette(input: HTMLInputElement, list: HTMLElement, getApp: () => string | null) {
  let seq = 0;
  async function refresh(): Promise<void> {
    // Typing swaps the keyboard out for a full-height results list (see styles.css).
    document.body.dataset.searching = input.value.trim() ? "1" : "";
    const app = getApp();
    const mine = ++seq;
    if (!app) {
      list.replaceChildren();
      return;
    }
    const results = await invoke<Binding[]>("search_bindings", { app, query: input.value });
    if (mine !== seq) return; // a newer keystroke already ran
    list.replaceChildren(
      ...results.map((b) => {
        const li = document.createElement("li");
        const k = document.createElement("kbd");
        k.textContent = b.kind === "alias" ? `${b.trigger} ⏎` : b.trigger;
        const c = document.createElement("span");
        c.textContent = b.command;
        const d = document.createElement("span");
        d.className = "desc";
        d.textContent = b.description ?? "";
        li.append(k, c, d);
        return li;
      }),
    );
  }
  input.addEventListener("input", () => void refresh());
  return { refresh };
}
