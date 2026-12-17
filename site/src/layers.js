/**
 * Parts of the screen that change only now and then, each kept on its own canvas. A part is painted again when
 * one of its inputs changes; every other frame copies it in a single draw.
 */
export class Layers {
  constructor() {
    this.parts = new Map();
  }

  /** Copies part `name` (w × h device pixels) to (x, y), first calling `paint` with its context if `inputs` changed. */
  draw(ctx, name, x, y, w, h, inputs, paint) {
    let p = this.parts.get(name);
    if (!p) {
      const canvas = document.createElement("canvas");
      // Opaque like the screen itself, so text is smoothed the same way on both.
      p = { canvas, ctx: canvas.getContext("2d", { alpha: false }), inputs: null };
      this.parts.set(name, p);
    }
    if (p.canvas.width !== w || p.canvas.height !== h) {
      p.canvas.width = w;
      p.canvas.height = h;
      p.inputs = null;
    }
    if (!p.inputs || p.inputs.length !== inputs.length || inputs.some((v, i) => v !== p.inputs[i])) {
      p.inputs = inputs;
      paint(p.ctx);
    }
    ctx.drawImage(p.canvas, x, y);
  }

  forget(name) {
    this.parts.delete(name);
  }

  clear() {
    this.parts.clear();
  }
}
