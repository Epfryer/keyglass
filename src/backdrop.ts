import { invoke } from "@tauri-apps/api/core";

/** Rust sends u32 width, u32 height (LE), then BGRA rows. Returns RGBA ready for ImageData. */
export function decodeBackdrop(buf: ArrayBuffer): { w: number; h: number; rgba: Uint8ClampedArray<ArrayBuffer> } | null {
  if (buf.byteLength < 8) return null;
  const head = new DataView(buf, 0, 8);
  const w = head.getUint32(0, true);
  const h = head.getUint32(4, true);
  if (!w || !h || buf.byteLength !== 8 + w * h * 4) return null;
  const src = new Uint8Array(buf, 8);
  const rgba = new Uint8ClampedArray(new ArrayBuffer(w * h * 4));
  for (let i = 0; i < src.length; i += 4) {
    rgba[i] = src[i + 2];
    rgba[i + 1] = src[i + 1];
    rgba[i + 2] = src[i];
    rgba[i + 3] = 255;
  }
  return { w, h, rgba };
}

/**
 * Blurred picture of the app behind the stay-open guide. The picture starts sharp (it looks
 * exactly like the screen, so the switch is invisible) and then animates into the blur.
 * body[data-bd]: "" = off, "on" = sharp picture, "blur" = blurred.
 */
export class Backdrop {
  private seq: number | null = null;
  private ready = false;
  constructor(private readonly canvas: HTMLCanvasElement) {}

  async show(seq: number | null | undefined): Promise<void> {
    if (seq == null) return this.clear();
    if (seq !== this.seq || !this.ready) {
      this.ready = false;
      const buf = await invoke<ArrayBuffer>("get_backdrop", { seq });
      const img = decodeBackdrop(buf);
      if (!img) return this.clear();
      this.canvas.width = img.w;
      this.canvas.height = img.h;
      this.canvas.getContext("2d")!.putImageData(new ImageData(img.rgba, img.w, img.h), 0, 0);
      this.seq = seq;
      this.ready = true;
    }
    document.body.dataset.bd = "on";
    void this.canvas.offsetWidth; // commit the sharp frame so the blur animates from it
    requestAnimationFrame(() => (document.body.dataset.bd = "blur"));
  }

  /** Animate back to sharp (used right before closing). Resolves when done. */
  unblur(ms = 170): Promise<void> {
    if (document.body.dataset.bd !== "blur") return Promise.resolve();
    document.body.dataset.bd = "on";
    return new Promise((r) => setTimeout(r, ms));
  }

  clear(): void {
    document.body.dataset.bd = "";
  }
}
