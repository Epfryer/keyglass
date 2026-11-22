// @vitest-environment happy-dom
import { expect, it } from "vitest";
import { setupUserPacks, type UserPack, type PackStore } from "./userpacks";

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));
function mount(packs: UserPack[] = []) {
  document.body.innerHTML = "<section></section>";
  const host = document.querySelector("section")!;
  const writes: string[] = [];
  const exports: string[] = [];
  const store: PackStore = {
    list: async () => packs,
    save: async (json) => {
      writes.push(json);
      const p = JSON.parse(json);
      const result = { ...p, apps: [p.app], json };
      packs = [...packs.filter((item) => item.id !== p.id), result];
      return result;
    },
    export: async (json) => { exports.push(json); return "KeyGlass/exports/mine.json"; },
  };
  const editor = setupUserPacks(host, store);
  const input = (name: string) => host.querySelector<HTMLInputElement>(`[aria-label="${name}"]`)!;
  const click = (text: string) => [...host.querySelectorAll("button")].find((b) => b.textContent === text)!.click();
  return { host, editor, writes, exports, input, click };
}

it("creates a pack with labeled fields without requiring JSON", async () => {
  const m = mount(); await m.editor.reload(); m.click("New pack");
  m.input("Pack name").value = "My CAD shortcuts";
  m.input("App key").value = "autocad";
  m.click("Add shortcut");
  m.input("Shortcut 1").value = "Ctrl+S";
  m.input("Command 1").value = "MY_SAVE";
  m.input("Explanation 1").value = "Save my drawing";
  m.click("Save pack"); await flush();
  expect(m.writes).toHaveLength(1);
  expect(JSON.parse(m.writes[0]).bindings[0]).toMatchObject({ trigger: "Ctrl+S", command: "MY_SAVE", description: "Save my drawing" });
  expect(m.host.textContent).toContain("— yours");
});

it("rejects missing shortcut fields before calling the backend", async () => {
  const m = mount(); await m.editor.reload(); m.click("New pack"); m.click("Add shortcut");
  m.click("Save pack"); await flush();
  expect(m.writes).toEqual([]);
  expect(m.host.querySelector("[role=status]")!.textContent).toContain("shortcut");
});

it("imports into a preview and requires an explicit save", async () => {
  const m = mount();
  const json = JSON.stringify({ schema: 1, id: "imported", name: "Imported", app: "rhino", author: "Me", version: "1", bindings: [] });
  await m.editor.importText(json);
  expect(m.writes).toEqual([]);
  expect(m.input("Pack name").value).toBe("Imported");
  m.click("Save pack"); await flush(); expect(m.writes).toHaveLength(1);
});

it("preserves schema-2 metadata through import and export", async () => {
  const m = mount();
  const json = JSON.stringify({ schema: 2, id: "advanced", apps: ["rhino"], name: "Advanced", author: "Me", version: "1", functions: [], extra: { keep: true } });
  await m.editor.importText(json); m.click("Export a copy"); await flush();
  expect(JSON.parse(m.exports[0])).toEqual(JSON.parse(json));
  expect(m.host.textContent).toContain("KeyGlass/exports/mine.json");
});

it("offers familiar app names without making beginners type an internal app key", async () => {
  const m = mount(); await m.editor.reload(); m.click("New pack");
  const picker = m.host.querySelector<HTMLSelectElement>('[aria-label="Which app?"]')!;
  expect(picker).not.toBeNull();
  picker.value = "autocad"; picker.dispatchEvent(new Event("change"));
  m.click("Save pack"); await flush();
  expect(JSON.parse(m.writes[0]).app).toBe("autocad");
});

it("loads a selected file as an unsaved preview", async () => {
  const m = mount(); await m.editor.reload();
  const upload = m.host.querySelector<HTMLInputElement>('input[type="file"]')!;
  const text = JSON.stringify({ schema: 1, id: "from-file", name: "From a file", app: "rhino", author: "Me", version: "1", bindings: [] });
  Object.defineProperty(upload, "files", { value: [new File([text], "from-file.json", { type: "application/json" })] });
  upload.dispatchEvent(new Event("change")); await flush();
  expect(m.input("Pack name").value).toBe("From a file");
  expect(m.writes).toEqual([]);
});

it("shows load errors without rejecting reload", async () => {
  document.body.innerHTML = "<section></section>";
  const host = document.querySelector("section")!;
  const editor = setupUserPacks(host, { list: async () => { throw Error("Cannot read packs"); }, save: async () => { throw Error(); }, export: async () => "" });
  await expect(editor.reload()).resolves.toBeUndefined();
  expect(host.textContent).toContain("Cannot read packs");
});

it("asks before replacing a different existing pack with the same ID", async () => {
  const original = { schema: 1, id: "existing", name: "Original", app: "rhino", author: "Me", version: "1", bindings: [] };
  const m = mount([{ id: original.id, name: original.name, apps: [original.app], author: "Me", version: "1", json: JSON.stringify(original) }]);
  await m.editor.reload(); await m.editor.importText(JSON.stringify({ ...original, name: "Replacement" }));
  m.click("Save pack"); await flush(); expect(m.writes).toEqual([]);
  expect(m.host.textContent).toContain("Replace existing pack?");
  m.click("Cancel replacement"); await flush(); expect(m.writes).toEqual([]);
});
