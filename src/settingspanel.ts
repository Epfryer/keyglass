/**
 * The guide's "?" panel (A7): how to open KeyGlass, text size, the two privacy choices,
 * show the welcome card again, and reset learning progress (with a confirm step).
 * A real modal dialog: role=dialog + aria-modal, Tab stays inside, Esc closes, focus goes back
 * to the "?" button.
 */
import { tabStops, wrapIndex } from "./focus";
import { HELP, openWays } from "./helptext";
import { applyTextSize, normalizeSettings, normalizeTextSize, TEXT_SIZES, textSizeLabel, type Settings, type TextSize } from "./textsize";

export interface PanelDeps {
  getSettings(): Promise<Settings>;
  setSettings(s: Settings): Promise<unknown>;
  resetProgress(): Promise<unknown>;
  /** Show the welcome card (its flag has already been cleared). */
  showWelcome(): void | Promise<void>;
  /** The text size changed (re-fit the on-screen keyboard). */
  onTextSize?(n: TextSize): void;
  log?(msg: string): void;
  packs?: {
    list(): Promise<UserPack[]>;
    save(json: string): Promise<UserPack>;
  };
}

export interface UserPack { id: string; name: string; apps: string[]; author: string; version: string; json: string; }

export interface SettingsPanel {
  open(): Promise<void>;
  /** restoreFocus: give focus back to whatever had it before (the "?" button). */
  close(restoreFocus?: boolean): void;
  isOpen(): boolean;
  /** Read the settings and apply the text size (call on every guide open). */
  sync(): Promise<Settings>;
}

function el<K extends keyof HTMLElementTagNameMap>(tag: K, props: Partial<HTMLElementTagNameMap[K]> & { cls?: string } = {}, ...kids: (Node | string)[]): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  const { cls, ...rest } = props;
  if (cls) e.className = cls;
  Object.assign(e, rest);
  e.append(...kids);
  return e;
}

export function setupSettingsPanel(button: HTMLButtonElement, deps: PanelDeps): SettingsPanel {
  const log = (m: string) => deps.log?.(m);
  button.setAttribute("aria-haspopup", "dialog");
  button.setAttribute("aria-expanded", "false");
  button.setAttribute("aria-controls", "kg-settings");

  const title = el("h2", { id: "kg-settings-title" }, HELP.title);
  const intro = el("p", { id: "kg-settings-intro", cls: "kg-intro" }, HELP.intro);
  const x = el("button", { type: "button", cls: "kg-x", title: "Close" }, "×");
  x.setAttribute("aria-label", "Close help and settings");

  const ways = el("ul", { cls: "kg-ways" });
  const openSec = el("section", {}, el("h3", { id: "kg-open-title" }, HELP.openTitle), ways, el("p", { cls: "kg-hint" }, HELP.close));
  openSec.setAttribute("aria-labelledby", "kg-open-title");

  const sizes = el("fieldset", { cls: "kg-sizes" }, el("legend", {}, HELP.sizeTitle));
  for (const n of TEXT_SIZES) {
    const input = el("input", { type: "radio", name: "kg-text-size", value: String(n) });
    sizes.append(el("label", {}, input, ` ${textSizeLabel(n)} (${n}%)`));
  }

  const check = (key: "track_usage" | "ai_explain", label: string, hint: string) => {
    const input = el("input", { type: "checkbox" });
    input.dataset.setting = key;
    const hintId = `kg-hint-${key}`;
    input.setAttribute("aria-describedby", hintId);
    return el("div", { cls: "kg-check" }, el("label", {}, input, ` ${label}`), el("p", { id: hintId, cls: "kg-hint" }, hint));
  };
  const choices = el("section", {}, el("h3", { id: "kg-choices-title" }, HELP.choicesTitle),
    check("track_usage", HELP.usage, HELP.usageHint), check("ai_explain", HELP.ai, HELP.aiHint));
  choices.setAttribute("aria-labelledby", "kg-choices-title");

  const welcome = el("button", { type: "button", cls: "kg-btn" }, HELP.welcome);
  welcome.dataset.act = "welcome";
  const reset = el("button", { type: "button", cls: "kg-btn" }, HELP.reset);
  reset.dataset.act = "reset";
  reset.setAttribute("aria-expanded", "false");
  reset.setAttribute("aria-controls", "kg-confirm");
  const yes = el("button", { type: "button", cls: "kg-btn kg-danger" }, HELP.resetYes);
  yes.dataset.act = "reset-yes";
  const no = el("button", { type: "button", cls: "kg-btn" }, HELP.resetNo);
  no.dataset.act = "reset-no";
  const warn = el("p", { id: "kg-confirm-text" }, HELP.resetWarning);
  const confirm = el("div", { id: "kg-confirm", cls: "kg-confirm", hidden: true }, warn, el("div", { cls: "kg-row" }, yes, no));
  confirm.setAttribute("role", "group");
  confirm.setAttribute("aria-labelledby", "kg-confirm-text");
  const status = el("p", { cls: "kg-status" });
  status.setAttribute("role", "status");
  status.setAttribute("aria-live", "polite");
  const startOver = el("section", {}, el("h3", { id: "kg-start-title" }, HELP.startOverTitle), el("div", { cls: "kg-row" }, welcome, reset), confirm, status);
  startOver.setAttribute("aria-labelledby", "kg-start-title");

  const packList = el("select", { cls: "kg-pack-list", "aria-label": "Your shortcut packs" } as never);
  const packJson = el("textarea", { cls: "kg-pack-json", rows: 8, spellcheck: false, "aria-label": "Pack JSON" } as never);
  const packStatus = el("p", { cls: "kg-status", role: "status" });
  const packNew = el("button", { type: "button", cls: "kg-btn" }, "New pack");
  const packSave = el("button", { type: "button", cls: "kg-btn" }, "Save / import");
  const packExport = el("button", { type: "button", cls: "kg-btn" }, "Export");
  const packsSec = el("section", {}, el("h3", {}, "Your shortcut packs"), el("p", { cls: "kg-hint" }, "Packs marked yours override bundled shortcuts. Edit or import JSON here; export saves a shareable file."), packList, packJson, el("div", { cls: "kg-row" }, packNew, packSave, packExport), packStatus);
  async function fillPacks(): Promise<void> {
    if (!deps.packs) { packsSec.hidden = true; return; }
    const packs = await deps.packs.list();
    packList.replaceChildren(...packs.map((p) => el("option", { value: p.id }, `${p.name} — yours`)));
    if (packs.length) packJson.value = packs[0].json;
  }
  packList.addEventListener("change", async () => {
    if (!deps.packs || !packList.value) return;
    const pack = (await deps.packs.list()).find((p) => p.id === packList.value);
    if (pack) packJson.value = pack.json;
  });
  packNew.addEventListener("click", () => {
    packList.value = "";
    packJson.value = '{\n  "schema": 1, "id": "my-pack", "app": "notepad",\n  "name": "My shortcut pack", "version": "1.0.0", "author": "Me",\n  "bindings": []\n}';
  });
  packSave.addEventListener("click", () => {
    if (!deps.packs) return;
    void deps.packs.save(packJson.value).then((p) => { packStatus.textContent = `Saved ${p.name} — yours`; return fillPacks(); }).catch((e) => { packStatus.textContent = String(e); });
  });
  packExport.addEventListener("click", () => {
    const blob = new Blob([packJson.value], { type: "application/json" });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = "keyglass-pack.json";
    a.click();
    URL.revokeObjectURL(a.href);
  });

  const done = el("button", { type: "button", cls: "kg-btn kg-done" }, HELP.done);
  done.dataset.act = "done";

  const dialog = el("div", { cls: "kg-card", tabIndex: -1 },
    el("div", { cls: "kg-head" }, title, x), intro, openSec, sizes, choices, startOver, packsSec, done);
  dialog.setAttribute("role", "dialog");
  dialog.setAttribute("aria-modal", "true");
  dialog.setAttribute("aria-labelledby", title.id);
  dialog.setAttribute("aria-describedby", intro.id);
  const root = el("div", { id: "kg-settings", hidden: true }, dialog);
  document.body.append(root);

  let current: Settings = normalizeSettings(null);
  let opener: HTMLElement | null = null;

  function fill(s: Settings): void {
    ways.replaceChildren(...openWays(s).map((w) => el("li", { cls: w.off ? "off" : "" }, el("strong", {}, w.how), " ", el("span", {}, w.detail))));
    for (const r of sizes.querySelectorAll<HTMLInputElement>("input")) r.checked = Number(r.value) === s.text_size;
    for (const c of choices.querySelectorAll<HTMLInputElement>("input[data-setting]")) c.checked = s[c.dataset.setting as "track_usage" | "ai_explain"];
  }

  async function sync(): Promise<Settings> {
    current = normalizeSettings(await deps.getSettings());
    applyTextSize(current.text_size);
    return current;
  }

  /** Save one change on top of the latest settings (the tray may have changed others meanwhile). */
  async function save(patch: Partial<Settings>): Promise<void> {
    const latest = normalizeSettings(await deps.getSettings());
    current = { ...latest, ...patch };
    await deps.setSettings(current);
  }

  function showConfirm(on: boolean, focusBack = true): void {
    confirm.hidden = !on;
    reset.setAttribute("aria-expanded", String(on));
    if (on) {
      status.textContent = "";
      no.focus(); // the safe choice is the default
    } else if (focusBack) reset.focus();
  }

  const isOpen = () => !root.hidden;

  async function open(): Promise<void> {
    if (!isOpen()) opener = document.activeElement as HTMLElement | null;
    fill(await sync());
    await fillPacks();
    showConfirm(false, false);
    status.textContent = "";
    root.hidden = false;
    button.setAttribute("aria-expanded", "true");
    dialog.focus(); // screen readers announce the dialog's name and intro; Tab goes to the first control
    log("settings panel open");
  }

  function close(restoreFocus = true): void {
    if (!isOpen()) return;
    root.hidden = true;
    button.setAttribute("aria-expanded", "false");
    if (restoreFocus) (opener && opener.isConnected ? opener : button).focus();
    opener = null;
    log("settings panel closed");
  }

  button.addEventListener("click", () => void (isOpen() ? close() : open()));
  x.addEventListener("click", () => close());
  done.addEventListener("click", () => close());
  // A click on the dimmed area around the card closes the panel (not the guide).
  root.addEventListener("mousedown", (e) => {
    if (e.target === root) {
      e.preventDefault();
      close();
    }
  });

  sizes.addEventListener("change", (e) => {
    const n = normalizeTextSize(Number((e.target as HTMLInputElement).value));
    applyTextSize(n);
    deps.onTextSize?.(n);
    void save({ text_size: n }).then(() => log(`text size ${n}`));
  });
  choices.addEventListener("change", (e) => {
    const c = e.target as HTMLInputElement;
    const key = c.dataset.setting as "track_usage" | "ai_explain" | undefined;
    if (!key) return;
    void save({ [key]: c.checked }).then(() => {
      status.textContent = HELP.saved;
      log(`setting ${key}=${c.checked}`);
    });
  });
  welcome.addEventListener("click", () => {
    void save({ first_run_done: false }).then(() => {
      close(false);
      return deps.showWelcome();
    });
  });
  reset.addEventListener("click", () => showConfirm(confirm.hidden !== false));
  no.addEventListener("click", () => showConfirm(false));
  yes.addEventListener("click", () => {
    void Promise.resolve(deps.resetProgress())
      .then(() => {
        showConfirm(false);
        status.textContent = HELP.resetDone;
        log("learning progress reset");
      })
      .catch((err) => {
        showConfirm(false);
        status.textContent = HELP.resetFailed;
        log(`reset failed: ${String(err)}`);
      });
  });

  // Keys inside the panel stay inside the panel: the guide's own Esc/Tab handling never sees them.
  dialog.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      if (!confirm.hidden) showConfirm(false);
      else close();
    } else if (e.key === "Tab") {
      e.stopPropagation();
      const stops = tabStops(dialog);
      const i = stops.indexOf(document.activeElement as HTMLElement);
      const j = i < 0 ? (e.shiftKey ? stops.length - 1 : 0) : wrapIndex(stops.length, i, e.shiftKey);
      if (j !== null && stops[j]) {
        e.preventDefault();
        stops[j].focus();
      }
    }
  });

  return { open, close, isOpen, sync };
}
