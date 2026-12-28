// OpenHorn in the audio thread: the WebAssembly engine renders every block; the page sends it MIDI bytes and settings.
class OpenHorn extends AudioWorkletProcessor {
  constructor(options) {
    super();
    const o = options.processorOptions;
    this.x = new WebAssembly.Instance(new WebAssembly.Module(o.wasm), {}).exports;
    this.d = 0;
    this.busy = 0; this.blocks = 0;
    // the player for keys (see the page for what it does); times in seconds of the audio clock
    this.p = { on: false, rel: 0, t0: 0, tn: -9, vel: 1, hard: 0.7, acc: 1, lvl: 0, relFrom: 0, relCents: 0, cents: 0, last: -1, lastBend: 0,
      key: null, mean: 60, contour: 0, bump: 0, scoop: 0, rate: 5.4, vj: 1, vh: 1, ph1: 0, ph2: 0, manual: 0, breath: 92, vib: 1, st: null };
    this.tr = [];
    this.port.onmessage = (e) => {
      // one instrument at a time: a new one replaces the old, which is freed
      if (e.data.load) {
        const d = this.make(e.data.load.model, e.data.load.chain);
        // warm up: half a second rendered in silence, so the browser has compiled the engine for speed before the first note
        if (d && !this.warm) { for (let i = 0; i < 188; i++) this.x.oh_render(d, 128); this.warm = true; }
        if (d) { if (this.d) this.x.oh_drop(this.d); this.d = d; Object.assign(this.p, { on: false, rel: 0, lvl: 0, last: -1, lastBend: 0, key: null }); }   // a new instrument starts silent
        this.port.postMessage({ ready: !!d, id: e.data.load.id });
      }
      if (!this.d) return;
      if (e.data.midi && e.data.midi[0] >> 4 === 9 && this.p.on) this.play({ silence: true });   // a wind controller takes over
      if (e.data.midi) this.x.oh_midi(this.d, e.data.midi[0], e.data.midi[1], e.data.midi[2]);
      if (e.data.set) this.x.oh_set(this.d, e.data.set.transpose, e.data.set.size, e.data.set.volume, e.data.set.bare ? 1 : 0);
      if (e.data.play) this.play(e.data.play);
      if (e.data.ping) this.port.postMessage({ pong: e.data.ping });      // lets a test know earlier messages have been taken
    };
  }
  play(m) {
    const p = this.p, now = currentTime, rnd = (a, b) => a + (b - a) * Math.random();
    if (m.style) p.st = m.style;
    if (m.breath !== undefined) p.breath = m.breath;
    if (m.vib !== undefined) p.vib = m.vib;
    if (m.manual !== undefined) p.manual = m.manual;
    if (m.swell !== undefined) p.swell = m.swell;                  // pressing into a key: the breath rises towards full
    if (m.silence) { if (p.on && this.d) { this.x.oh_midi(this.d, 0xB0, 2, 0); this.x.oh_midi(this.d, 0xE0, 0, 64); } Object.assign(p, { on: false, rel: 0, lvl: 0, last: -1, lastBend: 0, key: null, manual: 0, swell: 0 }); }
    if (m.off && p.on && !p.rel) Object.assign(p, { rel: now, relFrom: p.lvl, relCents: p.cents });
    if (m.on !== undefined && p.st && this.d) {
      const st = p.st, k = m.on, fresh = !p.on || p.rel > 0;
      const quick = now - p.tn < 0.18, phrase = !p.on && now - p.tn > 0.6, step = p.key === null ? 0 : k - p.key;
      p.mean = phrase ? k : 0.75 * p.mean + 0.25 * k;
      p.contour = Math.max(-0.15, Math.min(0.18, (k - p.mean) * 0.025));
      const v01 = Math.max(0, Math.min(1, m.vel));
      if (fresh) Object.assign(p, { on: true, rel: 0, t0: now, vel: 0.6 + 0.55 * v01, hard: v01,
        acc: quick ? 0.4 : (phrase ? 1.2 : 1) * rnd(0.85, 1.15), ph1: rnd(0, 6.3), ph2: rnd(0, 6.3) });
      p.scoop = fresh ? st.scoop * (quick ? 0.3 : 1) * (step > 2 ? 1.3 : 1) * rnd(0.6, 1.4) : (step >= 3 ? st.leap * rnd(0.6, 1.2) : 0);
      p.bump = !fresh && step > 4 ? 0.06 : 0;
      Object.assign(p, { key: k, tn: now, rate: st.rate * rnd(0.95, 1.05), vj: rnd(0.8, 1.2), vh: rnd(0.97, 1.03) });
      this.x.oh_midi(this.d, 0x90, k, 100);
    }
  }
  tick() {
    const p = this.p, st = p.st; if (!p.on || !st || !this.d) return;
    const now = currentTime, t = now - p.t0, tn = now - p.tn;
    let v, cents;
    if (p.rel) {
      const r = (now - p.rel) * 1000;
      v = p.relFrom * Math.exp(-r / st.taper);
      cents = p.relCents - st.fall * Math.min(1, r / (2.5 * st.taper));
      if (v < 1.5) { this.play({ silence: true }); return; }
    } else {
      const A = st.tongue / 1000 / (0.6 + 0.8 * p.hard), acc = st.accent * p.acc * (0.5 + p.hard);      // a harder stroke: a quicker, stronger tongue
      const env = t < A ? (1 + acc) * Math.pow(t / A, 0.6) : 1 + acc * Math.exp(-(t - A) / 0.12);
      const fade = -st.fade * (1 - Math.exp(-tn / 1.8));                                              // a held note dies away slowly
      const wander = 0.02 * Math.sin(1.4 * t + p.ph1) + 0.012 * Math.sin(3.9 * t + p.ph2);
      const empty = Math.max(0.88, 1 - 0.008 * t);
      const vd = p.vib * p.vj * Math.min(1, Math.max(0, (tn - st.delay) / st.ramp));
      const vib = Math.sin(2 * Math.PI * p.rate * tn);
      v = p.breath * p.vel * p.vh * env * (1 + p.contour + p.bump * Math.exp(-tn / 0.12) + fade + wander) * empty * (1 + st.bv * vd * vib);
      v += Math.max(0, 127 - v) * (p.swell || 0);
      const sc = Math.min(1, tn * 1000 / st.scoopMs);
      cents = -p.scoop * (1 - sc) * (1 - sc) + st.pv * vd * vib + 2 * Math.sin(0.9 * t + p.ph2);
    }
    p.cents = cents;
    v = Math.max(1, Math.min(127, Math.round(v)));
    p.lvl = v;
    if (v !== p.last) { p.last = v; this.x.oh_midi(this.d, 0xB0, 2, v); }
    const u = Math.max(-8192, Math.min(8191, Math.round(cents * 8191 / 200 + p.manual)));
    if (u !== p.lastBend) { p.lastBend = u; this.x.oh_midi(this.d, 0xE0, (u + 8192) & 127, (u + 8192) >> 7); }
  }
  put(bytes) { const p = this.x.oh_alloc(bytes.length); new Uint8Array(this.x.memory.buffer, p, bytes.length).set(bytes); return p; }
  make(model, chain) {
    const m = this.put(model), c = chain.length ? this.put(chain) : 0;
    const d = this.x.oh_new(m, model.length, c, chain.length);
    this.x.oh_free(m, model.length); if (c) this.x.oh_free(c, chain.length);
    return d;
  }
  process(_inputs, outputs) {
    const out = outputs[0], n = out[0].length;
    if (!this.d) return true;
    this.tick();
    if (this.blocks % 4 === 0) { this.tr.push(this.p.on ? this.p.lvl : 0); if (this.tr.length >= 6) { if (this.p.on || this.tr.some((v) => v)) this.port.postMessage({ trace: this.tr }); this.tr = []; } }
    const t0 = Date.now();
    const p = this.x.oh_render(this.d, n);
    const s = new Float32Array(this.x.memory.buffer, p, 2 * n);
    const l = out[0], r = out[1] || out[0];
    for (let i = 0; i < n; i++) { l[i] = s[2 * i]; r[i] = s[2 * i + 1]; }
    this.busy += Date.now() - t0;
    if (++this.blocks === 375) {                 // once a second at 48 kHz: share of real time spent computing
      this.port.postMessage({ load: this.busy / 1000 });
      this.busy = 0; this.blocks = 0;
    }
    return true;
  }
}
registerProcessor("openhorn", OpenHorn);
