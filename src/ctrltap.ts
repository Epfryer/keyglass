// Double-tap Ctrl inside the focused guide window = close it (same rule as the system hook).
const TAP_MAX_MS = 300;
const BETWEEN_MAX_MS = 400;

export class CtrlDoubleTap {
  private downAt: number | null = null;
  private clean = false;
  private lastTap: number | null = null;

  /** A fresh (non-repeat) Ctrl press. Always restarts the press, so a key-up that was
   *  missed while the window was hidden can't leave stale state behind. */
  down(t: number): void {
    this.downAt = t;
    this.clean = true;
  }

  /** Window lost focus or was hidden: forget everything. */
  reset(): void {
    this.downAt = null;
    this.clean = false;
    this.lastTap = null;
  }

  /** Returns true on the second clean, quick tap. */
  up(t: number): boolean {
    const d = this.downAt;
    this.downAt = null;
    if (d === null || !this.clean || t - d > TAP_MAX_MS) {
      this.lastTap = null;
      return false;
    }
    if (this.lastTap !== null && d - this.lastTap <= BETWEEN_MAX_MS) {
      this.lastTap = null;
      return true;
    }
    this.lastTap = t;
    return false;
  }

  other(): void {
    this.clean = false;
    this.lastTap = null;
  }
}
