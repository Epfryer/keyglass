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
import { lessonsFor } from "./lessons";
import { aiNotice, appName, appTitle, goldTriggerSet, widgetVisible, type AiStatus } from "./ui";
import { WidgetHost } from "./widgets/host";
import { validateManifest } from "./widgets/manifest";
import { defaultPos, makeDraggable } from "./widgets/drag";
import { Backdrop } from "./backdrop";
import type { ExplainData } from "./plain";
import { moreLines } from "./plain";
import { explainFor, mergeExplain } from "./explainfiles";
import { layerOf, parseTrigger } from "./keys";
import { toRows, type Row } from "./browse";
import { renderStrip, stripModel, type ProgressInfo } from "./learnstrip";
import { isRestoringFocus, keepFocus, tabStops, wrapIndex } from "./focus";
import { fitKeyUnit, normalizeSettings, normalizeTextSize } from "./textsize";
import { keyUnit, setKeyUnit } from "./keyboard";
import { LAYOUT_HEIGHT, LAYOUT_WIDTH } from "./keys";
import { setupSettingsPanel } from "./settingspanel";
import { setupReportPanel } from "./report";

type Mode = "hidden" | "peek" | "palette";
interface OverlayState {
  mode: Mode;
  app: string | null;
  name?: string | null;
  hwnd?: number;
  backdrop?: number | null;
}
interface Settings {
  star_gesture: boolean;
  double_tap_ctrl: boolean;
  first_run_done: boolean;
  track_usage: boolean;
}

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
let activeName: string | null = null;
/** The app runs as administrator: Windows stops KeyGlass from reading its menus or seeing its keys. */
let elevated = false;
let bindings: Binding[] = [];
let counts = new Map<Layer, number>();
let layer: Layer = "Ctrl";
let gold = new Set<string>();
let progress: ProgressInfo = { today: [], gold: [], queue: [], streakWeeks: 0 };
const strip = document.getElementById("learning") as HTMLElement;
function renderLearning(): void {
  if (!activeApp) {
    strip.hidden = true;
    return;
  }
  const rows = toRows(bindings, explain);
  const m = stripModel(progress, rows);
  renderStrip(strip, m, showOnKeyboard, (r) => {
    if (!activeApp) return;
    void invoke("mute_item", { app: activeApp, keys: r.b.trigger });
    progress = { ...progress, nudges: (progress.nudges ?? []).filter(([k]) => k !== r.b.trigger) };
    renderLearning();
  });
  void invoke("js_log", { msg: `learning strip shown=${!strip.hidden} streak=${m.streak ?? "-"} nudge=${m.nudge?.row.b.trigger ?? "-"}` });
}

/** This app's explanations: the bundled pack, plus KeyGlass's own "best guess" file for apps without one. */
let explain: ExplainData | null = null;
async function loadExplain(app: string | null): Promise<ExplainData | null> {
  if (!app) return null;
  const guessed = await invoke<ExplainData | null>("get_user_explain", { app }).catch(() => null);
  const own = explainFor(app);
  // Apps without a doc-checked pack: Microsoft's wording for the standard Windows keys beats a menu-name guess.
  return own ? mergeExplain(own, guessed) : mergeExplain(explainFor("windows"), guessed);
}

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
      btn.dataset.layer = l; // lets keepFocus find this tab again after a re-render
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

/**
 * Re-draw the guide. The keyboard keys, layer tabs and learning-strip buttons are re-created on
 * every call (every open, every progress update), so keep keyboard focus on the same control:
 * re-creating the focused element used to drop focus to <body>.
 */
function render(): void {
  keepFocus($("panel"), renderNow, search);
}

/** px per key unit for the current text size and the room the guide has (A5: the keyboard grows with the text but always fits). */
function keyUnitFor(): number {
  const ts = normalizeTextSize(Number(document.documentElement.dataset.textSize ?? 100));
  const panel = $("panel");
  const cs = getComputedStyle(panel);
  const availW = panel.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight);
  const box = $("stage").getBoundingClientRect();
  if (availW <= 0 || box.height <= 0) return fitKeyUnit(ts, Infinity, Infinity, LAYOUT_WIDTH, LAYOUT_HEIGHT);
  // The keyboard and the explanation line under it must stay inside the guide.
  const availH = box.bottom - kb.getBoundingClientRect().top - detail.offsetHeight - 8;
  return fitKeyUnit(ts, availW, availH, LAYOUT_WIDTH, LAYOUT_HEIGHT);
}

function renderNow(): void {
  if (!activeApp) {
    instruction.replaceChildren("Click into any app you want to learn (a drawing app, a browser, Notepad…), then open KeyGlass again: double-tap Ctrl, or click its icon by the clock.");
    void invoke("js_log", { msg: "no-app card shown" });
    layersEl.replaceChildren();
  } else {
    instruction.replaceChildren(renderParts(instructionParts(layer)));
    renderTabs();
  }
  detail.textContent = elevated && activeApp
    ? `${appName(activeApp, activeName)} is running as administrator, so Windows doesn't let KeyGlass read its menus or notice which shortcuts you use. The keys shown are still right.`
    : DETAIL_HINT;
  const legend = document.getElementById("gold-legend");
  if (gold.size && activeApp) {
    const chip = legend ?? document.createElement("span");
    chip.id = "gold-legend";
    chip.textContent = "Gold = you know it";
    instruction.append(chip);
  } else if (legend) legend.remove();
  if (activeApp && !bindings.length) {
    kb.replaceChildren(`KeyGlass hasn't found shortcuts for ${appName(activeApp, activeName)} yet. Click “Find more shortcuts” at the top to read its menus.`);
    kb.style.width = "auto";
    kb.style.height = "auto";
  } else {
    const drawKeys = () => renderKeyboard(kb, bindings, layer, (b) => {
      if (!isRestoringFocus()) hoverBinding(b); // focus put back after a re-render is not a new look-up
      detail.textContent = b ? sentence(b) : DETAIL_HINT;
      if (b && document.activeElement?.classList.contains("key")) void invoke("js_log", { msg: `key focus ${b.trigger}` });
    }, gold, sentence);
    drawKeys();
    const unit = keyUnitFor();
    if (unit !== keyUnit()) {
      setKeyUnit(unit);
      drawKeys();
    }
  }
  renderLearning();
}

// Apps with a bundled, doc-checked pack; every other app can have its menus read on request.
const BUNDLED_APPS = ["autocad", "rhino", "photoshop"];

/** One plain line about the local AI, only where it matters (apps without a doc-checked pack). */
let aiStatus: AiStatus | null = null;
let aiOn = false;
const notice = document.getElementById("notice") as HTMLElement;
function renderNotice(): void {
  const text = aiNotice(activeApp, BUNDLED_APPS, aiOn, aiStatus);
  notice.textContent = text;
  notice.hidden = !text;
  if (text) void invoke("js_log", { msg: `notice: ${text}` });
}
async function refreshAi(): Promise<void> {
  aiOn = (await invoke<{ ai_explain?: boolean }>("get_settings").catch(() => ({ ai_explain: false }))).ai_explain ?? false;
  aiStatus = await invoke<AiStatus>("get_ai_status").catch(() => null);
  renderNotice();
}
void me.listen<AiStatus>("ai-status", (e) => {
  aiStatus = e.payload;
  aiOn = true;
  renderNotice();
});
const scanBtn = document.getElementById("scan-menus") as HTMLButtonElement;
let scanning = false;
scanBtn.addEventListener("click", async () => {
  if (!activeApp || scanning) return;
  const app = activeApp;
  const before = bindings.length;
  scanning = true;
  scanBtn.disabled = true;
  scanBtn.textContent = "Reading menus…";
  detail.textContent = `Reading ${appName(app, activeName)}'s menus. They'll flash open for a few seconds; nothing is clicked.`;
  try {
    const n = await invoke<number>("scan_menus", { key: app });
    if (activeApp === app) await loadApp(app, activeName);
    detail.textContent = n > before ? `Found ${n - before} more shortcuts (${n} in total).` : `No new shortcuts found. ${n} in total.`;
    void invoke("js_log", { msg: `menuscan done before=${before} after=${n}` });
  } catch (err) {
    detail.textContent = "Couldn't read this app's menus. Some apps don't allow it.";
    void invoke("js_log", { msg: `menuscan failed ${String(err)}` });
  } finally {
    scanning = false;
    scanBtn.disabled = false;
    scanBtn.textContent = "Find more shortcuts";
  }
});

async function loadApp(app: string | null, name?: string | null): Promise<void> {
  activeApp = app;
  activeName = name ?? (app ? appName(app) : null);
  bindings = app ? await invoke<Binding[]>("get_bindings", { app }) : [];
  counts = layerCounts(bindings);
  layer = app ? pickLayer(app) : "none";
  explain = await loadExplain(app);
  palette.setBindings(bindings, explain, lessonsFor(app));
  palette.setEssentials(app ? await invoke<string[]>("get_essentials", { app }).catch(() => []) : []);
  await refreshAi();
  title.textContent = app ? appTitle(app, activeName) : "No app here";
  scanBtn.hidden = !app || BUNDLED_APPS.includes(app);
  if (!scanning) scanBtn.textContent = "Find more shortcuts";
  if (!scanBtn.hidden) requestAnimationFrame(() => {
    const r = scanBtn.getBoundingClientRect(); // for the desktop test, which clicks it
    void invoke("js_log", { msg: `scan-button at ${Math.round(r.left + r.width / 2)},${Math.round(r.top + r.height / 2)} rows=${bindings.length}` });
  });
  render();
}

/** Picked from the list: show it on the keyboard (switch to its key group and flash the key). */
function showOnKeyboard(r: Row): void {
  if (activeApp) void invoke("record_lookup", { app: activeApp, keys: r.b.trigger });
  const how = sentence(r.b).split(" → ")[0];
  const say = () => (detail.textContent = [`${how} → ${r.ex.title}. ${r.ex.plain}`, ...moreLines(r.ex)].join("  ·  "));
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

let hoverTimer: number | undefined;
function hoverBinding(b: Binding | null): void {
  if (hoverTimer !== undefined) window.clearTimeout(hoverTimer);
  if (b && activeApp) hoverTimer = window.setTimeout(() => void invoke("record_lookup", { app: activeApp, keys: b.trigger }), 1000);
}

const palette = setupPalette(search, $("dropdown"), showOnKeyboard);
function toggleList(): void {
  if (document.body.dataset.mode !== "palette") return;
  palette.toggle();
  search.focus();
}
title.addEventListener("mousedown", (e) => {
  e.preventDefault();
  toggleList();
});
title.addEventListener("keydown", (e) => {
  if (e.key !== "Enter" && e.key !== " ") return;
  e.preventDefault(); // handled here, so no synthetic click follows
  void invoke("js_log", { msg: `app-name ${e.key === " " ? "Space" : "Enter"}` });
  toggleList();
});
title.addEventListener("focus", () => void invoke("js_log", { msg: "focus app-name" }));

async function apply(s: OverlayState): Promise<void> {
  settingsPanel.close(false); // every open starts on the guide itself
  await settingsPanel.sync().catch(() => undefined); // text size (may have changed since the last open)
  if (s.app !== activeApp || s.name !== activeName) await loadApp(s.app, s.name);
  document.body.dataset.closing = "";
  document.body.dataset.mode = s.mode;
  hint.textContent = HINTS[s.mode];
  if (s.mode === "palette") void backdrop.show(s.backdrop).catch((err) => void invoke("js_log", { msg: `backdrop failed: ${String(err)}` }));
  else backdrop.clear();
  palette.reset();
  if (s.mode === "palette") search.focus();
  if (s.mode !== "hidden") {
    await maybeShowFirstRun();
    await refreshProgress();
    const problems = await invoke<string[]>("get_diagnostics").catch(() => []);
    const line = $("problems");
    line.hidden = problems.length === 0;
    line.textContent = problems.length ? 'Something isn’t working. Open ? → Startup and troubleshooting to read or copy details.' : '';
  }
  widgetSlot.hidden = !widgetVisible(palette.isOpen());
  // The awaits above re-draw the guide; make sure the open still ends with focus in the search box
  // (unless the welcome card or the user already put it somewhere on purpose).
  if (s.mode === "palette" && firstRun.hidden && !settingsPanel.isOpen() && (!document.activeElement || document.activeElement === document.body)) search.focus();
  if (s.mode === "palette") void invoke("js_log", { msg: `guide open: focus on ${focusName()}` });
  requestAnimationFrame(() => {
    checkLayout();
    widgetDrag?.place();
  });
}

/** For the desktop tests: what has keyboard focus right now. */
function focusName(): string {
  const a = document.activeElement as HTMLElement | null;
  if (!a || a === document.body) return "nothing";
  return a.id ? `#${a.id}` : a.dataset.key ? `key ${a.dataset.key}` : a.tagName.toLowerCase();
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
  if (!firstRun.hidden) ($("first-run-ok") as HTMLButtonElement).focus(); // keyboard and screen-reader users start on the card
  ($("track-usage") as HTMLInputElement).checked = s.track_usage === true;
  $("first-run-lesson").hidden = !activeApp || lessonsFor(activeApp).length === 0;
}
$("first-run-ok").addEventListener("click", () => {
  void invoke<Settings>("get_settings")
    .then((s) => invoke("set_settings", { s: { ...s, first_run_done: true, track_usage: ($("track-usage") as HTMLInputElement).checked } }))
    .then(() => {
      firstRun.hidden = true;
      if (document.body.dataset.mode === "palette") search.focus(); // don't leave keyboard users on nothing
    });
});

$("first-run-lesson").addEventListener("click", () => {
  void invoke<Settings>("get_settings")
    .then(s => invoke("set_settings", { s: { ...s, first_run_done: true, track_usage: ($("track-usage") as HTMLInputElement).checked } }))
    .then(() => { firstRun.hidden = true; palette.startLesson(); })
    .catch(err => { detail.textContent = "Couldn't start the lesson. Please try again."; void invoke("js_log", { msg: `welcome failed: ${String(err)}` }); });
});

// "?" in the guide: help (how to open KeyGlass) and settings (text size, usage, AI, welcome, reset).
const settingsPanel = setupSettingsPanel($<HTMLButtonElement>("help"), {
  getSettings: () => invoke<Partial<Settings>>("get_settings").then(normalizeSettings),
  setSettings: (s) => invoke("set_settings", { s }),
  resetProgress: async () => {
    await invoke("reset_progress");
    await refreshProgress();
  },
  showWelcome: () => enqueue(maybeShowFirstRun),
  onTextSize: () => render(),
  log: (msg) => void invoke("js_log", { msg }),
  packs: {
    list: () => invoke("list_user_packs"),
    save: (json) => invoke("save_user_pack", { json }),
    export: (json) => invoke("export_user_pack", { json }),
  },
  maintenance: {
    startupEnabled: () => invoke<boolean>("get_startup"),
    setStartup: (enabled) => invoke("set_startup", { enabled }),
    refresh: () => invoke("refresh_shortcuts"),
    diagnostics: () => invoke<string[]>("get_diagnostics"),
    copy: (text) => navigator.clipboard.writeText(text),
  },
});
void settingsPanel.sync().catch(() => undefined);

const widgetSlot = $("widgets");
const backdrop = new Backdrop($<HTMLCanvasElement>("backdrop"));
const stage = $("stage");
let widgetDrag: { place: () => void } | null = null;

/** A glass card with a drag bar; the widget's own page goes inside it. */
function widgetFrame(id: string, name: string): { frame: HTMLElement; body: HTMLElement } {
  const frame = document.createElement("div");
  frame.className = "widget";
  frame.dataset.widget = id;
  const bar = document.createElement("div");
  bar.className = "wbar";
  bar.title = "Drag to move · double-click to put it back";
  const label = document.createElement("span");
  label.textContent = name;
  const grip = document.createElement("span");
  grip.className = "grip";
  bar.append(label, grip);
  const body = document.createElement("div");
  frame.append(bar, body);
  widgetSlot.append(frame);
  widgetDrag = makeDraggable({
    id,
    el: frame,
    handle: bar,
    origin: () => { const r = stage.getBoundingClientRect(); return { x: r.left, y: r.top }; },
    fallback: () => {
      const r = stage.getBoundingClientRect();
      const below = Math.max(search.getBoundingClientRect().bottom, document.querySelector("header")!.getBoundingClientRect().bottom);
      return defaultPos({ left: r.left, top: r.top, w: r.width }, below, { w: frame.offsetWidth, h: frame.offsetHeight }, { w: window.innerWidth, h: window.innerHeight });
    },
  });
  return { frame, body };
}
const widgetHost = new WidgetHost({
  activeApp: async () => activeApp ? { key: activeApp, name: appName(activeApp, activeName ?? null) } : null,
  shortcuts: async () => toRows(bindings, explain).map((r) => ({ keys: r.b.trigger, title: r.ex.title, plain: r.ex.plain })),
  progress: async () => progress,
  showTip: (text) => { detail.textContent = text; },
}, (_id, permission) => ["active-app", "read-shortcuts", "read-progress", "show-tip"].includes(permission));

void fetch("/widgets/today3/widget.json")
  .then((response) => response.json() as Promise<unknown>)
  .then((raw) => {
    const checked = validateManifest(raw);
    if (!checked.ok) throw new Error(checked.errors.join(", "));
    const { body } = widgetFrame(checked.manifest.id, checked.manifest.name);
    widgetHost.mount(body, checked.manifest, "/widgets/today3");
    requestAnimationFrame(() => widgetDrag?.place());
  })
  .catch((err) => void invoke("js_log", { msg: `widget mount failed: ${String(err)}` }));

async function refreshProgress(): Promise<void> {
  if (!activeApp) return;
  progress = await invoke<typeof progress>("get_progress", { app: activeApp });
  gold = goldTriggerSet(progress.gold);
  render();
  widgetHost.broadcast("progress-changed");
}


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
  widgetSlot.hidden = !widgetVisible(palette.isOpen());
  if (palette.isOpen()) {
    requestAnimationFrame(() => {
      checkLayout();
      void invoke("js_log", { msg: `dropdown open rows=${document.querySelectorAll("#results .row").length} filters=${document.querySelectorAll("#dropdown .filter").length}` });
    });
  }
}).observe(document.body, { attributes: true, attributeFilter: ["data-dropdown"] });

// One shared overlay window: Rust re-targets it to a different app window on every show and
// tells us which app, so the bindings are reloaded for that app before it is drawn.
void me.listen<{ app: string | null; name?: string | null; hwnd: number; elevated?: boolean }>("target-changed", (e) => enqueue(async () => {
  elevated = !!e.payload.elevated;
  await loadApp(e.payload.app, e.payload.name);
  widgetHost.broadcast("app-changed");
  await refreshProgress();
}));
document.addEventListener("kg-lesson", (e) => void invoke("js_log", { msg: (e as CustomEvent<string>).detail }));
void me.listen<OverlayState>("overlay-show", (e) => enqueue(() => apply(e.payload)));
void me.listen<{ app: string }>("bindings-changed", (e) => enqueue(async () => {
  if (e.payload.app === activeApp) await loadApp(activeApp, activeName);
}));
// KeyGlass finished writing "best guess" explanations for this app in the background.
void me.listen<{ app: string }>("explain-changed", (e) => enqueue(async () => {
  if (e.payload.app === activeApp) await loadApp(activeApp, activeName);
}));
void me.listen<{ app: string }>("progress-changed", (e) => enqueue(async () => {
  if (e.payload.app === activeApp) await refreshProgress();
}));
void invoke<OverlayState | null>("overlay_state").then((s) => s && enqueue(() => apply(s)));

// Tray -> "Send my usage data…": shows the exact JSON that would be sent, then Copy or
// Save to Desktop. Nothing is uploaded; the preview is the whole feature today.
const reportPanel = setupReportPanel({
  preview: () => invoke("report_preview"),
  save: () => invoke<string>("report_save"),
  copy: (text) => navigator.clipboard.writeText(text),
  log: (msg) => void invoke("js_log", { msg }),
});
void me.listen("open-report", () => void reportPanel.open());

let closing = false;
/** Closing from inside the guide: un-blur and fade out, then hide (Rust-side closes are instant). */
const close = () => {
  if (closing) return;
  closing = true;
  const animate = document.body.dataset.mode === "palette";
  if (animate) document.body.dataset.closing = "1";
  void (animate ? backdrop.unblur() : Promise.resolve())
    .then(() => {
      backdrop.clear();
      return invoke("hide_overlay");
    })
    .catch((err) => void invoke("js_log", { msg: `hide_overlay failed: ${String(err)}` }))
    .finally(() => { closing = false; });
};
void me.listen("overlay-hide", () => {
  backdrop.clear();
  document.body.dataset.mode = "hidden";
  document.body.dataset.closing = "";
});
// Clicking the blurred app behind the guide closes the guide (like clicking outside a dialog).
window.addEventListener("mousedown", (e) => {
  if (document.body.dataset.mode !== "palette" || e.button !== 0) return;
  const t = e.target as HTMLElement;
  if (t.closest("#panel, .widget, #first-run, #kg-settings")) return;
  close();
});
$("close").addEventListener("click", close);
const ctrlTap = new CtrlDoubleTap();
window.addEventListener("keydown", (e) => {
  // The welcome card holds keyboard focus until it's dismissed (Tab cycles inside the card).
  if (e.key === "Tab" && !firstRun.hidden) {
    const items = [...firstRun.querySelectorAll<HTMLElement>("button, input, a[href]")].filter((el) => !el.hasAttribute("disabled"));
    if (items.length) {
      e.preventDefault();
      const i = items.indexOf(document.activeElement as HTMLElement);
      items[(i + (e.shiftKey ? -1 : 1) + items.length) % items.length].focus();
      void invoke("js_log", { msg: "welcome card keeps focus" });
    }
    return;
  }
  // Nothing focused yet (the window was activated by Windows, not by a click): the first Tab or
  // typed letter goes to the search box, so keyboard users always have a place to start.
  const nothing = !document.activeElement || document.activeElement === document.body;
  if (nothing && document.body.dataset.mode === "palette" && firstRun.hidden && (e.key === "Tab" || (e.key.length === 1 && !e.ctrlKey && !e.altKey))) {
    if (e.key === "Tab") e.preventDefault();
    search.focus();
    void invoke("js_log", { msg: "focus search" });
  }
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
// Tab and Shift+Tab wrap around inside the guide. Without this, Tab past the last control (or
// Shift+Tab before the first) leaves the page: WebView2 hands focus to the host window and the page
// forgets its focused element, so the next key lands on nothing.
window.addEventListener("keydown", (e) => {
  if (e.key !== "Tab" || e.defaultPrevented || document.body.dataset.mode !== "palette" || !firstRun.hidden || settingsPanel.isOpen()) return;
  const stops = tabStops($("panel"));
  const j = wrapIndex(stops.length, stops.indexOf(document.activeElement as HTMLElement), e.shiftKey);
  if (j === null) return;
  e.preventDefault();
  stops[j].focus();
});
// The window is re-sized on every open (and with the text size): re-fit the keyboard if needed.
window.addEventListener("resize", () => {
  if (activeApp && bindings.length && keyUnitFor() !== keyUnit()) render();
});
window.addEventListener("mousedown", () => ctrlTap.other());
window.addEventListener("blur", () => ctrlTap.reset());
// The guide's window is activated after apply() ran, so focus the search again once it is: keyboard and
// screen-reader users start in the search box instead of on nothing.
window.addEventListener("focus", () => {
  if (document.body.dataset.mode === "palette" && firstRun.hidden && (document.activeElement === document.body || !document.activeElement)) {
    search.focus();
    void invoke("js_log", { msg: "focus search" });
  }
});
