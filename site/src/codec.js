// Scuffed mode's picture for a game (scuffed.js): the game as a starved video stream would show it. Every frame the game
// draws is taken at a few hundred lines, cut into 8×8 blocks and coded the way a JPEG is at a very low quality (a real
// DCT, the standard tables, colour cut harder than brightness), decoded, and shown blurred back up to size, all before
// that frame is presented: what is steered is never older than in the plain game. What smears is only what has gone:
// where a colour was a moment ago, some of it stays behind and dies away, block by block. The game's own canvases go on
// being drawn underneath, unseen.
const LINES = 240;
const LEFT = 0.35; // how much of a colour that has gone is left behind at first
const SMEAR_MS = [30, 130]; // how fast that dies away, from the quickest block to the slowest
const SMEARED_MS = 450; // when all of it has
const SMEAR_EVERY_MS = 30; // how often it is drawn on when the game has nothing new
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
// Each way, the transform is run along the rows and then along the columns, 8 texels a step where both at once take 64.
const COMMON = `#version 300 es
precision highp float;
precision highp int;
uniform sampler2D source;
float cosine(int x, int k) { return cos(float((2 * x + 1) * k) * 3.14159265 / 16.0); }
float weight(int k) { return k == 0 ? 0.35355339 : 0.5; }
vec3 inverse1d(ivec2 p, ivec2 axis) {
  int k = (p.x * axis.x + p.y * axis.y) % 8;
  vec3 f = vec3(0.0);
  for (int u = 0; u < 8; u++) f += weight(u) * cosine(k, u) * texelFetch(source, p + axis * (u - k), 0).rgb;
  return f;
}`;

// Rows of the picture to rows of coefficients.
const ENCODE_ROWS = `${COMMON}
out vec4 coefficient;
vec3 ycbcr(vec3 c) {
  return vec3(dot(c, vec3(0.299, 0.587, 0.114)) - 0.5, dot(c, vec3(-0.168736, -0.331264, 0.5)), dot(c, vec3(0.5, -0.418688, -0.081312)));
}
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  int k = p.x % 8;
  vec3 sum = vec3(0.0);
  for (int x = 0; x < 8; x++) sum += cosine(x, k) * ycbcr(texelFetch(source, ivec2(p.x - k + x, p.y), 0).rgb);
  coefficient = vec4(sum * weight(k), 1.0);
}`;

// Then the columns: one texel a coefficient of its block, quantised.
const ENCODE_COLUMNS = `${COMMON}
uniform float lumaSteps[64], chromaSteps[64];
out vec4 coefficient;
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy), k = p % 8;
  vec3 sum = vec3(0.0);
  for (int y = 0; y < 8; y++) sum += cosine(y, k.y) * texelFetch(source, ivec2(p.x, p.y - k.y + y), 0).rgb;
  int i = k.y * 8 + k.x;
  vec3 step = vec3(lumaSteps[i], chromaSteps[i], chromaSteps[i]);
  coefficient = vec4(round(sum * weight(k.y) / step) * step, 1.0);
}`;

const DECODE_COLUMNS = `${COMMON}
out vec4 coefficient;
void main() { coefficient = vec4(inverse1d(ivec2(gl_FragCoord.xy), ivec2(0, 1)), 1.0); }`;

// Back to pixels, over what is left of the last picture where that was the more colourful: a piece that has come is
// shown whole at once, and one that has gone fades. Alpha is 0 on a pixel that is fading, which has had its first cut.
const DECODE_ROWS = `${COMMON}
uniform sampler2D shown;
uniform float since;
out vec4 color;
float colourful(vec3 c) { return max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b)); }
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  vec3 f = inverse1d(p, ivec2(1, 0)) + vec3(0.5, 0.0, 0.0);
  vec3 now = clamp(vec3(f.x + 1.402 * f.z, f.x - 0.344136 * f.y - 0.714136 * f.z, f.x + 1.772 * f.y), 0.0, 1.0);
  vec4 last = texelFetch(shown, p, 0);
  color = vec4(now, 1.0);
  if (since < ${SMEARED_MS.toFixed(1)} && colourful(last.rgb) > colourful(now) + 0.06) {
    float slow = fract(sin(dot(vec2(p / 8), vec2(12.9898, 78.233))) * 43758.5453);
    float left = last.a > 0.5 ? ${LEFT} : exp(-since / mix(${SMEAR_MS[0].toFixed(1)}, ${SMEAR_MS[1].toFixed(1)}, slow));
    color = vec4(mix(now, last.rgb, left), 0.0);
  }
}`;

export class Codec {
  /** Codes what `under` shows, and `over` when there is anything on it: the game's two canvases. */
  constructor(under, over) {
    this.under = under;
    this.canvas = document.createElement("canvas");
    this.canvas.className = "codec";
    this.canvas.setAttribute("aria-hidden", "true");
    over.after(this.canvas);
    this.grab = document.createElement("canvas").getContext("2d", { alpha: false });
    const gl = (this.gl = this.canvas.getContext("webgl2", { alpha: false, antialias: false, depth: false }));
    this.ok = !!gl && !!gl.getExtension("EXT_color_buffer_float");
    if (!this.ok) return;
    this.encode = [ENCODE_ROWS, ENCODE_COLUMNS, DECODE_COLUMNS].map((f) => this.program(f));
    this.decode = this.program(DECODE_ROWS);
    gl.useProgram(this.encode[1]);
    gl.uniform1fv(gl.getUniformLocation(this.encode[1], "lumaSteps"), steps(LUMA));
    gl.uniform1fv(gl.getUniformLocation(this.encode[1], "chromaSteps"), steps(CHROMA));
    gl.useProgram(this.decode);
    gl.uniform1i(gl.getUniformLocation(this.decode, "shown"), 1);
    this.since = gl.getUniformLocation(this.decode, "since");
    this.size = [0, 0];
    this.css = [0, 0];
    this.reset();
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

  target(internal) {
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

  // Sized to the screen's shape, in whole blocks; a new size starts with nothing to smear.
  fit() {
    const w = this.under.clientWidth, h = this.under.clientHeight;
    if (!w || !h) return false;
    if (w === this.css[0] && h === this.css[1]) return true;
    this.css = [w, h];
    Object.assign(this.canvas.style, { width: `${w}px`, height: `${h}px` });
    const size = [Math.max(8, Math.round((LINES * w) / h / 8) * 8), LINES];
    if (size[0] === this.size[0]) return true;
    const gl = this.gl;
    for (const t of [this.frame, ...(this.coefficients ?? []), ...(this.shown ?? [])]) if (t) { gl.deleteTexture(t.texture); gl.deleteFramebuffer(t.fb); }
    this.size = size;
    [this.canvas.width, this.canvas.height] = size;
    [this.grab.canvas.width, this.grab.canvas.height] = size;
    this.grab.imageSmoothingQuality = "medium";
    this.frame = this.target(gl.RGBA8);
    this.coefficients = [this.target(gl.RGBA16F), this.target(gl.RGBA16F)];
    this.shown = [this.target(gl.RGBA8), this.target(gl.RGBA8)];
    this.reset();
    return true;
  }

  /** Forgets the last picture, so none of it smears into the next. */
  reset() {
    this.at = this.stirredAt = -Infinity;
    this.smearing = false;
  }

  /** Shows the codec's picture or the game's own. */
  show(on) {
    on &&= this.ok;
    if (this.on === on) return;
    this.on = on;
    this.canvas.parentElement?.classList.toggle("coded", on);
    if (on) this.reset();
  }

  /**
   * Codes the frame the game has just drawn, while its canvases still hold it: `drew` says whether it did draw, `stirred`
   * whether anything moved, which leaves a smear, and `over` is the second canvas if anything is on it. Between the
   * game's frames only the smear is drawn on, until it has died away; then nothing is.
   */
  tick(now, drew, stirred, over) {
    if (!this.on || !(drew || (this.smearing && now - this.at > SMEAR_EVERY_MS)) || !this.fit()) return;
    const gl = this.gl;
    const [w, h] = this.size;
    gl.viewport(0, 0, w, h);
    gl.activeTexture(gl.TEXTURE0);
    if (drew) {
      this.grab.drawImage(this.under, 0, 0, w, h);
      if (over) this.grab.drawImage(over, 0, 0, w, h);
      gl.bindTexture(gl.TEXTURE_2D, this.frame.texture);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, this.grab.canvas);
      const [a, b] = this.coefficients;
      [[this.frame, a], [a, b], [b, a]].forEach(([from, to], i) => this.pass(this.encode[i], from, to));
    }
    if (stirred) this.stirredAt = now;
    this.smearing = now - this.stirredAt < SMEARED_MS;
    const [last, next] = this.shown;
    this.shown.reverse();
    gl.useProgram(this.decode);
    gl.uniform1f(this.since, this.smearing ? Math.min(now - this.at, SMEARED_MS) : SMEARED_MS);
    this.at = now;
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, last.texture);
    gl.activeTexture(gl.TEXTURE0);
    this.pass(this.decode, this.coefficients[0], next);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, next.fb);
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, null);
    gl.blitFramebuffer(0, 0, w, h, 0, 0, w, h, gl.COLOR_BUFFER_BIT, gl.NEAREST);
  }

  pass(program, from, to) {
    const gl = this.gl;
    gl.useProgram(program);
    gl.bindTexture(gl.TEXTURE_2D, from.texture);
    gl.bindFramebuffer(gl.FRAMEBUFFER, to.fb);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }
}
