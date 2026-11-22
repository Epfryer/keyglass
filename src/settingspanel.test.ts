// @vitest-environment happy-dom
import { beforeEach, describe, expect, it } from "vitest";
import { setupSettingsPanel } from "./settingspanel";
import { normalizeSettings, type Settings } from "./textsize";

function mount(start: Partial<Settings> = {}) {
  document.body.innerHTML = `<button id="help">?</button><input id="search" />`;
  document.documentElement.style.fontSize = "";
  let saved: Settings = { ...normalizeSettings(null), first_run_done: true, ...start };
  const calls: string[] = [];
  const help = document.getElementById("help") as HTMLButtonElement;
  const panel = setupSettingsPanel(help, {
    getSettings: async () => ({ ...saved }),
    setSettings: async (s) => { saved = s; calls.push("save"); },
    resetProgress: async () => { calls.push("reset"); },
    showWelcome: () => { calls.push("welcome"); },
    onTextSize: (n) => { calls.push(`size ${n}`); },
  });
  const el = document.getElementById("kg-settings")!;
  const dialog = el.querySelector<HTMLElement>("[role=dialog]")!;
  return { panel, el, dialog, help, calls, saved: () => saved };
}
const flush = () => new Promise((r) => setTimeout(r, 0));
const key = (el: Element, k: string, shift = false) => {
  const e = new KeyboardEvent("keydown", { key: k, shiftKey: shift, bubbles: true, cancelable: true });
  el.dispatchEvent(e);
  return e;
};

describe("help and settings panel", () => {
  beforeEach(() => { document.body.innerHTML = ""; });

  it("is a labelled modal dialog, closed until the ? button is pressed", async () => {
    const { el, dialog, help } = mount();
    expect(el.hidden).toBe(true);
    expect(help.getAttribute("aria-haspopup")).toBe("dialog");
    expect(help.getAttribute("aria-expanded")).toBe("false");
    expect(dialog.getAttribute("aria-modal")).toBe("true");
    const title = document.getElementById(dialog.getAttribute("aria-labelledby")!)!;
    expect(title.textContent).toBe("Help and settings");
    help.click();
    await flush();
    expect(el.hidden).toBe(false);
    expect(help.getAttribute("aria-expanded")).toBe("true");
    expect(dialog.contains(document.activeElement)).toBe(true);
  });

  it("explains every way to open the guide", async () => {
    const { panel, dialog } = mount();
    await panel.open();
    const text = dialog.textContent!;
    for (const way of ["Double-tap Ctrl", "Ctrl + Shift + /", "star", "icon"]) expect(text).toContain(way);
  });

  it("shows the current settings and saves changes", async () => {
    const { panel, dialog, calls, saved } = mount({ track_usage: true, text_size: 125 });
    await panel.open();
    const usage = dialog.querySelector<HTMLInputElement>("input[data-setting=track_usage]")!;
    const ai = dialog.querySelector<HTMLInputElement>("input[data-setting=ai_explain]")!;
    expect(usage.checked).toBe(true);
    expect(ai.checked).toBe(false);
    expect(dialog.querySelector<HTMLInputElement>("input[name=kg-text-size][value='125']")!.checked).toBe(true);
    ai.checked = true;
    ai.dispatchEvent(new Event("change", { bubbles: true }));
    await flush();
    expect(saved().ai_explain).toBe(true);
    expect(saved().track_usage).toBe(true); // other settings untouched
    expect(calls).toContain("save");
  });

  it("text size applies at once to the whole guide and is saved", async () => {
    const { panel, dialog, calls, saved } = mount();
    await panel.open();
    const big = dialog.querySelector<HTMLInputElement>("input[name=kg-text-size][value='150']")!;
    big.checked = true;
    big.dispatchEvent(new Event("change", { bubbles: true }));
    await flush();
    expect(document.documentElement.style.fontSize).toBe("150%");
    expect(saved().text_size).toBe(150);
    expect(calls).toContain("size 150");
  });

  it("quick consecutive changes retain both settings", async () => {
    const { panel, dialog, saved } = mount();
    await panel.open();
    for (const name of ['track_usage', 'ai_explain']) {
      const input = dialog.querySelector<HTMLInputElement>(`input[data-setting=${name}]`)!;
      input.checked = true;
      input.dispatchEvent(new Event('change', { bubbles: true }));
    }
    await flush();
    expect(saved().track_usage).toBe(true);
    expect(saved().ai_explain).toBe(true);
  });

  it("keeps Tab inside the panel (both directions)", async () => {
    const { panel, dialog } = mount();
    await panel.open();
    const stops = [...dialog.querySelectorAll<HTMLElement>("button:not([hidden]), input")].filter((b) => !b.closest("[hidden]"));
    stops[stops.length - 1].focus();
    const e = key(stops[stops.length - 1], "Tab");
    expect(e.defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(stops[0]);
    key(stops[0], "Tab", true);
    expect(document.activeElement).toBe(stops[stops.length - 1]);
  });

  it("Esc closes it, gives focus back to the ? button, and doesn't reach the guide", async () => {
    const { panel, el, help } = mount();
    let guideSawEsc = false;
    window.addEventListener("keydown", (e) => { if (e.key === "Escape") guideSawEsc = true; }, { once: true });
    help.focus();
    await panel.open();
    key(document.activeElement!, "Escape");
    expect(el.hidden).toBe(true);
    expect(document.activeElement).toBe(help);
    expect(guideSawEsc).toBe(false);
  });

  it("reset asks first; 'No' keeps everything", async () => {
    const { panel, dialog, calls } = mount();
    await panel.open();
    const reset = dialog.querySelector<HTMLButtonElement>("[data-act=reset]")!;
    const confirm = dialog.querySelector<HTMLElement>(".kg-confirm")!;
    expect(confirm.hidden).toBe(true);
    reset.click();
    expect(confirm.hidden).toBe(false);
    expect(reset.getAttribute("aria-expanded")).toBe("true");
    expect(confirm.textContent).toMatch(/forgets/);
    dialog.querySelector<HTMLButtonElement>("[data-act=reset-no]")!.click();
    await flush();
    expect(confirm.hidden).toBe(true);
    expect(calls).not.toContain("reset");
    expect(document.activeElement).toBe(reset);
  });

  it("reset asks first; 'Yes' clears progress and says so", async () => {
    const { panel, dialog, calls } = mount();
    await panel.open();
    dialog.querySelector<HTMLButtonElement>("[data-act=reset]")!.click();
    dialog.querySelector<HTMLButtonElement>("[data-act=reset-yes]")!.click();
    await flush();
    expect(calls).toContain("reset");
    expect(dialog.querySelector("[role=status]")!.textContent).toMatch(/cleared/i);
  });

  it("Esc in the reset question only cancels the question", async () => {
    const { panel, el, dialog } = mount();
    await panel.open();
    dialog.querySelector<HTMLButtonElement>("[data-act=reset]")!.click();
    key(dialog.querySelector("[data-act=reset-yes]")!, "Escape");
    expect(el.hidden).toBe(false);
    expect(dialog.querySelector<HTMLElement>(".kg-confirm")!.hidden).toBe(true);
  });

  it("'Show the welcome card again' resets the flag, closes the panel and shows the card", async () => {
    const { panel, el, dialog, calls, saved } = mount();
    await panel.open();
    dialog.querySelector<HTMLButtonElement>("[data-act=welcome]")!.click();
    await flush();
    expect(saved().first_run_done).toBe(false);
    expect(el.hidden).toBe(true);
    expect(calls).toContain("welcome");
  });

  it("sync() applies the saved text size without opening the panel", async () => {
    const { panel, el } = mount({ text_size: 125 });
    await panel.sync();
    expect(document.documentElement.style.fontSize).toBe("125%");
    expect(el.hidden).toBe(true);
  });
});
