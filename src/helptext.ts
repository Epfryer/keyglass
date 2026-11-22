/** Help wording for the "?" panel: plain, short, friendly. Pure, so it is unit-tested. */
import type { Settings } from "./textsize";

export interface OpenWay {
  how: string;
  detail: string;
  /** Turned off in the settings (tray menu). */
  off: boolean;
}

const TURN_ON = "It's turned off right now. Right-click the KeyGlass icon by the clock to turn it back on.";

/** The ways to open the guide, with a note on any that are turned off. */
export function openWays(s: Pick<Settings, "star_gesture" | "double_tap_ctrl">): OpenWay[] {
  return [
    { how: "Double-tap Ctrl", detail: s.double_tap_ctrl ? "Press the Ctrl key twice, quickly. Do it again to close the guide." : TURN_ON, off: !s.double_tap_ctrl },
    { how: "Hold Ctrl + Shift + /", detail: "Hold them for a quick look, and let go to hide it. Tap them to keep the guide open.", off: false },
    { how: "Draw a star with your mouse", detail: s.star_gesture ? "Move the mouse in a quick star shape, without pressing a button." : TURN_ON, off: !s.star_gesture },
    { how: "Click the KeyGlass icon", detail: "It sits by the clock, at the bottom right of your screen. Look under the small arrow if you can't see it.", off: false },
  ];
}

export const HELP = {
  title: "Help and settings",
  intro: "KeyGlass shows the keyboard shortcuts of the app you are using. It only shows them. You press them yourself.",
  openTitle: "How to open KeyGlass",
  close: "To close the guide, press Esc.",
  sizeTitle: "Text size",
  choicesTitle: "Your choices",
  usage: "Count which shortcuts I use",
  usageHint: "This helps KeyGlass see what you have learned. It stays on this PC and never records what you type.",
  ai: "Explain other apps with my local AI",
  aiHint: "For apps KeyGlass doesn't know yet, an AI app on this PC writes best guesses. It needs LM Studio running.",
  startOverTitle: "Start over",
  welcome: "Show the welcome card again",
  reset: "Reset my learning progress",
  resetWarning: "This forgets which shortcuts you know, your streak and what you looked up, in every app. Your settings stay as they are.",
  resetYes: "Yes, reset it",
  resetNo: "No, keep it",
  resetDone: "Done. Your learning progress is cleared.",
  resetFailed: "Sorry, that didn't work. Please try again.",
  saved: "Saved.",
  done: "Done",
} as const;

const JARGON = /\b(toggle|hotkey|config|settings\.json|telemetry|keystroke|daemon|api|json|webview|modal|overlay)\b/i;
const MAX_WORDS = 22;

/** Plain-words check for help text: no jargon, no sentence longer than MAX_WORDS words. */
export function plainEnough(text: string): boolean {
  if (JARGON.test(text)) return false;
  return text.split(/[.!?]+\s*/).every((sentence) => sentence.split(/\s+/).filter(Boolean).length <= MAX_WORDS);
}
