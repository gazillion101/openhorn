// OpenHorn in the audio thread: the WebAssembly engine renders every block; the page sends it MIDI bytes and settings.
class OpenHorn extends AudioWorkletProcessor {
  constructor(options) {
    super();
    const o = options.processorOptions;
    this.x = new WebAssembly.Instance(new WebAssembly.Module(o.wasm), {}).exports;
    const put = (bytes) => { const p = this.x.oh_alloc(bytes.length); new Uint8Array(this.x.memory.buffer, p, bytes.length).set(bytes); return p; };
    // one instrument per horn: the alto, then the soprano, the tenor and the baritone on their own bores; only the chosen one is computed
    this.ds = o.models.map((model) => {
      const m = put(model), c = put(o.chain);
      const d = this.x.oh_new(m, model.length, c, o.chain.length);
      this.x.oh_free(m, model.length); this.x.oh_free(c, o.chain.length);
      return d;
    });
    this.d = this.ds[0];
    this.busy = 0; this.blocks = 0;
    this.port.onmessage = (e) => {
      if (!this.d) return;
      if (e.data.midi) this.x.oh_midi(this.d, e.data.midi[0], e.data.midi[1], e.data.midi[2]);
      if (e.data.set) {
        const d = this.ds[e.data.set.size === 7 ? 1 : e.data.set.size === -5 ? 2 : e.data.set.size === -12 ? 3 : 0] || this.ds[0];
        if (d !== this.d) { this.x.oh_midi(this.d, 0xB0, 2, 0); this.d = d; }      // the horn left behind stops blowing
      }
      if (e.data.set) this.x.oh_set(this.d, e.data.set.transpose, e.data.set.size, e.data.set.volume, e.data.set.bare ? 1 : 0);
      if (e.data.ping) this.port.postMessage({ pong: e.data.ping });      // lets a test know earlier messages have been taken
    };
    this.port.postMessage({ ready: !!this.d });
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
