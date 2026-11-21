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
