// OpenHorn in the audio thread: the WebAssembly engine renders every block; the page sends it MIDI bytes and settings.
class OpenHorn extends AudioWorkletProcessor {
  constructor(options) {
    super();
    const o = options.processorOptions;
    this.x = new WebAssembly.Instance(new WebAssembly.Module(o.wasm), {}).exports;
    this.d = 0;
    this.busy = 0; this.blocks = 0;
    this.port.onmessage = (e) => {
      // one instrument at a time: a new one replaces the old, which is freed
      if (e.data.load) {
        const d = this.make(e.data.load.model, e.data.load.chain);
        if (d) { if (this.d) this.x.oh_drop(this.d); this.d = d; }
        this.port.postMessage({ ready: !!d, id: e.data.load.id });
      }
      if (!this.d) return;
      if (e.data.midi) this.x.oh_midi(this.d, e.data.midi[0], e.data.midi[1], e.data.midi[2]);
      if (e.data.set) this.x.oh_set(this.d, e.data.set.transpose, e.data.set.size, e.data.set.volume, e.data.set.bare ? 1 : 0);
      if (e.data.ping) this.port.postMessage({ pong: e.data.ping });      // lets a test know earlier messages have been taken
    };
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
