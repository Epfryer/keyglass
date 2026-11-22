// @vitest-environment happy-dom
import { expect, it } from "vitest";
import { setupSettingsPanel } from "./settingspanel";
import { normalizeSettings } from "./textsize";

it("exposes startup, refresh and a recoverable error with copy details", async () => {
  document.body.innerHTML = '<button id="help">?</button>';
  const calls: string[] = [];
  const panel = setupSettingsPanel(document.querySelector('button')!, {
    getSettings: async () => normalizeSettings(null), setSettings: async () => {},
    resetProgress: async () => {}, showWelcome: () => {},
    maintenance: {
      startupEnabled: async () => false,
      setStartup: async (on: boolean) => { calls.push(`startup ${on}`); },
      refresh: async () => { calls.push('refresh'); throw new Error('disk unavailable'); },
      diagnostics: async () => ['Could not save settings.'],
      copy: async (text: string) => { calls.push(text); },
    },
  });
  await panel.open();
  const startup = document.querySelector<HTMLInputElement>('[data-act=startup]');
  expect(startup).not.toBeNull();
  expect(startup!.checked).toBe(false);
  startup!.checked = true;
  startup!.dispatchEvent(new Event('change', { bubbles: true }));
  await new Promise(r => setTimeout(r, 0));
  expect(calls).toContain('startup true');
  document.querySelector<HTMLButtonElement>('[data-act=refresh]')!.click();
  await new Promise(r => setTimeout(r, 0));
  expect(document.querySelector('[data-maintenance-status]')!.textContent).toMatch(/couldn't|could not|didn't/i);
  expect(document.querySelector('[data-maintenance-errors]')!.textContent).toContain('Could not save settings.');
  expect(document.querySelector('[data-maintenance-errors]')!.textContent).toContain('disk unavailable');
  document.querySelector<HTMLButtonElement>('[data-act=copy-details]')!.click();
  await new Promise(r => setTimeout(r, 0));
  expect(calls.some(x => x.includes('Could not save settings.'))).toBe(true);
});
