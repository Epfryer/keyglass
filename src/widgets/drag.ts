/** Moveable widgets: pure position math (tested) plus the pointer wiring. */
export interface Pos { x: number; y: number }
export interface Size { w: number; h: number }

/** Keep a widget of `size` fully inside `bounds` (with a small margin). */
export function clampPos(p: Pos, size: Size, bounds: Size, margin = 6): Pos {
  const maxX = Math.max(margin, bounds.w - size.w - margin);
  const maxY = Math.max(margin, bounds.h - size.h - margin);
  return { x: Math.round(Math.min(Math.max(p.x, margin), maxX)), y: Math.round(Math.min(Math.max(p.y, margin), maxY)) };
}

/** Saved spot (relative to the guide's top-left), or null if none / unreadable. */
export function loadPos(storage: Pick<Storage, "getItem">, id: string): Pos | null {
  try {
    const raw = JSON.parse(storage.getItem(`widget-pos:${id}`) ?? "null") as unknown;
    if (raw && typeof raw === "object" && Number.isFinite((raw as Pos).x) && Number.isFinite((raw as Pos).y)) {
      return { x: (raw as Pos).x, y: (raw as Pos).y };
    }
  } catch { /* fall through */ }
  return null;
}

export function savePos(storage: Pick<Storage, "setItem">, id: string, p: Pos): void {
  storage.setItem(`widget-pos:${id}`, JSON.stringify({ x: Math.round(p.x), y: Math.round(p.y) }));
}

/**
 * First spot: to the right of the guide if the window has room there (stay-open guide over a
 * big app), otherwise tucked in the guide's top-right corner just below the search box.
 */
export function defaultPos(guide: { left: number; top: number; w: number }, below: number, size: Size, win: Size): Pos {
  const gap = 16;
  if (guide.left + guide.w + gap + size.w + gap <= win.w) return { x: guide.w + gap, y: 10 };
  return { x: guide.w - size.w - 26, y: Math.max(10, below - guide.top + 8) };
}

/** Drag `el` by `handle`. `origin()` is the guide's top-left in window pixels; positions are stored relative to it. */
export function makeDraggable(opts: {
  id: string;
  el: HTMLElement;
  handle: HTMLElement;
  origin: () => Pos;
  fallback: () => Pos;
  storage?: Storage;
}): { place: () => void } {
  const { id, el, handle, origin } = opts;
  const storage = opts.storage ?? localStorage;
  const size = (): Size => ({ w: el.offsetWidth, h: el.offsetHeight });
  const win = (): Size => ({ w: window.innerWidth, h: window.innerHeight });
  const put = (abs: Pos) => {
    const c = clampPos(abs, size(), win());
    el.style.left = `${c.x}px`;
    el.style.top = `${c.y}px`;
    return c;
  };
  const place = () => {
    const o = origin();
    const rel = loadPos(storage, id) ?? opts.fallback();
    put({ x: o.x + rel.x, y: o.y + rel.y });
  };

  let grab: { dx: number; dy: number } | null = null;
  handle.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    handle.setPointerCapture(e.pointerId);
    grab = { dx: e.clientX - el.offsetLeft, dy: e.clientY - el.offsetTop };
    el.classList.add("dragging");
  });
  handle.addEventListener("pointermove", (e) => {
    if (grab) put({ x: e.clientX - grab.dx, y: e.clientY - grab.dy });
  });
  const drop = (e: PointerEvent) => {
    if (!grab) return;
    grab = null;
    el.classList.remove("dragging");
    if (handle.hasPointerCapture(e.pointerId)) handle.releasePointerCapture(e.pointerId);
    const o = origin();
    savePos(storage, id, { x: el.offsetLeft - o.x, y: el.offsetTop - o.y });
  };
  handle.addEventListener("pointerup", drop);
  handle.addEventListener("pointercancel", drop);
  // Double-click the bar to put it back where it started.
  handle.addEventListener("dblclick", () => {
    storage.removeItem(`widget-pos:${id}`);
    place();
  });
  window.addEventListener("resize", place);
  return { place };
}
