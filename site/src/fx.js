import { shake } from "./scuffed.js";
// Draws the effect pools that the Rust core fills (riceltris_core::fx). Every quad's motion is a
// closed-form function of time, so quads are uploaded once, straight from wasm memory, when they
// spawn, and each board is drawn in a single instanced call. Without WebGL2 the same data is drawn
// with a 2D canvas.

const STRIDE = 16;
const BYTES = STRIDE * 4;

const VERT = `#version 300 es
layout(location = 0) in vec4 a0;
layout(location = 1) in vec4 a1;
layout(location = 2) in vec4 a2;
layout(location = 3) in vec4 a3;
uniform vec2 uOrigin;
uniform float uCell;
uniform float uClock;
uniform vec2 uView;
uniform float uDpr;
out vec4 vColor;
void main() {
  float age = uClock - a1.y;
  if (age < 0.0 || age >= a1.z) {
    gl_Position = vec4(2.0, 2.0, 0.0, 1.0);
    vColor = vec4(0.0);
    return;
  }
  float t = age / 1000.0;
  vec2 p = a0.xy + a0.zw * t + vec2(0.0, 0.5 * a1.x * t * t);
  vec2 size = max(a2.xy + a2.zw * t, vec2(0.0));
  float f = age / a1.z;
  float alpha = f < a1.w ? 1.0 : (1.0 - f) / max(1.0 - a1.w, 0.001);
  vec2 lo = floor((uOrigin + (p - size * 0.5) * uCell) * uDpr + 0.5);
  vec2 hi = max(lo + 1.0, floor((uOrigin + (p + size * 0.5) * uCell) * uDpr + 0.5));
  vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1));
  vec2 px = mix(lo, hi, corner) / uDpr;
  gl_Position = vec4(px / uView * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0);
  float a = a3.a * alpha;
  vColor = vec4(a3.rgb * a, a);
}`;

const FRAG = `#version 300 es
precision mediump float;
in vec4 vColor;
out vec4 color;
void main() { color = vColor; }`;

export function fxCapacity() {
  const mem = navigator.deviceMemory ?? 4;
  const cores = navigator.hardwareConcurrency ?? 4;
  return mem <= 2 || cores <= 2 ? 1024 : 2048;
}

const calm = matchMedia("(prefers-reduced-motion: reduce)");

export function reducedMotion() {
  return calm.matches;
}

export function rgba(hex) {
  const h = hex.replace("#", "");
  const full = h.length === 3 ? h.split("").map((c) => c + c).join("") : h.slice(0, 6);
  return ((parseInt(full, 16) << 8) | 0xff) >>> 0;
}

export class FxLayer {
  constructor(memory, under) {
    this.memory = memory;
    this.canvas = document.createElement("canvas");
    this.canvas.className = "fx-layer";
    this.canvas.setAttribute("aria-hidden", "true");
    under.after(this.canvas);
    this.under = under;
    this.boards = new Map();
    this.drawn = false;
    this.lost = false;
    this.ready = false;
    this.canvas.addEventListener("webglcontextlost", (e) => { e.preventDefault(); this.lost = true; });
    this.canvas.addEventListener("webglcontextrestored", () => { this.lost = false; this.initGl(); });
  }

  /** Opens the graphics context, which is slow the first time, then draws nothing once so the driver compiles the shaders. */
  open(fx) {
    if (this.ready) return;
    this.ready = true;
    this.initGl();
    if (!this.gl) return;
    this.upload(this.board("me", fx));
    this.gl.drawArraysInstanced(this.gl.TRIANGLE_STRIP, 0, 4, 1);
    this.drawn = true;
  }

  initGl() {
    const gl = this.canvas.getContext("webgl2", { alpha: true, premultipliedAlpha: true, antialias: false, depth: false, stencil: false, preserveDrawingBuffer: false, powerPreference: "low-power" });
    this.gl = gl;
    this.ctx = gl ? null : this.canvas.getContext("2d");
    for (const b of this.boards.values()) { b.buf = null; b.vao = null; b.full = true; }
    if (!gl) return;
    const shader = (type, src) => {
      const s = gl.createShader(type);
      gl.shaderSource(s, src);
      gl.compileShader(s);
      return s;
    };
    const prog = gl.createProgram();
    gl.attachShader(prog, shader(gl.VERTEX_SHADER, VERT));
    gl.attachShader(prog, shader(gl.FRAGMENT_SHADER, FRAG));
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      this.gl = null;
      this.ctx = this.canvas.getContext("2d");
      return;
    }
    this.prog = prog;
    this.u = Object.fromEntries(["uOrigin", "uCell", "uClock", "uView", "uDpr"].map((n) => [n, gl.getUniformLocation(prog, n)]));
    gl.useProgram(prog);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }

  /** Registers a board's pool; `fx` is a wasm WebFx. */
  board(key, fx) {
    let b = this.boards.get(key);
    if (!b || b.fx !== fx) {
      b = { fx, buf: null, vao: null, full: true, rect: null, view: null };
      this.boards.set(key, b);
    }
    return b;
  }

  forget(key) {
    const b = this.boards.get(key);
    if (b && this.gl) { this.gl.deleteBuffer(b.buf); this.gl.deleteVertexArray(b.vao); }
    this.boards.delete(key);
  }

  /** Where a board's exported row 0, column 0 sits, in CSS pixels, plus its cell size. */
  place(key, x, y, cell) {
    const b = this.boards.get(key);
    if (b) b.rect = [x, y, cell];
  }

  resize(width, height, css, dpr) {
    if (this.canvas.width !== width || this.canvas.height !== height) {
      this.canvas.width = width;
      this.canvas.height = height;
      this.drawn = true;
    }
    this.dpr = dpr;
    this.canvas.style.width = `${css.width}px`;
    this.canvas.style.height = `${css.height}px`;
  }

  pool(b) {
    const buffer = this.memory.buffer;
    if (!b.view || b.view.buffer !== buffer || b.ptr !== b.fx.ptr()) {
      b.ptr = b.fx.ptr();
      b.view = new Float32Array(buffer, b.ptr, b.fx.capacity() * STRIDE);
    }
    return b.view;
  }

  upload(b) {
    const gl = this.gl;
    const cap = b.fx.capacity();
    const dirty = b.fx.take_dirty();
    if (!b.buf) {
      b.buf = gl.createBuffer();
      b.vao = gl.createVertexArray();
      gl.bindVertexArray(b.vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, b.buf);
      gl.bufferData(gl.ARRAY_BUFFER, cap * BYTES, gl.DYNAMIC_DRAW);
      for (let i = 0; i < 4; i++) {
        gl.enableVertexAttribArray(i);
        gl.vertexAttribPointer(i, 4, gl.FLOAT, false, BYTES, i * 16);
        gl.vertexAttribDivisor(i, 1);
      }
      b.full = true;
    } else {
      gl.bindVertexArray(b.vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, b.buf);
    }
    const data = this.pool(b);
    const put = (first, end) => { if (end > first) gl.bufferSubData(gl.ARRAY_BUFFER, first * BYTES, data, first * STRIDE, (end - first) * STRIDE); };
    if (b.full) {
      put(0, cap);
      b.full = false;
    } else if (dirty >= 0) {
      const first = dirty >>> 16;
      const end = dirty & 0xffff;
      if (end > first) put(first, end);
      else { put(first, cap); put(0, end); }
    }
  }

  /** Draws every busy board; returns whether anything is still animating. */
  frame(now) {
    if (this.lost) return false;
    const cssW = this.canvas.width / this.dpr;
    const cssH = this.canvas.height / this.dpr;
    let any = false;
    for (const b of this.boards.values()) if (b.rect && b.fx.alive(now)) any = true;
    if (!any) {
      if (this.drawn) this.wipe();
      return false;
    }
    if (this.gl) {
      const gl = this.gl;
      gl.viewport(0, 0, this.canvas.width, this.canvas.height);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.useProgram(this.prog);
      gl.uniform2f(this.u.uView, cssW, cssH);
      gl.uniform1f(this.u.uDpr, this.dpr);
      for (const b of this.boards.values()) {
        if (!b.rect) continue;
        this.upload(b);
        if (!b.fx.alive(now)) continue;
        const [x, y, cell] = b.rect;
        const [sx, sy] = shake(b.fx, now);
        gl.uniform2f(this.u.uOrigin, x + sx * cell, y + sy * cell);
        gl.uniform1f(this.u.uCell, cell);
        gl.uniform1f(this.u.uClock, b.fx.clock(now));
        gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, b.fx.span());
      }
      gl.bindVertexArray(null);
    } else {
      this.draw2d(now);
    }
    this.drawn = true;
    return true;
  }

  draw2d(now) {
    const ctx = this.ctx;
    const dpr = this.dpr;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, this.canvas.width, this.canvas.height);
    for (const b of this.boards.values()) {
      if (!b.rect || !b.fx.alive(now)) continue;
      b.fx.take_dirty();
      const d = this.pool(b);
      const [ox, oy, cell] = b.rect;
      const [kx, ky] = shake(b.fx, now);
      const sx = ox + kx * cell;
      const sy = oy + ky * cell;
      const clock = b.fx.clock(now);
      const n = b.fx.span();
      for (let i = 0; i < n; i++) {
        const o = i * STRIDE;
        const age = clock - d[o + 5];
        const life = d[o + 6];
        if (age < 0 || age >= life) continue;
        const t = age / 1000;
        const f = age / life;
        const fade = d[o + 7];
        const a = d[o + 15] * (f < fade ? 1 : (1 - f) / Math.max(1 - fade, 0.001));
        const w = Math.max(0, d[o + 8] + d[o + 10] * t);
        const h = Math.max(0, d[o + 9] + d[o + 11] * t);
        const x = d[o] + d[o + 2] * t;
        const y = d[o + 1] + d[o + 3] * t + 0.5 * d[o + 4] * t * t;
        const lx = Math.round((sx + (x - w / 2) * cell) * dpr);
        const ly = Math.round((sy + (y - h / 2) * cell) * dpr);
        ctx.globalAlpha = a;
        ctx.fillStyle = `rgb(${(d[o + 12] * 255) | 0},${(d[o + 13] * 255) | 0},${(d[o + 14] * 255) | 0})`;
        ctx.fillRect(lx, ly, Math.max(1, Math.round((sx + (x + w / 2) * cell) * dpr) - lx), Math.max(1, Math.round((sy + (y + h / 2) * cell) * dpr) - ly));
      }
    }
    ctx.globalAlpha = 1;
  }

  wipe() {
    if (this.gl) {
      this.gl.clearColor(0, 0, 0, 0);
      this.gl.clear(this.gl.COLOR_BUFFER_BIT);
    } else this.ctx?.clearRect(0, 0, this.canvas.width, this.canvas.height);
    this.drawn = false;
  }
}
