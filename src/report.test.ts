// @vitest-environment happy-dom
import { beforeEach, describe, expect, it } from "vitest";
import { setupReportPanel } from "./report";

const PAYLOAD = {
  schema: 1,
  app_version: "0.2.1",
  os: "windows x86_64",
  install_id: "abc123",
  settings: { track_usage: true },
  usage: { autocad: { L: 5 } },
  apps_seen: ["autocad"],
  errors: [],
};

function mount(opts: { failPreview?: boolean; failCopy?: boolean; failSave?: boolean } = {}) {
  const calls: string[] = [];
  const copied: string[] = [];
  const panel = setupReportPanel({
    preview: async () => {
      if (opts.failPreview) throw new Error("nope");
      return PAYLOAD;
    },
    save: async () => {
      if (opts.failSave) throw new Error("disk full");
      calls.push("save");
      return "C:\\Users\\x\\Desktop\\keyglass-report-20261123T094512.json";
    },
    copy: async (text) => {
      if (opts.failCopy) throw new Error("no clipboard");
      copied.push(text);
    },
  });
  const root = document.getElementById("kg-report")!;
  const dialog = root.querySelector<HTMLElement>("[role=dialog]")!;
  const status = root.querySelector<HTMLElement>("[role=status]")!;
  return { panel, root, dialog, status, calls, copied };
}
const flush = () => new Promise((r) => setTimeout(r, 0));
const click = (root: ParentNode, act: string) =>
  (root.querySelector(`[data-act=${act}]`) as HTMLButtonElement).click();

describe("usage data preview", () => {
  beforeEach(() => {
    document.body.innerHTML = "";
  });

  it("is a labelled modal dialog, closed until opened", () => {
    const { root, dialog } = mount();
    expect(root.hidden).toBe(true);
    expect(dialog.getAttribute("aria-modal")).toBe("true");
    const title = document.getElementById(dialog.getAttribute("aria-labelledby")!)!;
    expect(title.textContent).toBe("Send my usage data");
  });

  it("shows exactly the payload that would be sent", async () => {
    const { panel, root } = mount();
    await panel.open();
    expect(root.hidden).toBe(false);
    expect(JSON.parse(panel.json())).toEqual(PAYLOAD);
    expect(root.querySelector("pre")!.textContent).toContain('"autocad"');
  });

  it("says plainly that nothing has been sent yet", async () => {
    const { panel, root } = mount();
    await panel.open();
    expect(root.textContent).toContain("Nothing has been sent yet");
  });

  it("copies the same JSON it is showing", async () => {
    const { panel, root, copied, status } = mount();
    await panel.open();
    click(root, "copy");
    await flush();
    expect(copied).toHaveLength(1);
    expect(JSON.parse(copied[0])).toEqual(PAYLOAD);
    expect(status.textContent).toBe("Copied to the clipboard.");
  });

  it("saves to the Desktop and reports the path", async () => {
    const { panel, root, calls, status } = mount();
    await panel.open();
    click(root, "save");
    await flush();
    expect(calls).toEqual(["save"]);
    expect(status.textContent).toContain("keyglass-report-20261123T094512.json");
  });

  it("says so when saving fails instead of pretending it worked", async () => {
    const { panel, root, status } = mount({ failSave: true });
    await panel.open();
    click(root, "save");
    await flush();
    expect(status.textContent).toBe("Couldn't save the report.");
  });

  it("still opens when the report cannot be built, and refuses to copy nothing", async () => {
    const { panel, root, copied, status } = mount({ failPreview: true });
    await panel.open();
    expect(root.hidden).toBe(false);
    expect(status.textContent).toBe("Couldn't build the report.");
    click(root, "copy");
    await flush();
    expect(copied).toEqual([]);
  });

  it("closes on Escape and on Done", async () => {
    const { panel, root, dialog } = mount();
    await panel.open();
    dialog.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    expect(root.hidden).toBe(true);

    await panel.open();
    click(root, "done");
    expect(root.hidden).toBe(true);
  });

  it("keeps Tab inside the card", async () => {
    const { panel, dialog } = mount();
    await panel.open();
    const stops = [...dialog.querySelectorAll<HTMLElement>("button")];
    stops[stops.length - 1].focus();
    const e = new KeyboardEvent("keydown", { key: "Tab", bubbles: true, cancelable: true });
    dialog.dispatchEvent(e);
    expect(e.defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(stops[0]);
  });
});
