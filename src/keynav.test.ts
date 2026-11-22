import { describe, expect, it } from "vitest";
import { nextKey, spoken } from "./keyboard";

describe("keyboard navigation of the on-screen keys", () => {
  // two rows: [0]=(0,0) [1]=(50,0) [2]=(100,0); [3]=(10,50) [4]=(90,50)
  const pos = [{ x: 0, y: 0 }, { x: 50, y: 0 }, { x: 100, y: 0 }, { x: 10, y: 50 }, { x: 90, y: 50 }];
  it("moves along rows with Left/Right and wraps to the next row", () => {
    expect(nextKey(pos, 0, "ArrowRight")).toBe(1);
    expect(nextKey(pos, 2, "ArrowRight")).toBe(3);
    expect(nextKey(pos, 0, "ArrowLeft")).toBe(0);
    expect(nextKey(pos, 1, "End")).toBe(4);
  });
  it("Up/Down go to the nearest key in the next row", () => {
    expect(nextKey(pos, 2, "ArrowDown")).toBe(4);
    expect(nextKey(pos, 3, "ArrowUp")).toBe(0);
    expect(nextKey(pos, 4, "ArrowDown")).toBe(4);
    expect(nextKey(pos, 0, "a")).toBe(-1);
  });
  it("reads shortcuts aloud", () => {
    expect(spoken("Ctrl+Shift+S")).toBe("Ctrl plus Shift plus S");
    expect(spoken("Ctrl++")).toBe("Ctrl plus Plus");
  });
});
