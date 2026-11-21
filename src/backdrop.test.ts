import { describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
import { decodeBackdrop } from "./backdrop";

function pack(w: number, h: number, bgra: number[]): ArrayBuffer {
  const buf = new ArrayBuffer(8 + bgra.length);
  const v = new DataView(buf);
  v.setUint32(0, w, true);
  v.setUint32(4, h, true);
  new Uint8Array(buf, 8).set(bgra);
  return buf;
}

describe("decodeBackdrop", () => {
  it("swaps BGRA to RGBA and makes it opaque", () => {
    const img = decodeBackdrop(pack(2, 1, [10, 20, 30, 0, 1, 2, 3, 0]));
    expect(img?.w).toBe(2);
    expect(img?.h).toBe(1);
    expect([...img!.rgba]).toEqual([30, 20, 10, 255, 3, 2, 1, 255]);
  });
  it("rejects empty or truncated data", () => {
    expect(decodeBackdrop(new ArrayBuffer(0))).toBeNull();
    expect(decodeBackdrop(pack(4, 4, [1, 2, 3, 4]))).toBeNull();
  });
});
