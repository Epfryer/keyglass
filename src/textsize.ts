/** Text size (A5): the whole guide is sized in rem, so one root font size scales everything. */

export const TEXT_SIZES = [100, 125, 150] as const;
export type TextSize = (typeof TEXT_SIZES)[number];

/** The saved size, snapped to one of the three offered sizes (missing or unreadable = 100). */
export function normalizeTextSize(v: unknown): TextSize {
  if (typeof v !== "number" || !Number.isFinite(v)) return 100;
  return TEXT_SIZES.reduce((best, s) => (Math.abs(s - v) < Math.abs(best - v) ? s : best), TEXT_SIZES[0] as TextSize);
}

const LABELS: Record<TextSize, string> = { 100: "Normal", 125: "Large", 150: "Extra large" };
export function textSizeLabel(n: TextSize): string {
  return LABELS[n];
}

/** Apply a size to the page: 100% = 16px per rem. */
export function applyTextSize(n: TextSize, root: HTMLElement = document.documentElement): void {
  root.style.fontSize = `${n}%`;
  root.dataset.textSize = String(n);
}

/** Key size on the on-screen keyboard at normal text size (px per key unit). */
export const KEY_UNIT = 46;
const MIN_UNIT = 20;

/** px per key unit: grows with the text size, but never wider/taller than the space there is. */
export function fitKeyUnit(textSize: number, availW: number, availH: number, layoutW: number, layoutH: number): number {
  const want = (KEY_UNIT * textSize) / 100;
  const fit = Math.min(want, availW / layoutW, availH / layoutH);
  return Math.max(MIN_UNIT, Math.floor(fit));
}

/** The settings file (src-tauri/src/settings.rs), as the guide sees it. */
export interface Settings {
  star_gesture: boolean;
  double_tap_ctrl: boolean;
  first_run_done: boolean;
  track_usage: boolean;
  ai_explain: boolean;
  text_size: TextSize;
}

const DEFAULTS: Settings = { star_gesture: true, double_tap_ctrl: true, first_run_done: false, track_usage: false, ai_explain: false, text_size: 100 };

/** Settings from any KeyGlass version: missing fields get their defaults (text_size: 100). */
export function normalizeSettings(raw: Partial<Record<keyof Settings, unknown>> | null | undefined): Settings {
  const r = raw ?? {};
  const bool = (k: Exclude<keyof Settings, "text_size">) => (typeof r[k] === "boolean" ? (r[k] as boolean) : DEFAULTS[k]);
  return {
    star_gesture: bool("star_gesture"),
    double_tap_ctrl: bool("double_tap_ctrl"),
    first_run_done: bool("first_run_done"),
    track_usage: bool("track_usage"),
    ai_explain: bool("ai_explain"),
    text_size: normalizeTextSize(r.text_size),
  };
}
