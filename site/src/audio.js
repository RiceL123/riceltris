import { whenIdle } from "./idle.js";
import { files } from "./store.js";
import { scuffed } from "./scuffed.js";

// Every built-in sound with the variants a game uses, most likely first.
const ONE = [0];
const upTo = (n) => Array.from({ length: n }, (_, i) => i + 1);
const CUES = [
  ["menu", ONE], ["countdown", ONE], ["go", ONE], ["move", ONE], ["rotate", ONE], ["hard_drop", ONE], ["soft_drop", ONE], ["lock", ONE],
  ["hold", ONE], ["rotate_spin", ONE], ["line_clear", upTo(4)], ["spin", ONE], ["back_to_back", ONE], ["combo", upTo(16)],
  ["garbage", upTo(8)], ["all_clear", ONE], ["danger", ONE], ["top_out", ONE], ["win", ONE],
];

// Scuffed sound (scuffed.js): a sound as a crusty low-bitrate rip has it. Driven into clipping; the bass thinned and the
// mids honked up; kept to fewer samples, each held until the next, so the highs fold back down as the metallic ring
// of a cheap codec; cut to a few dozen levels; its top cut off by a filter that rings at the edge; and squashed flat
// by a fast compressor, back to the loudness it came in at. Made once a sound and kept, like the clean one.
const HELD_HZ = 8000;
const LEVELS = 2 ** 6;

// A second-order filter (the Audio EQ Cookbook's), run over `x` in place.
function filter(x, rate, type, hz, q, db = 0) {
  const w = (2 * Math.PI * hz) / rate, cos = Math.cos(w), alpha = Math.sin(w) / (2 * q), a = 10 ** (db / 40);
  const [b0, b1, b2, a0, a1, a2] = {
    lowpass: [(1 - cos) / 2, 1 - cos, (1 - cos) / 2, 1 + alpha, -2 * cos, 1 - alpha],
    highpass: [(1 + cos) / 2, -(1 + cos), (1 + cos) / 2, 1 + alpha, -2 * cos, 1 - alpha],
    peaking: [1 + alpha * a, -2 * cos, 1 - alpha * a, 1 + alpha / a, -2 * cos, 1 - alpha / a],
  }[type];
  let x1 = 0, x2 = 0, y1 = 0, y2 = 0;
  for (let i = 0; i < x.length; i++) {
    const y = (b0 * x[i] + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2) / a0;
    x2 = x1; x1 = x[i]; y2 = y1; y1 = y;
    x[i] = y;
  }
}

// A compressor with a fast attack and release: everything over the threshold is pulled most of the way down to it.
function squash(x, rate, thresholdDb = -30, ratio = 8) {
  const attack = 1 - Math.exp(-1 / (0.002 * rate)), release = 1 - Math.exp(-1 / (0.08 * rate));
  const threshold = 10 ** (thresholdDb / 20);
  let env = 0;
  for (let i = 0; i < x.length; i++) {
    const level = Math.abs(x[i]);
    env += (level > env ? attack : release) * (level - env);
    if (env > threshold) x[i] *= (threshold * (env / threshold) ** (1 / ratio)) / env;
  }
}

function crush(src, { drive = 2.5, low = 350, honk = 6, top = 2800 } = {}) {
  const rate = src.sampleRate;
  const hold = Math.max(1, Math.round(rate / HELD_HZ));
  const out = new AudioBuffer({ length: src.length, numberOfChannels: src.numberOfChannels, sampleRate: rate });
  for (let ch = 0; ch < src.numberOfChannels; ch++) {
    const x = src.getChannelData(ch);
    const y = out.getChannelData(ch);
    let peak = 0, held = 0;
    for (let i = 0; i < x.length; i++) {
      peak = Math.max(peak, Math.abs(x[i]));
      y[i] = Math.tanh(x[i] * drive);
    }
    filter(y, rate, "highpass", low, 0.707);
    if (honk) filter(y, rate, "peaking", 1600, 1.2, honk);
    for (let i = 0; i < y.length; i++) {
      if (i % hold === 0) held = Math.round(y[i] * LEVELS) / LEVELS;
      y[i] = held;
    }
    filter(y, rate, "lowpass", top, 4);
    squash(y, rate);
    let after = 0;
    for (let i = 0; i < y.length; i++) after = Math.max(after, Math.abs(y[i]));
    const gain = after ? Math.min(0.95, peak) / after : 0;
    for (let i = 0; i < y.length; i++) y[i] = Math.max(-1, Math.min(1, y[i] * gain));
  }
  return out;
}

// An explosion, made rather than recorded: a thump falling from about 120 Hz, a rumble of noise whose top closes
// as it dies, and a crack at the start. `size` runs from 0 (a hard drop) to 4 (four lines), each bigger and longer.
function boom(rate, size) {
  const n = Math.round(rate * (0.32 + size * 0.2));
  const buf = new AudioBuffer({ length: n, sampleRate: rate });
  const y = buf.getChannelData(0);
  let seed = 0x9e3779b9 + size;
  const noise = () => ((seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 2 ** 31) - 1;
  let phase = 0, rumble = 0, peak = 0;
  for (let i = 0; i < n; i++) {
    const t = i / rate;
    phase += (2 * Math.PI * (38 + 85 * Math.exp(-t / 0.06))) / rate;
    const thump = Math.sin(phase) * Math.exp(-t / (0.1 + size * 0.05));
    rumble += (1 - Math.exp((-2 * Math.PI * (180 + 5200 * Math.exp(-t / 0.05))) / rate)) * (noise() - rumble);
    y[i] = thump + rumble * 2.2 * Math.exp(-t / (0.07 + size * 0.05)) + noise() * 0.7 * Math.exp(-t / 0.01);
    peak = Math.max(peak, Math.abs(y[i]));
  }
  const gain = (0.55 + size * 0.1) / peak;
  for (let i = 0; i < n; i++) y[i] *= gain;
  // Through the same crusher, but with its bass left in: an explosion is mostly thump.
  return crush(buf, { drive: 4, low: 30, honk: 0, top: 3200 });
}

const BOOMS = { hard_drop: () => 0, line_clear: (v) => Math.min(4, Math.max(1, v)) };

export class Audio {
  constructor(wasm, settings) {
    this.wasm = wasm;
    this.settings = settings;
    this.ctx = null;
    this.gain = null;
    this.cache = new Map();
    this.pack = new Map();
    this.dropWarm = null;
  }

  open() {
    if (this.ctx) return;
    this.ctx = new AudioContext({ latencyHint: "interactive" });
    this.gain = this.ctx.createGain();
    this.gain.connect(this.ctx.destination);
    this.setVolume(this.settings.volume);
  }

  unlock() {
    this.open();
    if (this.ctx.state === "suspended") this.ctx.resume();
  }

  /** Opens the output and makes every sound while the page is idle, so none of it lands in the middle of a game. */
  warm() {
    this.dropWarm?.();
    this.dropWarm = whenIdle([() => this.open(), ...CUES.flatMap(([cue, variants]) => variants.map((v) => () => this.buffer(cue, v)))]);
  }

  setVolume(v) {
    if (this.gain) this.gain.gain.value = (v / 100) ** 2;
  }

  setVoice() {
    this.cache.clear();
    this.warm();
  }

  async loadPack(name) {
    this.pack.clear();
    this.cache.clear();
    if (!name) return 0;
    const stored = await files.get("sounds", name);
    if (!stored) return 0;
    this.unlock();
    for (const [file, bytes] of Object.entries(stored)) {
      const stem = file.replace(/\.[^.]+$/, "");
      const cue = JSON.parse(this.wasm.sound_file_cue(stem));
      if (!cue) continue;
      try {
        const buf = await this.ctx.decodeAudioData(bytes.slice(0));
        this.pack.set(`${cue.cue}:${cue.variant ?? "*"}`, buf);
      } catch (e) {
        console.warn(`sound pack: can't decode ${file}`, e);
      }
    }
    return this.pack.size;
  }

  buffer(cue, variant) {
    return scuffed.on ? this.scuffed(cue, variant) : this.clean(cue, variant);
  }

  clean(cue, variant) {
    const key = `${cue}:${variant}`;
    let buf = this.cache.get(key);
    if (buf) return buf;
    buf = this.pack.get(key) ?? this.pack.get(`${cue}:*`);
    for (let v = variant - 1; !buf && v >= 0; v--) buf = this.pack.get(`${cue}:${v}`);
    if (!buf) {
      const pcm = this.wasm.sound_pcm(this.settings.voice, cue, variant);
      buf = new AudioBuffer({ length: Math.max(1, pcm.length), sampleRate: this.wasm.sample_rate() });
      buf.copyToChannel(pcm, 0);
    }
    this.cache.set(key, buf);
    return buf;
  }

  scuffed(cue, variant) {
    const key = `scuffed:${cue}:${variant}`;
    let buf = this.cache.get(key);
    if (buf) return buf;
    const size = BOOMS[cue]?.(variant);
    buf = size === undefined ? crush(this.clean(cue, variant)) : boom(this.wasm.sample_rate(), size);
    this.cache.set(key, buf);
    return buf;
  }

  play(cue, variant = 0) {
    if (!this.ctx || this.settings.volume <= 0) return;
    const src = this.ctx.createBufferSource();
    src.buffer = this.buffer(cue, variant);
    src.connect(this.gain);
    src.start();
  }
}
