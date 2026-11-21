import { invoke } from "@tauri-apps/api/core";
import { renderParts } from "./chips";
import { triggerParts, type Binding } from "./keys";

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
        const how = document.createElement("span");
        how.className = "how";
        how.append(renderParts(triggerParts(b)));
        const what = document.createElement("span");
        what.textContent = b.description ?? b.command;
        const cmd = document.createElement("span");
        cmd.className = "desc";
        cmd.textContent = b.description && b.description !== b.command ? b.command : "";
        li.append(how, what, cmd);
        return li;
      }),
    );
  }
  input.addEventListener("input", () => void refresh());
  return { refresh };
}
