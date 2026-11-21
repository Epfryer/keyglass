import { renderParts } from "./chips";
import { layerColors, layerMods, PLAIN_COLOR, triggerParts, type Binding, type Part } from "./keys";
import { browse, howCounts, topicCounts, toRows, type Filter, type How, type Row } from "./browse";
import type { Topic, ExplainData } from "./plain";
import { moreLines } from "./plain";

const MAX_ROWS = 300;
const TYPED_COLOR = "#ff7ab6";

export interface Palette {
  setBindings(b: Binding[], data?: ExplainData | null): void;
  open(): void;
  close(): void;
  toggle(): void;
  isOpen(): boolean;
  /** Fresh start each time the guide opens: empty search, all filters, list closed. */
  reset(): void;
}

function howLabel(h: How): Part[] {
  if (h === "none") return [{ text: "Single keys" }];
  if (h === "typed") return [{ text: "Typed commands" }];
  if (h === "Other") return [{ text: "Other combos" }];
  const parts: Part[] = [{ text: "Hold " }];
  layerMods(h).forEach((m, i) => {
    if (i) parts.push({ text: " + " });
    parts.push({ mod: m });
  });
  return parts;
}

function howColor(h: How | "all"): string {
  if (h === "all") return PLAIN_COLOR;
  if (h === "typed") return TYPED_COLOR;
  return layerColors(h)[0];
}

function chip(label: Part[] | string, count: number, active: boolean, color: string, onClick: () => void): HTMLButtonElement {
  const b = document.createElement("button");
  b.className = "filter" + (active ? " active" : "");
  b.style.setProperty("--c1", color);
  b.append(typeof label === "string" ? label : renderParts(label));
  const c = document.createElement("span");
  c.className = "count";
  c.textContent = String(count);
  b.append(c);
  // mousedown, not click: keeps focus in the search box so typing keeps working
  b.addEventListener("mousedown", (e) => {
    e.preventDefault();
    onClick();
  });
  return b;
}

/**
 * The drop-down list under the search box: two rows of filters (how you do it, what it's for)
 * and every shortcut with a plain-English explanation. Opens when you click the search box,
 * click the title, start typing, or press the down arrow.
 */
export function setupPalette(input: HTMLInputElement, dropdown: HTMLElement, onPick: (r: Row) => void, data?: ExplainData | null): Palette {
  const howEl = dropdown.querySelector<HTMLElement>("#how-filters")!;
  const topicEl = dropdown.querySelector<HTMLElement>("#topic-filters")!;
  const list = dropdown.querySelector<HTMLElement>("#results")!;
  const summary = dropdown.querySelector<HTMLElement>("#summary")!;
  let rows: Row[] = [];
  let shown: Row[] = [];
  let currentData: ExplainData | null | undefined = data;
  let cursor = -1;
  const f: Filter = { how: "all", topic: "all", query: "" };

  const isOpen = () => document.body.dataset.dropdown === "1";

  function renderFilters(): void {
    const total = rows.length;
    howEl.replaceChildren(
      chip("Everything", total, f.how === "all", howColor("all"), () => set({ how: "all" })),
      ...howCounts(rows).map(([h, n]) => chip(howLabel(h), n, f.how === h, howColor(h), () => set({ how: h }))),
    );
    topicEl.replaceChildren(
      chip("All topics", total, f.topic === "all", PLAIN_COLOR, () => set({ topic: "all" })),
      ...topicCounts(rows).map(([t, n]) => chip(t, n, f.topic === t, PLAIN_COLOR, () => set({ topic: t as Topic }))),
    );
  }

  function rowEl(r: Row, i: number): HTMLLIElement {
    const li = document.createElement("li");
    li.className = "row" + (i === cursor ? " cursor" : "");
    li.style.setProperty("--c1", howColor(r.how));
    const how = document.createElement("div");
    how.className = "how";
    how.append(renderParts(triggerParts(r.b)));
    const text = document.createElement("div");
    text.className = "text";
    const t = document.createElement("strong");
    t.textContent = r.ex.title;
    const p = document.createElement("span");
    p.className = "plain";
    p.textContent = r.ex.plain;
    text.append(t, p);
    const more = moreLines(r.ex);
    if (more.length && i === cursor) {
      for (const line of more) {
        const m = document.createElement("span");
        m.className = "more";
        m.textContent = line;
        text.append(m);
      }
    }
    li.append(how, text);
    li.addEventListener("mousedown", (e) => {
      e.preventDefault();
      pick(r);
    });
    return li;
  }

  function renderList(): void {
    shown = browse(rows, f);
    const visible = shown.slice(0, MAX_ROWS);
    const items: HTMLLIElement[] = [];
    const grouped = !f.query.trim() && f.topic === "all";
    let lastTopic = "";
    visible.forEach((r, i) => {
      if (grouped && r.ex.topic !== lastTopic) {
        lastTopic = r.ex.topic;
        const g = document.createElement("li");
        g.className = "group";
        g.textContent = r.ex.topic;
        items.push(g);
      }
      items.push(rowEl(r, i));
    });
    if (!shown.length) {
      const e = document.createElement("li");
      e.className = "empty";
      e.textContent = f.query.trim()
        ? `Nothing found for “${f.query.trim()}”. Try a simpler word, like “save”, “zoom” or “copy”.`
        : "Nothing here. Try another filter.";
      items.push(e);
    }
    list.replaceChildren(...items);
    summary.textContent = !rows.length
      ? ""
      : shown.length === rows.length
        ? `${rows.length} shortcuts. Click one to see it on the keyboard.`
        : `Showing ${Math.min(shown.length, MAX_ROWS)} of ${rows.length}. Click one to see it on the keyboard.`;
  }

  function render(): void {
    renderFilters();
    renderList();
  }

  function set(p: Partial<Filter>): void {
    Object.assign(f, p);
    cursor = -1;
    render();
    list.scrollTop = 0;
  }

  function open(): void {
    if (!rows.length || isOpen()) return;
    document.body.dataset.dropdown = "1";
    render();
  }

  function close(): void {
    document.body.dataset.dropdown = "";
    cursor = -1;
  }

  function pick(r: Row): void {
    close();
    onPick(r);
  }

  function moveCursor(d: number): void {
    const n = Math.min(shown.length, MAX_ROWS);
    if (!n) return;
    cursor = (cursor + d + n) % n;
    renderList();
    list.querySelector(".cursor")?.scrollIntoView({ block: "nearest" });
  }

  input.addEventListener("mousedown", () => open());
  input.addEventListener("input", () => {
    open();
    set({ query: input.value });
  });
  input.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      if (!isOpen()) open();
      else moveCursor(1);
    } else if (e.key === "ArrowUp" && isOpen()) {
      e.preventDefault();
      moveCursor(-1);
    } else if (e.key === "Enter" && isOpen()) {
      const r = shown[cursor >= 0 ? cursor : 0];
      if (r) pick(r);
    }
  });
  // Clicking anywhere outside the search box, the list and the title closes the list.
  document.addEventListener("mousedown", (e) => {
    const t = e.target as HTMLElement;
    if (isOpen() && !dropdown.contains(t) && t !== input && !t.closest?.("#app-name")) close();
  });

  return {
    setBindings(b, nextData) {
      currentData = nextData;
      rows = toRows(b, currentData);
      if (isOpen()) render();
    },
    open,
    close,
    toggle: () => (isOpen() ? close() : open()),
    isOpen,
    reset() {
      input.value = "";
      Object.assign(f, { how: "all", topic: "all", query: "" });
      close();
    },
  };
}
