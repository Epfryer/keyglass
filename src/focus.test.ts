// @vitest-environment happy-dom
import { beforeEach, describe, expect, it } from "vitest";
import { isRestoringFocus, keepFocus, tabStops, wrapIndex } from "./focus";

describe("Tab wraps at the guide's edges", () => {
  it("Tab on the last control goes back to the first", () => {
    expect(wrapIndex(4, 3, false)).toBe(0);
  });
  it("Shift+Tab on the first control goes to the last", () => {
    expect(wrapIndex(4, 0, true)).toBe(3);
  });
  it("in the middle the browser moves focus as usual", () => {
    expect(wrapIndex(4, 1, false)).toBeNull();
    expect(wrapIndex(4, 1, true)).toBeNull();
    expect(wrapIndex(4, 3, true)).toBeNull();
  });
  it("nothing to wrap: no controls, or focus is not on one of them", () => {
    expect(wrapIndex(0, -1, false)).toBeNull();
    expect(wrapIndex(3, -1, false)).toBeNull();
  });
});

describe("tab stops", () => {
  beforeEach(() => { document.body.innerHTML = ""; });
  it("lists focusable controls in page order, skipping hidden, disabled and roving (-1) ones", () => {
    document.body.innerHTML = `<div id="root">
      <button id="a">a</button><button id="b" hidden>b</button><input id="c" />
      <div id="d" tabindex="-1"></div><div id="e" tabindex="0"></div>
      <button id="f" disabled>f</button><div hidden><button id="g">g</button></div></div>`;
    expect(tabStops(document.getElementById("root")!).map((el) => el.id)).toEqual(["a", "c", "e"]);
  });
});

describe("keeping focus through a re-render", () => {
  beforeEach(() => { document.body.innerHTML = `<input id="search" /><div id="root"></div>`; });
  const root = () => document.getElementById("root")!;
  const keys = (ids: string[]) => () => {
    root().replaceChildren(...ids.map((id, i) => {
      const k = document.createElement("div");
      k.className = "key bound";
      k.dataset.key = id;
      k.tabIndex = i === 0 ? 0 : -1;
      return k;
    }));
  };

  it("puts focus back on the same key after the keys are re-created", () => {
    keys(["A", "S", "D"])();
    (root().querySelector('[data-key="S"]') as HTMLElement).focus();
    keepFocus(root(), keys(["A", "S", "D"]));
    const now = document.activeElement as HTMLElement;
    expect(now.dataset.key).toBe("S");
    expect(now.tabIndex).toBe(0); // the roving Tab stop moves with it
    expect((root().querySelector('[data-key="A"]') as HTMLElement).tabIndex).toBe(-1);
  });

  it("restores a layer tab and a button found by its class", () => {
    root().innerHTML = `<button data-layer="Ctrl">c</button><button class="strip-mute">x</button>`;
    (root().querySelector(".strip-mute") as HTMLElement).focus();
    keepFocus(root(), () => { root().innerHTML = `<button data-layer="Ctrl">c</button><button class="strip-mute">x</button>`; });
    expect((document.activeElement as HTMLElement).className).toBe("strip-mute");
  });

  it("falls back (e.g. to the search box) when the control is gone", () => {
    keys(["A", "S"])();
    (root().querySelector('[data-key="S"]') as HTMLElement).focus();
    const search = document.getElementById("search") as HTMLInputElement;
    keepFocus(root(), keys(["A"]), search);
    expect(document.activeElement).toBe(search);
  });

  it("leaves focus alone when it was outside the re-rendered part", () => {
    const search = document.getElementById("search") as HTMLInputElement;
    search.focus();
    keepFocus(root(), keys(["A"]));
    expect(document.activeElement).toBe(search);
  });

  it("flags the restore so a restored key isn't counted as a new look-up", () => {
    keys(["A"])();
    const seen: boolean[] = [];
    (root().querySelector('[data-key="A"]') as HTMLElement).focus();
    keepFocus(root(), () => {
      keys(["A"])();
      root().querySelector('[data-key="A"]')!.addEventListener("focus", () => seen.push(isRestoringFocus()));
    });
    expect(seen).toEqual([true]);
    expect(isRestoringFocus()).toBe(false);
  });
});
