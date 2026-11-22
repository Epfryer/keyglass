export interface UserPack { id: string; name: string; apps: string[]; author: string; version: string; json: string; }
export interface PackStore { list(): Promise<UserPack[]>; save(json: string): Promise<UserPack>; export(json: string): Promise<string>; }
type Pack = Record<string, unknown> & { schema: number; id: string; name: string; app?: string; author: string; version: string; bindings?: Record<string, unknown>[] };
function parse(text: string): Pack {
  if (new TextEncoder().encode(text).length > 2097152) throw Error("Maximum pack size is 2 MB.");
  const p = JSON.parse(text);
  if (!p || ![1, 2].includes(p.schema) || !/^[a-zA-Z0-9_-]+$/.test(p.id ?? "") ||
      ![p.name, p.author, p.version].every((v) => typeof v === "string" && v.trim()) ||
      (p.schema === 1 ? typeof p.app !== "string" || !p.app.trim() || !Array.isArray(p.bindings) : !Array.isArray(p.apps))) throw Error("Not a valid KeyGlass pack.");
  return p;
}
function el<K extends keyof HTMLElementTagNameMap>(tag: K, text = "") { const n = document.createElement(tag); n.textContent = text; return n; }
export function setupUserPacks(host: HTMLElement, store: PackStore) {
  const status = el("p"); status.setAttribute("role", "status"); status.setAttribute("aria-live", "polite");
  function field(label: string, parent: HTMLElement) { const wrap = el("label", label), input = el("input"); input.setAttribute("aria-label", label); wrap.append(input); parent.append(wrap); return input; }
  function button(text: string, parent: HTMLElement, action: () => void) { const b = el("button", text); b.type = "button"; b.className = "kg-btn"; b.onclick = action; parent.append(b); return b; }
  const list = el("select"); list.setAttribute("aria-label", "Your shortcut packs");
  host.classList.add("kg-user-packs"); host.append(el("h3", "Your shortcut packs"), el("p", "Describe shortcuts your app already uses. This does not change the app's shortcuts. Packs marked yours take priority."), list);
  button("New pack", host, () => { fresh(); name.focus(); });
  const form = el("div"); host.append(form);
  const name = field("Pack name", form), id = field("Pack ID", form), app = field("App key", form), author = field("Author", form);
  const appLabel = el("label", "Which app?"), appPicker = el("select"); appPicker.setAttribute("aria-label", "Which app?");
  for (const [value, label] of [["autocad", "AutoCAD"], ["rhino", "Rhino"], ["photoshop", "Photoshop"], ["vscode", "Visual Studio Code"], ["", "Another app…"]]) { const option = el("option", label); option.value = value; appPicker.append(option); }
  appLabel.append(appPicker); form.insertBefore(appLabel, app.parentElement);
  appPicker.onchange = () => { if (appPicker.value) app.value = appPicker.value; app.parentElement!.hidden = !!appPicker.value; appHint.hidden = !!appPicker.value; };
  const appHint = el("p", "For another app, use exe: followed by its program filename, for example exe:notepad.exe."); form.append(appHint);
  const rows = el("div"); form.append(rows); button("Add shortcut", form, () => addRow({}));
  const details = el("details"); details.append(el("summary", "Advanced: edit pack JSON")); const json = el("textarea"); json.rows = 8; json.setAttribute("aria-label", "Pack JSON"); details.append(json);
  button("Use edited JSON", details, () => { try { const p = parse(json.value); show(p, p.id === editingId ? editingId : null); status.textContent = "Preview loaded. Choose Save pack to keep it."; } catch (e) { status.textContent = String(e); } }); host.append(details);
  const uploadWrap = el("label", "Import a KeyGlass JSON file (preview first)"), upload = el("input"); upload.type = "file"; upload.accept = ".json,application/json"; upload.setAttribute("aria-label", "Import pack file"); uploadWrap.append(upload); host.append(uploadWrap);
  const confirmation = el("div"); confirmation.hidden = true; confirmation.setAttribute("role", "group"); confirmation.setAttribute("aria-label", "Replace existing pack?"); confirmation.append(el("p", "Replace existing pack? This ID is already saved."));
  let current: Pack, packs: UserPack[] = [], editingId: string | null = null, pending: string | null = null, busy = false, rowNumber = 0;
  const inputs: { source: Record<string, unknown>; trigger: HTMLInputElement; command: HTMLInputElement; meaning: HTMLInputElement; kind: HTMLSelectElement }[] = [];
  const save = button("Save pack", host, () => void run(async () => { const text = value(), p = parse(text); const existing = (await store.list()).some((old) => old.id.toLowerCase() === p.id.toLowerCase()); if (existing && editingId !== p.id) { pending = text; confirmation.hidden = false; cancel.focus(); } else await persist(text); }));
  const copy = button("Export a copy", host, () => void run(async () => { status.textContent = `Exported a copy: ${await store.export(value())}`; }));
  host.append(el("p", "Export creates a new JSON file in KeyGlass's exports folder; the full path appears below. Existing exports are never overwritten."), confirmation, status);
  button("Replace existing pack", confirmation, () => { if (pending) { const text = pending; pending = null; confirmation.hidden = true; void run(() => persist(text)); } });
  const cancel = button("Cancel replacement", confirmation, () => { pending = null; confirmation.hidden = true; save.focus(); });
  function addRow(source: Record<string, unknown>) {
    const n = ++rowNumber, row = el("fieldset"); row.append(el("legend", `Shortcut ${n}`));
    const kind = el("select"); kind.setAttribute("aria-label", `Shortcut type ${n}`);
    for (const [value, label] of [["shortcut", "Keyboard shortcut"], ["alias", "Typed command alias"]]) { const o = el("option", label); o.value = value; kind.append(o); } kind.value = String(source.kind ?? "shortcut"); row.append(kind);
    const trigger = field(`Shortcut ${n}`, row), command = field(`Command ${n}`, row), meaning = field(`Explanation ${n}`, row);
    trigger.value = String(source.trigger ?? ""); command.value = String(source.command ?? ""); meaning.value = String(source.description ?? "");
    const item = { source, trigger, command, meaning, kind }; inputs.push(item); button("Remove this row", row, () => { inputs.splice(inputs.indexOf(item), 1); row.remove(); }); rows.append(row);
  }
  function show(p: Pack, ownId: string | null) { current = p; editingId = ownId; pending = null; confirmation.hidden = true; name.value = p.name; id.value = p.id; id.disabled = ownId !== null; app.value = p.app ?? ""; appPicker.value = ["autocad", "rhino", "photoshop", "vscode"].includes(app.value) ? app.value : ""; app.parentElement!.hidden = !!appPicker.value; appHint.hidden = !!appPicker.value; author.value = p.author; rows.replaceChildren(); inputs.length = rowNumber = 0; form.hidden = p.schema !== 1; if (p.schema === 1) for (const b of p.bindings ?? []) addRow(b); json.value = JSON.stringify(p, null, 2); details.open = p.schema !== 1; }
  function fresh() { show({ schema: 1, id: `my-pack-${crypto.randomUUID().slice(0, 8)}`, name: "My shortcut pack", app: "exe:notepad.exe", author: "Me", version: "1.0.0", bindings: [] }, null); list.value = ""; status.textContent = "New pack: choose an app and add its shortcuts."; }
  function value() {
    if (current.schema !== 1) return JSON.stringify(current, null, 2);
    const bindings = inputs.map((r) => { if (!r.trigger.value.trim() || !r.command.value.trim()) throw Error("Each shortcut needs keys or an alias, and a command."); return { ...r.source, kind: r.kind.value, trigger: r.trigger.value.trim(), command: r.command.value.trim(), description: r.meaning.value.trim() }; });
    return JSON.stringify(parse(JSON.stringify({ ...current, name: name.value.trim(), id: id.value.trim(), app: app.value.trim().toLowerCase(), author: author.value.trim(), bindings })), null, 2);
  }
  async function reload(selectedId?: string) { try { packs = await store.list(); list.replaceChildren(); for (const p of packs) { const o = el("option", `${p.name} — yours`); o.value = p.id; list.append(o); } const selected = packs.find((p) => p.id === selectedId) ?? packs[0]; if (selected) { list.value = selected.id; show(parse(selected.json), selected.id); } else fresh(); } catch (e) { status.textContent = String(e); } }
  async function importText(text: string) { show(parse(text), null); list.value = ""; status.textContent = "Imported preview. Check it, then choose Save pack. Nothing saved yet."; }
  async function run(action: () => Promise<void>) { if (busy) return; busy = true; save.disabled = copy.disabled = true; try { await action(); } catch (e) { status.textContent = String(e); } finally { busy = false; save.disabled = copy.disabled = false; } }
  async function persist(text: string) { const saved = await store.save(text); await reload(saved.id); status.textContent = `Saved ${saved.name} — yours`; }
  list.onchange = () => { const p = packs.find((p) => p.id === list.value); if (p) { try { show(parse(p.json), p.id); } catch (e) { status.textContent = String(e); } } };
  upload.onchange = () => { const file = upload.files?.[0]; if (file) void run(async () => { if (file.size > 2097152) throw Error("Maximum pack size is 2 MB."); await importText(await file.text()); upload.value = ""; }); };
  fresh(); return { reload, importText };
}
