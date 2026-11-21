import type { Permission, WidgetManifest } from "./manifest";

export interface HostApi {
  activeApp(): Promise<{ key: string; name: string } | null>;
  shortcuts(): Promise<{ keys: string; title: string; plain: string }[]>;
  progress(): Promise<{ today: string[]; gold: string[]; streakWeeks: number }>;
  showTip(text: string): void;
}

type Call = "activeApp" | "shortcuts" | "progress" | "showTip";
type EventName = "app-changed" | "progress-changed";
const callPermissions: Record<Call, Permission> = {
  activeApp: "active-app", shortcuts: "read-shortcuts", progress: "read-progress", showTip: "show-tip",
};
const eventPermissions: Record<EventName, Permission> = {
  "app-changed": "active-app", "progress-changed": "read-progress",
};

interface WidgetRecord {
  manifest: WidgetManifest;
  iframe: HTMLIFrameElement;
  calls: number[];
}

export class WidgetHost {
  private readonly widgets = new Map<string, WidgetRecord>();
  private readonly onMessage = (event: MessageEvent): void => this.handleMessage(event);

  constructor(private readonly api: HostApi, private readonly granted: (id: string, p: Permission) => boolean) {
    window.addEventListener("message", this.onMessage);
  }

  mount(container: HTMLElement, manifest: WidgetManifest, baseUrl: string): HTMLIFrameElement {
    this.unmount(manifest.id);
    const iframe = document.createElement("iframe");
    iframe.sandbox.add("allow-scripts");
    iframe.src = `${baseUrl.replace(/\/$/, "")}/${manifest.entry}`;
    iframe.style.width = `${manifest.size.w}px`;
    iframe.style.height = `${manifest.size.h}px`;
    iframe.setAttribute("title", manifest.name);
    container.append(iframe);
    this.widgets.set(manifest.id, { manifest, iframe, calls: [] });
    return iframe;
  }

  unmount(id: string): void {
    const record = this.widgets.get(id);
    if (!record) return;
    record.iframe.parentNode?.removeChild(record.iframe);
    this.widgets.delete(id);
  }

  broadcast(event: EventName): void {
    const permission = eventPermissions[event];
    for (const record of this.widgets.values()) {
      if (record.manifest.permissions.includes(permission) && this.granted(record.manifest.id, permission)) {
        record.iframe.contentWindow?.postMessage({ kg: 1, event }, "*");
      }
    }
  }

  private handleMessage(event: MessageEvent): void {
    if (!event.data || typeof event.data !== "object" || event.data.kg !== 1 || typeof event.data.id !== "string" || typeof event.data.call !== "string") return;
    const record = [...this.widgets.values()].find((candidate) => candidate.iframe.contentWindow === event.source);
    if (!record || !record.iframe.contentWindow) return;
    const { id, call, args } = event.data as { id: string; call: string; args?: unknown };
    if (!(call in callPermissions)) return;
    const permission = callPermissions[call as Call];
    const now = Date.now();
    record.calls = record.calls.filter((time) => now - time < 1000);
    if (record.calls.length >= 20) {
      this.reply(record, id, false, "too many requests");
      return;
    }
    record.calls.push(now);
    if (!record.manifest.permissions.includes(permission) || !this.granted(record.manifest.id, permission)) {
      this.reply(record, id, false, `permission denied: ${permission}`);
      return;
    }
    if (call === "showTip") {
      if (!this.validTip(args)) {
        this.reply(record, id, false, "showTip text must be plain text of 200 characters or fewer");
        return;
      }
      this.api.showTip(args);
      this.reply(record, id, true, undefined);
      return;
    }
    const result = this.api[call as "activeApp" | "shortcuts" | "progress"]();
    void result.then((value) => this.reply(record, id, true, value)).catch(() => this.reply(record, id, false, "host call failed"));
  }

  private validTip(args: unknown): args is string {
    return typeof args === "string" && args.length <= 200 && !/[<>]/.test(args);
  }

  private reply(record: WidgetRecord, id: string, ok: boolean, value: unknown): void {
    const message = ok ? { kg: 1, re: id, ok: true, value } : { kg: 1, re: id, ok: false, error: value as string };
    record.iframe.contentWindow?.postMessage(message, "*");
  }
}
