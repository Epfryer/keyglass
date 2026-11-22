const FALLBACK_NAMES: Record<string, string> = { autocad: "AutoCAD", rhino: "Rhino", photoshop: "Photoshop", paint: "Paint" };

export function appName(key: string, name?: string | null): string {
  if (name?.trim()) return name.trim();
  if (FALLBACK_NAMES[key]) return FALLBACK_NAMES[key];
  const raw = key.startsWith("exe:") ? key.slice(4) : key;
  return raw ? raw.charAt(0).toUpperCase() + raw.slice(1) : "Unknown app";
}

export function appTitle(key: string, name?: string | null): string {
  return `${appName(key, name)} shortcuts ▾`;
}

export function goldTriggerSet(gold: string[]): Set<string> {
  return new Set(gold);
}

export function widgetVisible(dropdownOpen: boolean): boolean {
  return !dropdownOpen;
}

/** The local AI's last result, from the backend (autoexplain::AiStatus). */
export interface AiStatus { ok: boolean | null; message: string; host: string; local: boolean }

/** The guide's one line about the local AI: only for apps without a doc-checked pack, only when it's on. */
export function aiNotice(app: string | null | undefined, bundled: string[], on: boolean, s: AiStatus | null): string {
  if (!app || bundled.includes(app) || !on || !s) return "";
  if (s.ok === false) return s.message;
  if (!s.local) return `Explanations for this app are written by an AI at ${s.host}, not on this PC.`;
  return "";
}
