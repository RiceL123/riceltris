import { files } from "./store.js";

export class Audio {
  constructor(wasm, settings) {
    this.wasm = wasm;
    this.settings = settings;
    this.ctx = null;
    this.gain = null;
    this.cache = new Map();
    this.pack = new Map();
  }

  unlock() {
    if (!this.ctx) {
      this.ctx = new AudioContext({ latencyHint: "interactive" });
      this.gain = this.ctx.createGain();
      this.gain.connect(this.ctx.destination);
      this.setVolume(this.settings.volume);
    }
    if (this.ctx.state === "suspended") this.ctx.resume();
  }

  setVolume(v) {
    if (this.gain) this.gain.gain.value = (v / 100) ** 2;
  }

  setVoice() {
    this.cache.clear();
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
    const key = `${cue}:${variant}`;
    let buf = this.cache.get(key);
    if (buf) return buf;
    buf = this.pack.get(key) ?? this.pack.get(`${cue}:*`);
    for (let v = variant - 1; !buf && v >= 0; v--) buf = this.pack.get(`${cue}:${v}`);
    if (!buf) {
      const pcm = this.wasm.sound_pcm(this.settings.voice, cue, variant);
      buf = this.ctx.createBuffer(1, Math.max(1, pcm.length), this.wasm.sample_rate());
      buf.copyToChannel(pcm, 0);
    }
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
