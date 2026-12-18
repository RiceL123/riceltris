// Scuffed mode's picture for a game (scuffed.js): the game as a starved video stream would show it. A few times a
// second the screen is taken at a few hundred lines, cut into 8×8 blocks and coded the way a JPEG is at a very low
// quality (a real DCT, the standard tables, colour cut harder than brightness), decoded, and shown blurred back up
// to size. A block that has hardly changed keeps its old pixels until the next keyframe, so whatever moves smears,
// as it does between a video's keyframes. The game's own canvases go on drawing underneath, unseen.
const LINES = 240;
const FPS = 15;
const KEYFRAME_EVERY = 12;
const STILL = 0.03; // a block's mean change, below which it keeps its old pixels
const QUALITY = 10;

// The example tables of the JPEG standard (ITU-T T.81, Annex K), row by row.
const LUMA = [16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56,
  14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92,
  49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99];
const CHROMA = [17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99,
  47, 66, 99, 99, 99, 99, 99, 99, ...Array(32).fill(99)];

// A table's steps at QUALITY, scaled the way libjpeg scales them, as fractions of a full channel.
const steps = (table) => {
  const scale = QUALITY < 50 ? 5000 / QUALITY : 200 - 2 * QUALITY;
  return Float32Array.from(table, (q) => Math.min(255, Math.max(1, Math.floor((q * scale + 50) / 100))) / 255);
};

const VERTEX = `#version 300 es
void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0); }`;
const COMMON = `#version 300 es
precision highp float;
precision highp int;
float cosine(int x, int k) { return cos(float((2 * x + 1) * k) * 3.14159265 / 16.0); }
float weight(int k) { return k == 0 ? 0.70710678 : 1.0; }`;

// One texel a coefficient of its block, quantised; alpha set across a block that is to keep its old pixels.
const ENCODE = `${COMMON}
uniform sampler2D frame, shown;
uniform float lumaSteps[64], chromaSteps[64];
uniform bool keyframe;
out vec4 coefficient;
vec3 ycbcr(vec3 c) {
  return vec3(dot(c, vec3(0.299, 0.587, 0.114)) - 0.5, dot(c, vec3(-0.168736, -0.331264, 0.5)), dot(c, vec3(0.5, -0.418688, -0.081312)));
}
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy), corner = p / 8 * 8, k = p - corner;
  vec3 sum = vec3(0.0);
  float change = 0.0;
  for (int y = 0; y < 8; y++) for (int x = 0; x < 8; x++) {
    ivec2 at = corner + ivec2(x, y);
    vec3 c = texelFetch(frame, at, 0).rgb;
    change += distance(c, texelFetch(shown, at, 0).rgb);
    sum += ycbcr(c) * cosine(x, k.x) * cosine(y, k.y);
  }
  sum *= 0.25 * weight(k.x) * weight(k.y);
  int i = k.y * 8 + k.x;
  vec3 step = vec3(lumaSteps[i], chromaSteps[i], chromaSteps[i]);
  coefficient = vec4(round(sum / step) * step, !keyframe && change < ${(STILL * 64).toFixed(2)} ? 1.0 : 0.0);
}`;

// Back to pixels from the coefficients, or the block as it was last shown.
const DECODE = `${COMMON}
uniform sampler2D coefficients, shown;
out vec4 color;
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy), corner = p / 8 * 8, k = p - corner;
  if (texelFetch(coefficients, corner, 0).a > 0.5) { color = texelFetch(shown, p, 0); return; }
  vec3 f = vec3(0.0);
  for (int v = 0; v < 8; v++) for (int u = 0; u < 8; u++)
    f += weight(u) * weight(v) * texelFetch(coefficients, corner + ivec2(u, v), 0).rgb * cosine(k.x, u) * cosine(k.y, v);
  f = f * 0.25 + vec3(0.5, 0.0, 0.0);
  color = vec4(clamp(vec3(f.x + 1.402 * f.z, f.x - 0.344136 * f.y - 0.714136 * f.z, f.x + 1.772 * f.y), 0.0, 1.0), 1.0);
}`;

export class Codec {
  /** Codes what `sources` (canvases, bottom first) show, over the first of them. */
  constructor(sources) {
    this.sources = sources;
    this.canvas = document.createElement("canvas");
    this.canvas.className = "codec";
    this.canvas.setAttribute("aria-hidden", "true");
    sources.at(-1).after(this.canvas);
    this.grab = document.createElement("canvas").getContext("2d", { alpha: false });
    const gl = (this.gl = this.canvas.getContext("webgl2", { alpha: false, antialias: false, depth: false }));
    this.ok = !!gl && !!gl.getExtension("EXT_color_buffer_float");
    if (!this.ok) return;
    this.encode = this.program(ENCODE);
    this.decode = this.program(DECODE);
    gl.useProgram(this.encode);
    gl.uniform1fv(gl.getUniformLocation(this.encode, "lumaSteps"), steps(LUMA));
    gl.uniform1fv(gl.getUniformLocation(this.encode, "chromaSteps"), steps(CHROMA));
    gl.uniform1i(gl.getUniformLocation(this.encode, "frame"), 0);
    gl.uniform1i(gl.getUniformLocation(this.encode, "shown"), 1);
    this.keyframe = gl.getUniformLocation(this.encode, "keyframe");
    gl.useProgram(this.decode);
    gl.uniform1i(gl.getUniformLocation(this.decode, "coefficients"), 0);
    gl.uniform1i(gl.getUniformLocation(this.decode, "shown"), 1);
    this.size = [0, 0];
    this.at = -Infinity;
    this.count = 0;
  }

  program(fragment) {
    const gl = this.gl;
    const p = gl.createProgram();
    for (const [type, src] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, fragment]]) {
      const s = gl.createShader(type);
      gl.shaderSource(s, src);
      gl.compileShader(s);
      gl.attachShader(p, s);
    }
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(`codec: ${gl.getProgramInfoLog(p)}`);
    return p;
  }

  target(format, type, internal) {
    const gl = this.gl;
    const texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texStorage2D(gl.TEXTURE_2D, 1, internal, ...this.size);
    const fb = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
    return { texture, fb };
  }

  // Sized to the screen's shape, in whole blocks; a new size starts on a keyframe.
  fit() {
    const [under] = this.sources;
    const w = under.clientWidth, h = under.clientHeight;
    if (!w || !h) return false;
    const size = [Math.max(8, Math.round((LINES * w) / h / 8) * 8), LINES];
    Object.assign(this.canvas.style, { width: `${w}px`, height: `${h}px` });
    if (size[0] === this.size[0]) return true;
    const gl = this.gl;
    for (const t of [this.frame, this.coefficients, ...(this.shown ?? [])]) if (t) { gl.deleteTexture(t.texture); gl.deleteFramebuffer(t.fb); }
    this.size = size;
    [this.canvas.width, this.canvas.height] = size;
    [this.grab.canvas.width, this.grab.canvas.height] = size;
    this.frame = this.target(gl.RGBA, gl.UNSIGNED_BYTE, gl.RGBA8);
    this.coefficients = this.target(gl.RGBA, gl.HALF_FLOAT, gl.RGBA16F);
    this.shown = [this.target(gl.RGBA, gl.UNSIGNED_BYTE, gl.RGBA8), this.target(gl.RGBA, gl.UNSIGNED_BYTE, gl.RGBA8)];
    this.reset();
    return true;
  }

  reset() {
    this.at = -Infinity;
    this.count = 0;
  }

  /** Shows the codec's picture or the game's own. */
  show(on) {
    on &&= this.ok;
    if (this.on === on) return;
    this.on = on;
    this.canvas.parentElement?.classList.toggle("coded", on);
    if (on) this.reset();
  }

  /** Codes a new picture if one is due: called once the game has drawn its frame, while its canvases still hold it. */
  tick(now) {
    if (!this.on || now - this.at < 1000 / FPS - 1 || !this.fit()) return;
    this.at = now;
    const gl = this.gl;
    const [w, h] = this.size;
    this.grab.imageSmoothingQuality = "medium";
    for (const c of this.sources) this.grab.drawImage(c, 0, 0, w, h);
    gl.viewport(0, 0, w, h);
    gl.bindTexture(gl.TEXTURE_2D, this.frame.texture);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, this.grab.canvas);
    const [last, next] = this.count % 2 ? this.shown : [this.shown[1], this.shown[0]];
    gl.useProgram(this.encode);
    gl.uniform1i(this.keyframe, this.count++ % KEYFRAME_EVERY === 0);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.frame.texture);
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, last.texture);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.coefficients.fb);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.useProgram(this.decode);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.coefficients.texture);
    gl.bindFramebuffer(gl.FRAMEBUFFER, next.fb);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, next.fb);
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, null);
    gl.blitFramebuffer(0, 0, w, h, 0, 0, w, h, gl.COLOR_BUFFER_BIT, gl.NEAREST);
    gl.activeTexture(gl.TEXTURE0);
  }
}
