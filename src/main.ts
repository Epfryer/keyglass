import "./styles.css";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Binding, Layer } from "./keys";
import { renderKeyboard } from "./keyboard";
import { setupPalette } from "./palette";

const APP_NAMES: Record<string, string> = { autocad: "AutoCAD", rhino: "Rhino", photoshop: "Photoshop" };
const DEFAULT_LAYER: Record<string, Layer> = { autocad: "Ctrl", rhino: "Ctrl", photoshop: "none" };

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const kb = $("keyboard");
const title = $("app-name");
const search = $<HTMLInputElement>("search");
const layerButtons = [...document.querySelectorAll<HTMLButtonElement>("[data-layer]")];

let activeApp: string | null = null;
let bindings: Binding[] = [];
let layer: Layer = "Ctrl";

function render(): void {
  renderKeyboard(kb, bindings, layer);
  for (const b of layerButtons) b.classList.toggle("active", b.dataset.layer === layer);
}

async function loadApp(app: string | null): Promise<void> {
  activeApp = app;
  bindings = app ? await invoke<Binding[]>("get_bindings", { app }) : [];
  layer = app ? ((localStorage.getItem(`layer:${app}`) as Layer | null) ?? DEFAULT_LAYER[app] ?? "Ctrl") : "Ctrl";
  title.textContent = app ? APP_NAMES[app] ?? app : "No supported app in focus";
  render();
}

for (const btn of layerButtons) {
  btn.addEventListener("click", () => {
    layer = btn.dataset.layer as Layer;
    if (activeApp) localStorage.setItem(`layer:${activeApp}`, layer);
    render();
  });
}

const palette = setupPalette(search, $("results"), () => activeApp);

void listen<string | null>("active-app", (e) => void loadApp(e.payload));
void listen<{ mode: "peek" | "palette"; app: string | null }>("overlay-show", async (e) => {
  if (e.payload.app !== activeApp) await loadApp(e.payload.app);
  document.body.dataset.mode = e.payload.mode;
  if (e.payload.mode === "palette") {
    search.value = "";
    search.focus();
    await palette.refresh();
  }
});
window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") void invoke("hide_overlay");
});

void invoke<string | null>("get_active").then(loadApp);
