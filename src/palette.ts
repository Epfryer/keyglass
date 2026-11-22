import { renderParts } from "./chips";
import { layerColors, layerMods, PLAIN_COLOR, triggerParts, type Binding, type Part } from "./keys";
import { browse, howCounts, topicCounts, toRows, type Filter, type How, type Row } from "./browse";
import type { Topic, ExplainData } from "./plain";
import { moreLines } from "./plain";
import { lessonForEnter, matchLessons, showSteps, type Lesson } from "./lessons";

const MAX_ROWS = 300;
const TYPED_COLOR = "#ff7ab6";

export interface Palette {
  setBindings(b: Binding[], data?: ExplainData | null, lessons?: Lesson[]): void;
  /** The app's "Start here" keys (beginner essentials). */
  setEssentials(triggers: string[]): void;
  startLesson(): boolean;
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
  b.addEventListener("click", (e) => {
    if (e.detail === 0) onClick(); // Enter/Space on a focused chip (a mouse click already ran on mousedown)
  });
  b.setAttribute("aria-pressed", String(active));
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
  let lessons: Lesson[] = [];
  let bindings: Binding[] = [];
  /** The lesson being followed; stays open while you try its steps, until Back or the guide closes. */
  let lesson: Lesson | null = null;
  const done = new Set<number>();
  const f: Filter = { how: "all", topic: "all", query: "", start: null };
  let essentials = new Set<string>();

  const isOpen = () => document.body.dataset.dropdown === "1";

  function renderFilters(): void {
    const total = rows.length;
    const startN = rows.filter((r) => essentials.has(r.b.trigger.toLowerCase())).length;
    howEl.replaceChildren(
      ...(startN ? [chip("★ Start here", startN, !!f.start, "#f2c14e", () => set({ start: f.start ? null : essentials, how: "all", topic: "all" }))] : []),
      chip("Everything", total, f.how === "all" && !f.start, howColor("all"), () => set({ how: "all", start: null })),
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
    li.id = `kg-opt-${i}`;
    li.setAttribute("role", "option");
    li.setAttribute("aria-selected", String(i === cursor));
    li.style.setProperty("--c1", howColor(r.how));
    const how = document.createElement("div");
    how.className = "how";
    how.append(renderParts(triggerParts(r.b)));
    const text = document.createElement("div");
    text.className = "text";
    const t = document.createElement("strong");
    t.textContent = r.b.source === "user" ? `${r.ex.title} — yours` : r.ex.title;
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

  let lessonHits: Lesson[] = [];
  function openLesson(l: Lesson): void {
    lesson = l;
    done.clear();
    renderList();
    list.scrollTop = 0;
    document.dispatchEvent(new CustomEvent("kg-lesson", { detail: `lesson open ${l.id} steps=${l.steps.length}` }));
  }

  /** Enter inside a lesson: show the next step you haven't tried. */
  function nextStep(): void {
    if (!lesson) return;
    const i = lesson.steps.findIndex((_, k) => !done.has(k));
    const el = list.querySelectorAll<HTMLElement>(".lesson-step")[i < 0 ? 0 : i];
    el?.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, cancelable: true }));
  }

  function lessonCard(l: Lesson): HTMLLIElement {
    const li = document.createElement("li");
    li.className = "lesson-card";
    const t = document.createElement("strong");
    t.textContent = l.title;
    const g = document.createElement("span");
    g.className = "plain";
    g.textContent = `${l.goal} ${l.steps.length} steps.`;
    const tag = document.createElement("span");
    tag.className = "lesson-tag";
    tag.textContent = l.level === "first steps" ? "First steps" : "Next steps";
    const text = document.createElement("div");
    text.className = "text";
    text.append(t, g);
    li.append(tag, text);
    li.addEventListener("mousedown", (e) => {
      e.preventDefault();
      openLesson(l);
    });
    return li;
  }

  function renderLesson(l: Lesson): void {
    const items: HTMLElement[] = [];
    const head = document.createElement("li");
    head.className = "lesson-head";
    const back = document.createElement("button");
    back.className = "filter";
    back.textContent = "\u2190 All shortcuts";
    back.addEventListener("mousedown", (e) => {
      e.preventDefault();
      lesson = null;
      renderList();
    });
    const t = document.createElement("strong");
    t.textContent = l.title;
    const g = document.createElement("span");
    g.className = "plain";
    g.textContent = l.goal;
    head.append(back, t, g);
    items.push(head);
    showSteps(l, bindings, currentData ?? null).forEach((s, i) => {
      const li = document.createElement("li");
      li.className = "row lesson-step" + (done.has(i) ? " done" : "");
      const row = s.binding ? rows.find((r) => r.b === s.binding) : undefined;
      li.style.setProperty("--c1", row ? howColor(row.how) : PLAIN_COLOR);
      const n = document.createElement("span");
      n.className = "step-n";
      n.textContent = done.has(i) ? "\u2713" : String(i + 1);
      const how = document.createElement("div");
      how.className = "how";
      if (s.binding) how.append(renderParts(triggerParts(s.binding)));
      else how.textContent = "Find it in the menus";
      const text = document.createElement("div");
      text.className = "text";
      const st = document.createElement("strong");
      st.textContent = s.step.say;
      const sp = document.createElement("span");
      sp.className = "plain";
      sp.textContent = s.title;
      text.append(st, sp);
      li.append(n, how, text);
      li.addEventListener("mousedown", (e) => {
        e.preventDefault();
        done.add(i);
        document.dispatchEvent(new CustomEvent("kg-lesson", { detail: `lesson step ${i + 1} ${s.step.command} keys=${s.binding?.trigger ?? "none"}` }));
        if (row) pick(row);
        else renderList();
      });
      items.push(li);
    });
    list.replaceChildren(...items);
    for (const li of items) if (!li.getAttribute("role")) li.setAttribute("role", li.classList.contains("group") ? "presentation" : "option");
    if (cursor >= 0 && cursor < Math.min(shown.length, MAX_ROWS)) input.setAttribute("aria-activedescendant", `kg-opt-${cursor}`);
    else input.removeAttribute("aria-activedescendant");
    summary.textContent = `${done.size} of ${l.steps.length} steps tried. Click a step to see its keys. KeyGlass only shows the keys; you press them in your app.`;
  }

  function renderList(): void {
    dropdown.dataset.lesson = lesson ? "1" : "";
    if (lesson) {
      renderLesson(lesson);
      return;
    }
    shown = browse(rows, f);
    const visible = shown.slice(0, MAX_ROWS);
    const items: HTMLLIElement[] = [];
    const grouped = !f.query.trim() && f.topic === "all";
    lessonHits = f.how !== "all" || f.topic !== "all" ? [] : f.query.trim() ? matchLessons(lessons, f.query) : lessons;
    if (lessonHits.length) {
      const g = document.createElement("li");
      g.className = "group";
      g.textContent = f.query.trim() ? "Lessons" : "Start here: short lessons";
      items.push(g, ...lessonHits.map(lessonCard));
    }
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
    if (!shown.length && !lessonHits.length) {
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
    input.setAttribute("aria-expanded", "true");
    render();
  }

  function close(): void {
    document.body.dataset.dropdown = "";
    input.setAttribute("aria-expanded", "false");
    input.removeAttribute("aria-activedescendant");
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
      if (lesson) return nextStep();
      // A typed task that names a lesson ("floor plan") opens the lesson; arrow keys still pick shortcuts.
      const task = cursor < 0 ? (lessonForEnter(lessons, f.query) ?? (!shown.length && lessonHits[0]) ?? null) : null;
      if (task) return openLesson(task);
      const r = shown[cursor >= 0 ? cursor : 0];
      if (r) pick(r);
    } else if (e.key === "Enter" && !isOpen()) {
      e.preventDefault(); // Enter in the empty search box opens the full list (keyboard users' way in)
      open();
    } else if (e.key === "Backspace" && lesson && !input.value) {
      lesson = null;
      renderList();
    }
  });
  // Clicking anywhere outside the search box, the list and the title closes the list.
  document.addEventListener("mousedown", (e) => {
    const t = e.target as HTMLElement;
    if (isOpen() && !dropdown.contains(t) && t !== input && !t.closest?.("#app-name")) close();
  });

  return {
    startLesson() {
      if (!lessons.length) return false;
      open();
      openLesson(lessons[0]);
      input.focus();
      return true;
    },
    setEssentials(triggers) {
      essentials = new Set(triggers.map((t) => t.toLowerCase()));
      if (f.start) f.start = essentials;
      if (isOpen()) render();
    },
    setBindings(b, nextData, nextLessons) {
      currentData = nextData;
      bindings = b;
      if (nextLessons !== undefined && nextLessons !== lessons) {
        lessons = nextLessons;
        lesson = null;
      }
      rows = toRows(b, currentData);
      if (isOpen()) render();
    },
    open,
    close,
    toggle: () => (isOpen() ? close() : open()),
    isOpen,
    reset() {
      input.value = "";
      Object.assign(f, { how: "all", topic: "all", query: "", start: null });
      close();
    },
  };
}
