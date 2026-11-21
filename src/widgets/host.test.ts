import { beforeEach, describe, expect, it, vi } from "vitest";
import { WidgetHost, type HostApi } from "./host";
import type { WidgetManifest } from "./manifest";

class FakeWindow {
  messages: unknown[] = [];
  postMessage(message: unknown): void { this.messages.push(message); }
}

class FakeIframe {
  sandbox = { values: new Set<string>(), add: (value: string) => this.sandbox.values.add(value), contains: (value: string) => this.sandbox.values.has(value) };
  style = { width: "", height: "" };
  src = "";
  setAttribute(): void { /* accessibility metadata is not needed by this double */ }
  contentWindow = new FakeWindow();
  parentNode: { removeChild: (child: FakeIframe) => void } | null = null;
}

const manifest: WidgetManifest = {
  schema: 1, id: "abc", name: "ABC", version: "1.0.0", author: "Test", description: "Test",
  entry: "index.html", permissions: ["active-app", "read-shortcuts", "read-progress", "show-tip"], size: { w: 200, h: 100 },
};

let iframe: FakeIframe;
let container: { append: (child: FakeIframe) => void };
let listener: ((event: MessageEvent) => void) | undefined;
const api: HostApi = {
  activeApp: vi.fn(async () => ({ key: "rhino", name: "Rhino" })),
  shortcuts: vi.fn(async () => [{ keys: "Ctrl + S", title: "Save", plain: "Save your work." }]),
  progress: vi.fn(async () => ({ today: ["Save"], gold: [], streakWeeks: 2 })),
  showTip: vi.fn(),
};

beforeEach(() => {
  vi.clearAllMocks();
  iframe = new FakeIframe();
  container = { append: vi.fn((child: FakeIframe) => { child.parentNode = { removeChild: vi.fn() }; }) };
  listener = undefined;
  vi.stubGlobal("document", { createElement: vi.fn(() => iframe) });
  vi.stubGlobal("window", { addEventListener: vi.fn((_type: string, fn: (event: MessageEvent) => void) => { listener = fn; }), removeEventListener: vi.fn() });
});

function request(call: string, args?: unknown, source: object = iframe.contentWindow): void {
  listener?.({ source, data: { kg: 1, id: "r1", call, ...(args === undefined ? {} : { args }) } } as MessageEvent);
}

async function flush(): Promise<void> { await new Promise((resolve) => setTimeout(resolve, 0)); }

describe("WidgetHost", () => {
  it("creates a sandboxed, sized iframe and answers permitted calls", async () => {
    const host = new WidgetHost(api, () => true);
    const result = host.mount(container as unknown as HTMLElement, manifest, "/widgets/abc");
    expect(result).toBe(iframe);
    expect(iframe.sandbox.contains("allow-scripts")).toBe(true);
    expect(iframe.sandbox.contains("allow-same-origin")).toBe(false);
    expect(iframe.src).toBe("/widgets/abc/index.html");
    expect(iframe.style.width).toBe("200px");
    request("shortcuts");
    await flush();
    expect(iframe.contentWindow.messages).toEqual([{ kg: 1, re: "r1", ok: true, value: [{ keys: "Ctrl + S", title: "Save", plain: "Save your work." }] }]);
  });

  it("denies undeclared or ungranted permissions", async () => {
    const limited = new WidgetHost({ ...api }, (_id, permission) => permission !== "read-shortcuts");
    limited.mount(container as unknown as HTMLElement, { ...manifest, permissions: ["active-app"] }, "/");
    request("shortcuts");
    await flush();
    expect(iframe.contentWindow.messages[iframe.contentWindow.messages.length - 1]).toEqual({ kg: 1, re: "r1", ok: false, error: "permission denied: read-shortcuts" });
  });

  it("ignores malformed messages and messages from another source", async () => {
    const host = new WidgetHost(api, () => true);
    host.mount(container as unknown as HTMLElement, manifest, "/");
    request("activeApp", undefined, new FakeWindow());
    listener?.({ source: iframe.contentWindow, data: { kg: 2 } } as unknown as MessageEvent);
    await flush();
    expect(api.activeApp).not.toHaveBeenCalled();
    expect(iframe.contentWindow.messages).toHaveLength(0);
  });

  it("limits each widget to 20 calls per second", async () => {
    const host = new WidgetHost(api, () => true);
    host.mount(container as unknown as HTMLElement, manifest, "/");
    for (let i = 0; i < 21; i += 1) request("activeApp");
    await flush();
    expect(iframe.contentWindow.messages).toContainEqual({ kg: 1, re: "r1", ok: false, error: "too many requests" });
  });

  it("broadcasts only to widgets with the event permission", () => {
    const host = new WidgetHost(api, (id, permission) => id === "abc" && permission === "active-app");
    host.mount(container as unknown as HTMLElement, manifest, "/");
    host.broadcast("app-changed");
    expect(iframe.contentWindow.messages).toEqual([{ kg: 1, event: "app-changed" }]);
    host.broadcast("progress-changed");
    expect(iframe.contentWindow.messages).toHaveLength(1);
  });
});
