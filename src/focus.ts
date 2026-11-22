/**
 * Keyboard focus helpers for the guide.
 *
 * Why these exist: the guide lives in a WebView2. When Tab runs off either end of the page,
 * Chromium hands focus to the host window (WebView2 "MoveFocusRequested", which nobody handles)
 * and clears the page's focused element, so the next key lands on <body>. And the guide re-draws
 * its keyboard, tabs and learning strip on every open and every progress update; re-creating the
 * focused control also drops focus to <body>. These helpers keep focus inside the guide.
 */

/** Tab at the guide's edges: the index to jump to (wrap around), or null to let the browser move focus. */
export function wrapIndex(count: number, index: number, back: boolean): number | null {
  if (count <= 0 || index < 0 || index >= count) return null;
  if (!back && index === count - 1) return 0;
  if (back && index === 0) return count - 1;
  return null;
}

const FOCUSABLE = "button, input, select, textarea, a[href], [tabindex]";

function shown(el: HTMLElement): boolean {
  if (el.closest("[hidden]")) return false;
  const check = (el as HTMLElement & { checkVisibility?: () => boolean }).checkVisibility;
  return typeof check === "function" ? check.call(el) : true;
}

/** Controls Tab can reach inside `root`, in page order (hidden, disabled and roving -1 items left out). */
export function tabStops(root: ParentNode): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(
    (el) => el.tabIndex >= 0 && !(el as HTMLButtonElement).disabled && shown(el),
  );
}

type Identity = { attr: string; value: string } | { cls: string; nth: number };

/** How to find "the same" control again after it has been re-created. */
function identify(el: HTMLElement, root: HTMLElement): Identity | null {
  for (const attr of ["data-key", "data-layer", "id"]) {
    const value = el.getAttribute(attr);
    if (value) return { attr, value };
  }
  const cls = [...el.classList].join(".");
  if (!cls) return null;
  return { cls, nth: [...root.querySelectorAll(`.${cls}`)].indexOf(el) };
}

function find(root: HTMLElement, id: Identity): HTMLElement | null {
  if ("attr" in id) return [...root.querySelectorAll<HTMLElement>(`[${id.attr}]`)].find((el) => el.getAttribute(id.attr) === id.value) ?? null;
  return (root.querySelectorAll<HTMLElement>(`.${id.cls}`)[id.nth] as HTMLElement | undefined) ?? null;
}

let restoring = false;
/** True while keepFocus is putting focus back (so focus handlers can tell it from a user move). */
export function isRestoringFocus(): boolean {
  return restoring;
}

/**
 * Run `rebuild` (which may re-create the controls inside `root`) without losing keyboard focus:
 * if focus was inside `root`, focus the same control again afterwards, or `fallback` if it is gone.
 */
export function keepFocus(root: HTMLElement, rebuild: () => void, fallback?: HTMLElement | null): void {
  const active = document.activeElement as HTMLElement | null;
  const inside = !!active && active !== root && root.contains(active);
  const id = inside ? identify(active!, root) : null;
  rebuild();
  if (!inside || (active!.isConnected && document.activeElement === active)) return;
  const again = id ? find(root, id) : null;
  const target = again && again.isConnected ? again : fallback ?? null;
  if (!target) return;
  if (target === again && again.tabIndex < 0 && again.parentElement) {
    // A roving Tab stop (the on-screen keys): the restored key becomes the group's one Tab stop.
    for (const sib of again.parentElement.querySelectorAll<HTMLElement>("[tabindex='0']")) sib.tabIndex = -1;
    again.tabIndex = 0;
  }
  restoring = true;
  try {
    target.focus();
  } finally {
    restoring = false;
  }
}
