/** Explicit, keyboard-accessible maintenance actions; never run at mount. */
export interface MaintenanceDeps {
  startupEnabled(): Promise<boolean>;
  setStartup(on: boolean): Promise<unknown>;
  refresh(): Promise<unknown>;
  diagnostics(): Promise<string[]>;
  copy(text: string): Promise<unknown>;
}
export function setupMaintenance(root: HTMLElement, deps: MaintenanceDeps): { reload(): Promise<void> } {
  const title = document.createElement('h3'); title.textContent = 'Startup and troubleshooting';
  const startup = document.createElement('input'); startup.type = 'checkbox'; startup.dataset.act = 'startup';
  const label = document.createElement('label'); label.append(startup, ' Start KeyGlass when I sign in to Windows');
  const refresh = document.createElement('button'); refresh.type = 'button'; refresh.className = 'kg-btn';
  refresh.dataset.act = 'refresh'; refresh.textContent = "Refresh this app’s shortcuts";
  const hint = document.createElement('p'); hint.className = 'kg-hint';
  hint.textContent = 'Re-reads your shortcut files and refreshes the current app’s menu cache. Your learning and packs stay unchanged.';
  const errors = document.createElement('p'); errors.dataset.maintenanceErrors = ''; errors.setAttribute('role', 'status');
  const copy = document.createElement('button'); copy.type = 'button'; copy.className = 'kg-btn';
  copy.dataset.act = 'copy-details'; copy.textContent = 'Copy details';
  const status = document.createElement('p'); status.dataset.maintenanceStatus = ''; status.setAttribute('role', 'status');
  root.append(title, label, refresh, hint, errors, copy, status);
  let details: string[] = [];
  const failed = (e: unknown) => { status.textContent = "That change couldn't be completed. Try again, or copy the details for help."; details.push(String(e)); errors.textContent = 'Something isn’t working: ' + details.join(' · '); copy.hidden = false; };
  startup.addEventListener('change', () => {
    const on = startup.checked; startup.disabled = true;
    void deps.setStartup(on).then(() => { status.textContent = on ? 'KeyGlass will start when you sign in.' : 'Automatic startup is off.'; })
      .catch(e => { startup.checked = !on; failed(e); }).finally(() => { startup.disabled = false; });
  });
  refresh.addEventListener('click', () => {
    refresh.disabled = true; status.textContent = 'Refreshing shortcuts…';
    void deps.refresh().then(() => { status.textContent = 'Shortcuts refreshed. Open the guide again to see the latest keys.'; })
      .catch(failed).finally(() => { refresh.disabled = false; });
  });
  copy.addEventListener('click', () => {
    void deps.copy(['KeyGlass troubleshooting', ...details].join('\n'))
      .then(() => { status.textContent = 'Details copied. Share them only with someone you trust; they may include file paths.'; }).catch(() => { status.textContent = "Couldn't copy details. You can select the message above instead."; });
  });
  return { async reload() {
    status.textContent = ''; details = [];
    try { startup.checked = await deps.startupEnabled(); startup.disabled = false; } catch (e) { startup.disabled = true; failed(e); }
    try { details.push(...await deps.diagnostics()); } catch (e) { failed(e); }
    errors.textContent = details.length ? 'Something isn’t working: ' + details.join(' · ') : '';
    copy.hidden = details.length === 0;
  } };
}
