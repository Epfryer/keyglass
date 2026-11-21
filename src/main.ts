import "./styles.css";
import { CtrlDoubleTap } from "./ctrltap";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { renderParts } from "./chips";
import {
  instructionParts, layerColors, layerCounts, layerMods, sentence, type Binding, type Layer, type Part,
} from "./keys";
import { renderKeyboard } from "./keyboard";
import { setupPalette } from "./palette";
import { layerOf, parseTrigger } from "./keys";
import type { Row } from "./browse";

type Mode = "hidden" | "peek" | "palette";
interface OverlayState {
  mode: Mode;
  app: string | null;
  hwnd?: number;
}
interface Settings {
  star_gesture: boolean;
  double_tap_ctrl: boolean;
  first_run_done: boolean;
  track_usage: boolean;
}

const APP_NAMES: Record<string, string> = { autocad: "AutoCAD", rhino: "Rhino", photoshop: "Photoshop" };
const DEFAULT_LAYER: Record<string, Layer> = { autocad: "Ctrl", rhino: "Ctrl", photoshop: "none" };
const DETAIL_HINT = "Point at a lit key to see exactly what it does.";
const HINTS: Record<Mode, string> = {
  hidden: "",
  peek: "Let go to hide  ·  tap instead of hold to keep it open",
  palette: "Esc, × or double-tap Ctrl to close",
};

// Report frontend errors to %TEMP%\keyglass.log (release builds have no devtools).
window.addEventListener("error", (e) => void invoke("js_log", { msg: `${e.message} @ ${e.filename}:${e.lineno}` }));
window.addEventListener("unhandledrejection", (e) => void invoke("js_log", { msg: `unhandled: ${String(e.reason)}` }));

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const kb = $("keyboard");
const title = $("app-name");
const hint = $("hint");
const instruction = $("instruction");
const layersEl = $("layers");
const detail = $("detail");
const search = $<HTMLInputElement>("search");
const me = getCurrentWebviewWindow();

let activeApp: string | null | undefined = undefined; // undefined = nothing loaded yet
let bindings: Binding[] = [];
let counts = new Map<Layer, number>();
let layer: Layer = "Ctrl";

function pickLayer(app: string): Layer {
  const saved = localStorage.getItem(`layer:${app}`) as Layer | null;
  if (saved && counts.has(saved)) return saved;
  const def = DEFAULT_LAYER[app];
  if (def && counts.has(def)) return def;
  return counts.keys().next().value ?? "none";
}

function tabLabel(l: Layer): Part[] {
  const mods = layerMods(l);
  if (!mods.length) return [{ text: "Single keys" }];
  const parts: Part[] = [];
  mods.forEach((m, i) => {
    if (i) parts.push({ text: "+" });
    parts.push({ mod: m });
  });
  parts.push({ text: " +" });
  return parts;
}

function renderTabs(): void {
  layersEl.replaceChildren(
    ...[...counts].map(([l, n]) => {
      const btn = document.createElement("button");
      btn.className = "tab" + (l === layer ? " active" : "");
      btn.style.setProperty("--c1", layerColors(l)[0]);
      btn.append(renderParts(tabLabel(l)));
      const c = document.createElement("span");
      c.className = "count";
      c.textContent = String(n);
      btn.append(c);
      btn.addEventListener("click", () => {
        layer = l;
        if (activeApp) localStorage.setItem(`layer:${activeApp}`, l);
        render();
      });
      return btn;
    }),
  );
}

function render(): void {
  if (!activeApp) {
    instruction.replaceChildren("Open AutoCAD, Rhino or Photoshop, click into it, then try again.");
    layersEl.replaceChildren();
  } else {
    instruction.replaceChildren(renderParts(instructionParts(layer)));
    renderTabs();
  }
  detail.textContent = DETAIL_HINT;
  renderKeyboard(kb, bindings, layer, (b) => (detail.textContent = b ? sentence(b) : DETAIL_HINT));
}

async function loadApp(app: string | null): Promise<void> {
  activeApp = app;
  bindings = app ? await invoke<Binding[]>("get_bindings", { app }) : [];
  counts = layerCounts(bindings);
  layer = app ? pickLayer(app) : "none";
  title.textContent = app ? `${APP_NAMES[app] ?? app} shortcuts ▾` : "No supported app here";
  palette.setBindings(bindings);
  render();
}

/** Picked from the list: show it on the keyboard (switch to its key group and flash the key). */
function showOnKeyboard(r: Row): void {
  const how = sentence(r.b).split(" → ")[0];
  const say = () => (detail.textContent = `${how} → ${r.ex.title}. ${r.ex.plain}`);
  say();
  const p = r.b.kind === "shortcut" ? parseTrigger(r.b.trigger) : null;
  if (!p) return;
  const l = layerOf(p.mods);
  if (l !== layer && counts.has(l)) {
    layer = l;
    render();
    say();
  }
  const el = kb.querySelector<HTMLElement>(`[data-key="${CSS.escape(p.key)}"]`);
  if (el) {
    el.classList.remove("flash");
    void el.offsetWidth; // restart the animation
    el.classList.add("flash");
    void invoke("js_log", { msg: `flash ${p.key} layer=${layer}` });
  }
}

const palette = setupPalette(search, $("dropdown"), showOnKeyboard);
title.addEventListener("mousedown", (e) => {
  e.preventDefault();
  if (document.body.dataset.mode !== "palette") return;
  palette.toggle();
  search.focus();
});

async function apply(s: OverlayState): Promise<void> {
  if (s.app !== activeApp) await loadApp(s.app);
  document.body.dataset.mode = s.mode;
  hint.textContent = HINTS[s.mode];
  palette.reset();
  if (s.mode === "palette") search.focus();
  if (s.mode !== "hidden") await maybeShowFirstRun();
  requestAnimationFrame(checkLayout);
}

// The one overlay window is reused for every app window, so updates run strictly in order.
let queue: Promise<void> = Promise.resolve();
function enqueue(job: () => Promise<void>): void {
  queue = queue.then(job).catch((err) => void invoke("js_log", { msg: `overlay update failed: ${String(err)}` }));
}

// First-run card: shown the first time the overlay appears, until "Got it" is pressed.
const firstRun = $("first-run");
async function maybeShowFirstRun(): Promise<void> {
  const s = await invoke<Settings>("get_settings");
  firstRun.hidden = s.first_run_done;
}
$("first-run-ok").addEventListener("click", () => {
  void invoke<Settings>("get_settings")
    .then((s) => invoke("set_settings", { s: { ...s, first_run_done: true } }))
    .then(() => {
      firstRun.hidden = true;
    });
});

// Self-check: the keyboard must fit in the window whenever it is meant to be shown.
// Problems are logged (tests/rhino_check.py fails on them).
function checkLayout(): void {
  const check = (name: string, el: HTMLElement) => {
    const r = el.getBoundingClientRect();
    if (r.height === 0 || r.bottom > window.innerHeight + 1 || r.top < 0) {
      void invoke("js_log", { msg: `layout: ${name} not fully visible (top ${Math.round(r.top)}, bottom ${Math.round(r.bottom)}, window ${window.innerHeight})` });
    }
  };
  check("keyboard", kb);
  if (palette.isOpen()) check("list", $("dropdown"));
}
// Trace for tests/rhino_check.py: when the list opens, report what it shows and check it fits.
new MutationObserver(() => {
  if (palette.isOpen()) {
    requestAnimationFrame(() => {
      checkLayout();
      void invoke("js_log", { msg: `dropdown open rows=${document.querySelectorAll("#results .row").length} filters=${document.querySelectorAll("#dropdown .filter").length}` });
    });
  }
}).observe(document.body, { attributes: true, attributeFilter: ["data-dropdown"] });

// One shared overlay window: Rust re-targets it to a different app window on every show and
// tells us which app, so the bindings are reloaded for that app before it is drawn.
void me.listen<{ app: string | null; hwnd: number }>("target-changed", (e) => enqueue(() => loadApp(e.payload.app)));
void me.listen<OverlayState>("overlay-show", (e) => enqueue(() => apply(e.payload)));
void invoke<OverlayState | null>("overlay_state").then((s) => s && enqueue(() => apply(s)));

const close = () =>
  void invoke("hide_overlay").catch((err) => void invoke("js_log", { msg: `hide_overlay failed: ${String(err)}` }));
$("close").addEventListener("click", close);
const ctrlTap = new CtrlDoubleTap();
window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    if (palette.isOpen()) palette.close(); // first Esc closes the list, second closes the guide
    else close();
  }
  if (e.key === "Control") {
    if (!e.repeat) ctrlTap.down(e.timeStamp);
  } else ctrlTap.other();
});
window.addEventListener("keyup", (e) => {
  if (e.key === "Control" && ctrlTap.up(e.timeStamp)) close();
});
window.addEventListener("mousedown", () => ctrlTap.other());
window.addEventListener("blur", () => ctrlTap.reset());
