const show = (s) => Math.floor(s / 60) + ":" + String(Math.floor(s % 60)).padStart(2, "0");
const VECTORS = Uint8Array.of(0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0, 10, 10, 1, 8, 0, 65, 0, 253, 15, 253, 98, 11);
const compiled = async (bytes) => {
  if (!WebAssembly.validate(VECTORS)) throw new Error("this browser is too old for it. It needs Safari 16.4, Chrome 91, Edge 91, Firefox 89 or newer");
  return WebAssembly.compile(bytes);
};
const engines = new Map();
const engineAt = (url) => {
  if (!engines.has(url)) {
    const got = fetch(url).then((r) => (r.ok ? r.arrayBuffer() : Promise.reject(new Error(url + " is missing")))).then(compiled);
    got.catch(() => engines.delete(url));
    engines.set(url, got);
  }
  return engines.get(url);
};

const host = (memory) => {
  let box = null, make = null, last = new Uint8Array(0), said = "";
  const text = (p, n) => new TextDecoder().decode(new Uint8Array(memory().buffer, p, n));
  const give = (v, bad) => { last = new TextEncoder().encode(String(v)); return bad ? -last.length - 1 : last.length; };
  let inner = null;
  const within = (code) => {
    try {
      inner = (inner || box.eval)(`(function () {${code}\n;return (c) => eval(c); })()`);
      return null;
    } catch (e) { return (e && e.message) || String(e); }
  };
  const known = (name) => (typeof box[name] === "function" ? box[name] : inner && /^[\w$]+$/.test(name) && inner(`typeof ${name} === "function" ? ${name} : null`));
  const run = (code) => {
    if (inner || /\bvar\s+(top|location|document|window)\b/.test(code)) return within(code);
    let err = null;
    box.onerror = (m) => { err = String(m).replace(/^Uncaught /, ""); return true; };
    const s = make("script");
    s.textContent = code;
    box.document.head.appendChild(s);
    s.remove();
    return err && /\b(top|location|document|window)\b/.test(err) && /declar|shadows/.test(err) ? within(code) : err;
  };
  let frame = null;
  return { pf: {
    js_start: (p, n) => { if (frame) frame.remove(); inner = null; frame = document.createElement("iframe"); frame.style.display = "none"; document.body.appendChild(frame); box = frame.contentWindow; make = box.document.createElement.bind(box.document); box.emit = (v) => { said += String(v); }; return run(text(p, n)) ? -1 : 0; },
    js_eval: (p, n) => { said = ""; const err = run(text(p, n)); return err ? give(err, true) : give(said); },
    js_has: (p, n) => (known(text(p, n)) ? 1 : 0),
    js_call: (p, n, t, k) => { try { const v = known(text(p, n))(t, k); if (v == null) return 0; return typeof v === "string" ? give(v) : give("must return the shapes as a string", true); } catch (e) { return give((e && e.message) || e, true); } },
    js_read: (p) => { new Uint8Array(memory().buffer, p, last.length).set(last); },
  } };
};

const planes = (v) => {
  const s = atob(v), out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
};

const fromColours = (px, w, h) => {
  const cw = Math.ceil(w / 2), ch = Math.ceil(h / 2), data = new Uint8Array(w * h + 2 * cw * ch);
  const u = w * h, v = u + cw * ch;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const i = (y * w + x) * 4;
    data[y * w + x] = 16.5 + 0.18259 * px[i] + 0.61423 * px[i + 1] + 0.06201 * px[i + 2];
  }
  for (let y = 0; y < ch; y++) for (let x = 0; x < cw; x++) {
    let r = 0, g = 0, b = 0;
    for (const [a, c] of [[0, 0], [1, 0], [0, 1], [1, 1]]) {
      const i = (Math.min(y * 2 + c, h - 1) * w + Math.min(x * 2 + a, w - 1)) * 4;
      r += px[i] / 4; g += px[i + 1] / 4; b += px[i + 2] / 4;
    }
    data[u + y * cw + x] = 128.5 - 0.10064 * r - 0.33857 * g + 0.43922 * b;
    data[v + y * cw + x] = 128.5 + 0.43922 * r - 0.39894 * g - 0.04027 * b;
  }
  return { data, plan: { size: [w, h], light: [0, w], blue: [u, cw], red: [v, cw], step: 1, full: false } };
};

const copied = async (f) => {
  const w = f.visibleRect ? f.visibleRect.width : f.codedWidth, h = f.visibleRect ? f.visibleRect.height : f.codedHeight;
  if (f.format === "I420" || f.format === "NV12") {
    const data = new Uint8Array(f.allocationSize()), at = await f.copyTo(data), two = f.format === "NV12";
    const full = !!(f.colorSpace && f.colorSpace.fullRange);
    return { data, plan: { size: [w, h], light: [at[0].offset, at[0].stride], blue: [at[1].offset, at[1].stride], red: two ? [at[1].offset + 1, at[1].stride] : [at[2].offset, at[2].stride], step: two ? 2 : 1, full } };
  }
  const c = new OffscreenCanvas(w, h).getContext("2d", { willReadFrequently: true });
  c.drawImage(f, 0, 0, w, h);
  return fromColours(c.getImageData(0, 0, w, h).data, w, h);
};

const FEW = 4, MANY = 24, KEPT = 8;

const setup = async (s, [w, h]) => {
  const plain = { codec: s.codec, description: planes(s.head), codedWidth: w, codedHeight: h, optimizeForLatency: true }, near = { ...plain, hardwareAcceleration: "prefer-software" };
  try { return (await VideoDecoder.isConfigSupported(near)).supported ? near : plain; } catch { return plain; }
};

class Strip {
  constructor(info, data, setup) {
    this.info = info;
    this.setup = setup;
    this.bytes = data;
    this.starts = [0];
    for (const n of info.sizes) this.starts.push(this.starts.at(-1) + n);
    this.count = info.sizes.length;
    this.got = new Map();
    this.waits = new Map();
    this.sent = new Set();
    this.next = -1;
    this.lead = FEW;
    this.falls = 0;
  }

  #begin(i) {
    this.close();
    const mine = (this.decoder = new VideoDecoder({
      output: (f) => {
        const n = Math.round(f.timestamp / 1000);
        if (n < this.wanted && !this.waits.has(n)) { this.sent.delete(n); f.close(); return; }
        copied(f).then((p) => this.decoder === mine && this.#came(n, p), (e) => this.#fell(mine, e)).finally(() => f.close());
      },
      error: (e) => this.#fell(mine, e),
    }));
    mine.configure(this.setup);
    this.next = this.info.keys.findLast((k) => k <= i);
  }

  #came(n, p) {
    this.falls = 0;
    this.sent.delete(n);
    this.got.set(n, p);
    const all = this.waits.get(n);
    if (all) { this.waits.delete(n); all.forEach((w) => w.good(p)); }
    for (const k of [...this.got.keys()].sort((a, b) => a - b)) if (this.got.size > KEPT + this.lead && k < this.wanted) this.got.delete(k);
  }

  #fell(mine, e) {
    if (this.decoder !== mine) return;
    this.close();
    const all = [...this.waits];
    if (++this.falls < 3 && all.length) { this.#begin(all[0][0]); this.#feed(all[0][0]); return; }
    this.waits.clear();
    all.forEach(([, w]) => w.forEach((x) => x.bad(new Error("a clip can't be decoded here: " + ((e && e.message) || e)))));
  }

  #feed(i) {
    const end = Math.min(i + this.lead, this.count - 1);
    while (this.decoder && !this.flushed && this.next <= end) {
      const k = this.next++;
      this.sent.add(k);
      this.decoder.decode(new EncodedVideoChunk({ type: this.info.keys.includes(k) ? "key" : "delta", timestamp: k * 1000, data: this.bytes.subarray(this.starts[k], this.starts[k + 1]) }));
    }
    if (this.next === this.count) this.#flush();
  }

  #flush() {
    if (!this.decoder || this.flushed) return;
    this.flushed = true;
    this.decoder.flush().catch(() => {});
  }

  ask(i) {
    this.wanted = i;
    const has = this.got.get(i);
    if (has) { if (this.decoder && !this.flushed) this.#feed(i); return Promise.resolve(has); }
    const far = !this.decoder || this.decoder.state === "closed" || (i < this.next ? !this.sent.has(i) : this.flushed || this.info.keys.findLast((k) => k <= i) > this.next);
    const came = new Promise((good, bad) => { if (!this.waits.has(i)) this.waits.set(i, []); this.waits.get(i).push({ good, bad }); });
    if (far) this.#begin(i);
    this.#feed(i);
    const look = () => {
      if (!this.waits.has(i) || !this.decoder) return;
      if (this.lead < MANY) { this.lead += FEW; this.#feed(i); } else this.#flush();
      setTimeout(look, 150);
    };
    setTimeout(look, 150);
    return came;
  }

  close() {
    if (this.decoder && this.decoder.state !== "closed") this.decoder.close();
    this.decoder = null;
    this.sent.clear();
    this.flushed = false;
    this.next = -1;
  }
}

class Reel {
  constructor(info, load) {
    this.info = info;
    const one = async (s) => (s ? new Strip(s, new Uint8Array(await load(s.file)), await setup(s, info.size)) : null);
    this.strips = Promise.all([one(info.look), one(info.veil)]);
    this.strips.catch(() => {});
  }

  async ask(i) {
    const [look, veil] = await this.strips;
    return Promise.all([look.ask(i), veil && veil.ask(i)]);
  }

  close() { this.strips.then((all) => all.forEach((s) => s && s.close()), () => {}); }
}

const MADE = 5, BACK = 6;
let given = null;

class Chip {
  static async open(source) {
    const gpu = globalThis.navigator?.gpu, adapter = gpu && (await gpu.requestAdapter({ powerPreference: "high-performance" }));
    if (!adapter) return null;
    const requiredLimits = {};
    for (const k of ["maxBufferSize", "maxStorageBufferBindingSize", "maxTextureDimension2D"]) requiredLimits[k] = adapter.limits[k];
    const d = await adapter.requestDevice({ requiredLimits });
    const c = new Chip();
    Object.assign(c, { d, lost: false, edge: requiredLimits.maxTextureDimension2D, most: Math.min(requiredLimits.maxBufferSize, requiredLimits.maxStorageBufferBindingSize, 2 ** 31 - 65536) });
    d.lost.then(() => { c.lost = true; });
    d.pushErrorScope("validation");
    const module = d.createShaderModule({ code: source });
    const V = GPUShaderStage.VERTEX, F = GPUShaderStage.FRAGMENT, C = GPUShaderStage.COMPUTE;
    const buffer = (type) => ({ buffer: { type } }), seen = (sampleType) => ({ texture: { sampleType } }), onto = (format) => ({ storageTexture: { format, access: "write-only" } });
    const read = buffer("read-only-storage"), write = buffer("storage"), real = seen("unfilterable-float");
    const group = (list, from = 0) => d.createBindGroupLayout({ entries: list.map(([visibility, x], i) => ({ binding: i + from, visibility, ...x })) });
    const g = (c.groups = [
      group([[V | F | C, buffer("uniform")], [V | F | C, read], [V | F | C, read], [C, read], [F | C, read], [C, read], [F | C, read]]),
      group([[F | C, write], [C, write]]),
      group([[C, seen("uint")], [F | C, seen("depth")], [C, real], [C, real], [C, real]]),
      group([[C, onto("rgba16float")], [C, onto("rgba16float")]]),
      group([[C, onto("rgba32float")]], 2),
    ]);
    const layout = (all) => d.createPipelineLayout({ bindGroupLayouts: all });
    const drawer = (entryPoint, n, solid) => d.createRenderPipelineAsync({
      layout: layout(g.slice(0, n)),
      vertex: { module, entryPoint: "corner" },
      depthStencil: { format: "depth32float", depthWriteEnabled: solid, depthCompare: solid ? "greater" : "always" },
      fragment: { module, entryPoint, targets: solid ? [{ format: "r32uint" }] : [] },
    });
    const kernel = (entryPoint) => d.createComputePipelineAsync({ layout: layout([g[0], g[1], g[2], g[entryPoint === "backdrop" ? 4 : 3]]), compute: { module, entryPoint } });
    const works = ["paint", "rest", "stack", "finish", "shine_out", "backdrop", "bend"];
    const made = await Promise.all([drawer("solid", 1, true), drawer("holed", 1, true), drawer("layer", 3, false), ...works.map(kernel)]);
    ["solid", "holed", "layer", ...works].forEach((n, i) => { c[n] = made[i]; });
    const T = GPUTextureUsage, B = GPUBufferUsage;
    c.none = [T.TEXTURE_BINDING, T.STORAGE_BINDING, T.STORAGE_BINDING].map((usage) => d.createTexture({ size: [1, 1], format: "rgba16float", usage }).createView());
    c.args = d.createBuffer({ size: 16, usage: B.INDIRECT | B.COPY_DST });
    d.queue.writeBuffer(c.args, 0, Uint32Array.of(0, 1, 1, 0));
    const wrong = await d.popErrorScope();
    if (wrong) throw new Error(wrong.message);
    return c;
  }

  desk() { return Object.assign(Object.create(this), { sheets: new Map(), buffers: {}, skins: new Map() }); }

  clear() { [...this.sheets.values(), ...Object.values(this.buffers), ...this.skins.values()].forEach((x) => x.destroy()); }

  sheet(name, format, w, h) {
    const old = this.sheets.get(name);
    if (old && old.width === w && old.height === h) return old;
    if (old) old.destroy();
    const T = GPUTextureUsage;
    const usage = T.TEXTURE_BINDING | (format.startsWith("rgba") ? T.STORAGE_BINDING : format === "r32uint" ? T.RENDER_ATTACHMENT : T.RENDER_ATTACHMENT | T.COPY_SRC | T.COPY_DST);
    const made = this.d.createTexture({ size: [w, h], format, usage });
    made.seen = made.createView();
    this.sheets.set(name, made);
    return made;
  }

  room(k, size) {
    const old = this.buffers[k], B = GPUBufferUsage;
    if (old && old.size >= size) return old;
    if (old) old.destroy();
    const usage = { 5: B.STORAGE | B.COPY_SRC | B.COPY_DST, 6: B.MAP_READ | B.COPY_DST, scene: B.UNIFORM | B.COPY_DST, scenes: B.COPY_SRC | B.COPY_DST, lists: B.STORAGE | B.COPY_SRC | B.COPY_DST }[k] || B.STORAGE | B.COPY_DST;
    return (this.buffers[k] = this.d.createBuffer({ size: Math.ceil(size / 256) * 256, usage }));
  }

  async run(p, memory) {
    const { d } = this, { w, h, ss, span, tall, strips, plain, holes, panes, clears } = p, bw = w * ss, bh = tall * ss, lent = memory.buffer;
    d.pushErrorScope("out-of-memory");
    d.pushErrorScope("validation");
    for (const id of p.gone) { this.skins.get(id)?.destroy(); this.skins.delete(id); }
    if (p.skin) {
      this.skins.get(p.id)?.destroy();
      const b = d.createBuffer({ size: Math.max(256, p.skin[1]), usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST });
      d.queue.writeBuffer(b, 0, lent, ...p.skin);
      this.skins.set(p.id, b);
    }
    p.sizes.forEach((n, k) => this.room(k, n));
    for (const [k, at, from, long] of p.put) if (long) d.queue.writeBuffer(this.buffers[k], at, lent, from, long);
    const one = p.scenes[1] / strips.length, scene = this.room("scene", one), scenes = this.room("scenes", p.scenes[1]), lists = this.room("lists", p.lists);
    d.queue.writeBuffer(scenes, 0, lent, ...p.scenes);
    const group = (k, list, from = 0) => d.createBindGroup({ layout: this.groups[k], entries: list.map((resource, i) => ({ binding: i + from, resource })) });
    const base = group(0, [scene, ...[0, 1, 2].map((k) => this.buffers[k]), this.skins.get(p.id), this.buffers[3], this.buffers[4]].map((buffer, i) => (i ? { buffer } : { buffer, size: one })));
    const out = group(1, [{ buffer: lists }, { buffer: this.buffers[MADE] }]);
    const [no, away, far] = this.none;
    const sees = (...all) => group(2, [0, 1, 2, 3, 4].map((i) => all[i]?.seen || no));
    const onto = (px, glow) => group(3, [px ? px.seen : away, glow ? glow.seen : far]);
    const nowhere = onto();
    const work = (cmd, how, seen, to, x, y) => {
      const pass = cmd.beginComputePass();
      pass.setPipeline(how);
      [base, out, seen, to].forEach((g, i) => pass.setBindGroup(i, g));
      if (y) pass.dispatchWorkgroups(x, y); else pass.dispatchWorkgroupsIndirect(x, 0);
      pass.end();
    };
    const raster = (cmd, vis, depth, fresh, runs, up) => {
      const pass = cmd.beginRenderPass({
        colorAttachments: [{ view: vis.seen, clearValue: [4294967295, 0, 0, 0], loadOp: "clear", storeOp: "store" }],
        depthStencilAttachment: { view: depth.seen, depthClearValue: 0, depthLoadOp: fresh ? "clear" : "load", depthStoreOp: "store" },
      });
      pass.setViewport(0, -up * ss, bw, span * ss, 0, 1);
      pass.setBindGroup(0, base);
      for (const [how, at, many] of runs) if (many) { pass.setPipeline(how); pass.draw(many * 3, 1, at * 3); }
      pass.end();
    };
    const wide = Math.ceil(w / 8), sets = strips.map((_, i) => (i && !panes ? null : [this.sheet("vis" + i, "r32uint", bw, bh), this.sheet("depth" + i, "depth32float", bw, bh), this.sheet("px" + i, "rgba16float", bw, bh)]));
    const rows = ([top, from]) => Math.min(tall, Math.min(top + span, h) - from);
    const begin = (cmd, [vis, depth, px], s) => {
      raster(cmd, vis, depth, true, [[this.solid, 0, plain], [this.holed, plain, holes]], s[1] - s[0]);
      const seen = sees(vis, depth), to = onto(px);
      cmd.clearBuffer(lists, 0, 8);
      work(cmd, this.paint, seen, to, wide, Math.ceil(rows(s) / 4));
      if (ss > 1) {
        cmd.copyBufferToBuffer(lists, 0, this.args, 0, 4);
        work(cmd, this.rest, seen, to, this.args);
      }
    };
    const behind = panes ? this.sheet("behind", "rgba32float", w, h) : null;
    const cmd = d.createCommandEncoder();
    const placed = (i) => cmd.copyBufferToBuffer(scenes, i * one, scene, 0, one);
    if (panes) {
      const to = group(4, [behind.seen], 2);
      strips.forEach((s, i) => {
        placed(i);
        begin(cmd, sets[i], s);
        work(cmd, this.backdrop, sees(...sets[i]), to, wide, Math.ceil(rows(s) / 4));
      });
    }
    strips.forEach((s, i) => {
      const [vis, depth, first] = sets[panes ? i : 0], many = rows(s), high = Math.ceil(many / 4);
      let px = first, glow = null;
      placed(i);
      if (panes) {
        const pane = this.sheet("pane", "r32uint", bw, bh), deep = this.sheet("deep", "depth32float", bw, bh), bent = this.sheet("bent", "rgba16float", bw, bh);
        cmd.copyTextureToTexture({ texture: depth }, { texture: deep }, [bw, bh]);
        raster(cmd, pane, deep, false, [[this.solid, plain + holes, panes]], s[1] - s[0]);
        work(cmd, this.bend, sees(pane, depth, first, behind), onto(bent), wide, high);
        px = bent;
      } else begin(cmd, sets[0], s);
      if (clears) {
        const stacked = this.sheet("stacked", "rgba16float", bw, bh), shine = this.sheet("glow", "rgba16float", bw, bh);
        cmd.clearBuffer(lists, 0, p.nodes * 4);
        const pass = cmd.beginRenderPass({ colorAttachments: [], depthStencilAttachment: { view: depth.seen, depthReadOnly: true } });
        pass.setViewport(0, -(s[1] - s[0]) * ss, bw, span * ss, 0, 1);
        pass.setPipeline(this.layer);
        [base, out, sees(vis, depth)].forEach((g, k) => pass.setBindGroup(k, g));
        pass.draw(clears * 3, 1, p.clearsAt * 3);
        pass.end();
        work(cmd, this.stack, sees(vis, depth, px, null, first), onto(stacked, shine), Math.ceil(bw / 8), Math.ceil((many * ss) / 4));
        cmd.copyBufferToBuffer(lists, 0, this.buffers[BACK], (p.words + i) * 4, 4);
        px = stacked;
        glow = shine;
      }
      const last = sees(vis, depth, px, glow);
      work(cmd, this.finish, last, nowhere, wide, high);
      if (p.glow) work(cmd, this.shine_out, last, nowhere, Math.ceil(wide / 4), Math.ceil(Math.ceil(many / 8) / 4));
    });
    cmd.copyBufferToBuffer(this.buffers[MADE], 0, this.buffers[BACK], 0, p.words * 4);
    d.queue.submit([cmd.finish()]);
    const back = this.buffers[BACK], size = (p.words + strips.length) * 4;
    const read = back.mapAsync(GPUMapMode.READ, 0, size).then(() => null, (e) => e);
    const wrong = [await d.popErrorScope(), await d.popErrorScope(), await read].find(Boolean);
    if (wrong || this.lost) throw new Error(wrong ? wrong.message : "the graphics chip was lost");
    const made = new Uint8Array(back.getMappedRange(0, size));
    return { made, done: () => back.unmap() };
  }
}

export class Engine {
  static async open({ engine, film, files = {}, facts = null, clips = {}, load = null }) {
    let x = null;
    const module = engine instanceof WebAssembly.Module ? engine : await compiled(engine);
    x = (await WebAssembly.instantiate(module, host(() => x.memory))).exports;
    const e = new Engine();
    e.x = x;
    for (const [name, data] of Object.entries(files)) e.give([new TextEncoder().encode(name), new Uint8Array(data)], (...a) => x.pf_file(...a));
    if (facts) e.give([new Uint8Array(facts)], (...a) => x.pf_facts(...a));
    e.clips = clips;
    e.reels = new Map();
    e.bring = load;
    e.tell("pf_load", film);
    return e;
  }

  give(all, then) {
    const at = all.map((bytes) => {
      const p = this.x.pf_alloc(bytes.length);
      new Uint8Array(this.x.memory.buffer, p, bytes.length).set(bytes);
      return p;
    });
    const out = then(...all.flatMap((b, i) => [at[i], b.length]));
    all.forEach((b, i) => this.x.pf_free(at[i], b.length));
    return out;
  }

  tell(name, text) {
    const good = this.give([new TextEncoder().encode(text)], (...a) => this.x[name](...a));
    const said = new TextDecoder().decode(new Uint8Array(this.x.memory.buffer, this.x.pf_text(), this.x.pf_text_len()));
    if (!good) throw new Error(said);
    this.about = JSON.parse(said);
    return this.about;
  }

  load(film) { return this.tell("pf_load", film); }

  change(values) { return this.tell("pf_change", JSON.stringify(values)); }

  said() { return new TextDecoder().decode(new Uint8Array(this.x.memory.buffer, this.x.pf_text(), this.x.pf_text_len())); }

  needs(t, next = t) {
    this.x.pf_needs(t, next);
    return JSON.parse(this.said());
  }

  #reel(name) {
    if (!this.reels.has(name)) this.reels.set(name, new Reel(this.clips[name], this.bring));
    return this.reels.get(name);
  }

  hand(name, i, look, veil = null) {
    const all = veil ? new Uint8Array(look.data.length + veil.data.length) : look.data;
    let under = null;
    if (veil) {
      all.set(look.data);
      all.set(veil.data, look.data.length);
      const on = ([a, s]) => [a + look.data.length, s];
      under = { ...veil.plan, light: on(veil.plan.light), blue: on(veil.plan.blue), red: on(veil.plan.red) };
    }
    const to = (s) => new TextEncoder().encode(s);
    if (!this.give([to(name), all, to(JSON.stringify({ look: look.plan, veil: under }))], (a, an, b, bn, c, cn) => this.x.pf_picture(a, an, i, b, bn, c, cn))) throw new Error(this.said());
  }

  async chip() {
    const { x } = this;
    if (!x.pf_chip || !globalThis.navigator?.gpu) return;
    try {
      x.pf_chip(0, 0);
      given ||= Chip.open(this.said());
      const c = await given;
      if (!c || c.lost || this.shut) return;
      this.gpu = c.desk();
      x.pf_chip(c.edge, c.most);
    } catch (e) {
      this.why = e.message;
    }
  }

  async deep(t) {
    const { x, gpu } = this;
    if (!gpu) return;
    try {
      while (x.pf_ahead(t)) {
        const { made, done } = await gpu.run(JSON.parse(this.said()), x.memory);
        this.give([made], (at, n) => x.pf_drawn(at, n));
        done();
      }
    } catch (e) {
      this.why = e.message;
      this.gpu = null;
      gpu.clear();
      x.pf_chip(0, 0);
      if (gpu.lost) given = null;
    }
  }

  async ready(t, next = t) {
    await this.clipped(t, next);
    await this.deep(t);
  }

  async clipped(t, next) {
    if (!Object.keys(this.clips).length) return;
    if (!globalThis.VideoDecoder) throw new Error(globalThis.isSecureContext === false ? "films with clips play only on https pages" : "this browser can't decode clips frame by frame yet. Chrome, Edge, Safari 16.4 and newer, and Firefox on a computer can");
    const [now, soon] = this.needs(t, next);
    const busy = new Set([...now, ...soon].map((n) => n[0]));
    for (const [name, r] of this.reels) if (!busy.has(name)) { r.close(); }
    for (const [name, i] of soon) if (!now.some((n) => n[0] === name)) this.#reel(name).ask(i).catch(() => {});
    for (const [name, i, look, veil] of await Promise.all(now.map(async ([name, i]) => [name, i, ...(await this.#reel(name).ask(i))]))) this.hand(name, i, look, veil);
  }

  close() {
    this.shut = true;
    if (this.gpu) this.gpu.clear();
    this.gpu = null;
    for (const r of this.reels.values()) r.close();
  }

  times(n, blur) {
    this.x.pf_times(n, blur);
    return JSON.parse(this.said());
  }

  video(n, blur) {
    const { width, height } = this.about, p = this.x.pf_video(n, blur);
    return new Uint8Array(this.x.memory.buffer, p, (width * height * 3) / 2);
  }

  frame(t) {
    const { width, height } = this.about, p = this.x.pf_frame(t);
    return new Uint8ClampedArray(this.x.memory.buffer, p, width * height * 4);
  }
}

const LOOK = `
  :host { display: block; position: relative; overflow: hidden; container-type: inline-size; font: 13px/1 system-ui, -apple-system, "Segoe UI", sans-serif; }
  :host([hidden]) { display: none; }
  canvas { display: block; width: 100%; height: 100%; object-fit: contain; background: center / contain no-repeat; }
  :host([controls]) canvas { cursor: pointer; }
  .note { position: absolute; inset: auto 12px 56px 12px; color: #fff; font-size: 13px; line-height: 1.4; text-shadow: 0 1px 3px #000; white-space: pre-wrap; }
  .bar { position: absolute; left: 0; right: 0; bottom: 0; display: none; align-items: center; gap: 10px; padding: 28px 12px 10px; color: #fff; background: linear-gradient(transparent, rgba(0, 0, 0, 0.62)); opacity: 0; transition: opacity 0.2s; }
  :host([controls]) .bar { display: flex; }
  :host(:hover) .bar, :host(:focus-within) .bar, .bar.paused { opacity: 1; }
  button { all: unset; display: grid; place-items: center; width: 34px; height: 34px; border-radius: 50%; cursor: pointer; }
  button:hover { background: rgba(255, 255, 255, 0.16); }
  button:focus-visible { outline: 2px solid #fff; outline-offset: 1px; }
  button[aria-pressed="false"] { opacity: 0.5; }
  button[hidden] { display: none; }
  svg { width: 18px; height: 18px; fill: currentColor; }
  input { flex: 1; min-width: 40px; height: 4px; margin: 0; appearance: none; -webkit-appearance: none; border-radius: 2px; cursor: pointer; background: linear-gradient(to right, #fff var(--at, 0%), rgba(255, 255, 255, 0.3) var(--at, 0%)); }
  input::-webkit-slider-thumb { -webkit-appearance: none; width: 12px; height: 12px; border-radius: 50%; background: #fff; }
  input::-moz-range-thumb { width: 12px; height: 12px; border: 0; border-radius: 50%; background: #fff; }
  time { font-variant-numeric: tabular-nums; min-width: 74px; text-align: right; }
  @container (max-width: 340px) { #loop, time { display: none; } .bar { gap: 4px; padding: 24px 6px 6px; } }
  @media (prefers-reduced-motion: reduce) { .bar { transition: none; } }
`;

const BODY = `
  <canvas id="c" role="img"></canvas>
  <div class="note" id="note" role="status"></div>
  <div class="bar paused" id="bar">
    <button id="play" aria-label="Play"><svg viewBox="0 0 24 24"><path id="icon" d="M8 5v14l11-7z"/></svg></button>
    <input id="seek" type="range" min="0" max="1000" value="0" aria-label="Position">
    <time id="clock">0:00 / 0:00</time>
    <button id="loop" aria-label="Repeat"><svg viewBox="0 0 24 24"><path d="M7 7h10v3l4-4-4-4v3H5v6h2zm10 10H7v-3l-4 4 4 4v-3h12v-6h-2z"/></svg></button>
    <button id="sound" aria-label="Sound" hidden><svg viewBox="0 0 24 24"><path d="M3 9v6h4l5 5V4L7 9zm13.5 3A4.5 4.5 0 0 0 14 8v8a4.5 4.5 0 0 0 2.5-4z"/></svg></button>
    <button id="save" aria-label="Save as MP4" title="Save as MP4" hidden><svg viewBox="0 0 24 24"><path d="M11 4h2v9l3.5-3.5 1.4 1.4L12 17l-5.9-6.1 1.4-1.4L11 13zM5 18h14v2H5z"/></svg></button>
    <button id="full" aria-label="Full screen"><svg viewBox="0 0 24 24"><path d="M7 14H5v5h5v-2H7zm-2-4h2V7h3V5H5zm12 7h-3v2h5v-5h-2zM14 5v2h3v3h2V5z"/></svg></button>
  </div>
`;

class Player extends (globalThis.HTMLElement || Object) {
  static observedAttributes = ["src", "loop", "muted", "values", "save"];

  #at = 0;
  #paused = true;
  #ended = false;
  #drawn = -1;
  #last = 0;
  #told = 0;
  #volume = 1;
  #muted = false;
  #info = null;
  #tune = null;
  #engine = null;
  #opening = null;
  #ready = null;
  #run = 0;
  #busy = null;
  #asking = 0;
  #held = false;
  #heard = -1;
  #moved = 0;
  #alone = false;
  #wanted = {};
  #film = null;
  #saving = false;
  #q;

  constructor() {
    super();
    const root = this.attachShadow({ mode: "open" });
    root.innerHTML = `<style>${LOOK}</style>${BODY}`;
    this.#q = (id) => root.getElementById(id);
    const q = this.#q;
    q("c").addEventListener("click", () => this.controls && this.#toggle());
    q("play").addEventListener("click", () => this.#toggle());
    q("seek").addEventListener("input", () => { this.currentTime = (q("seek").value / 1000) * this.duration; });
    q("loop").addEventListener("click", () => { this.loop = !this.loop; });
    q("sound").addEventListener("click", () => { this.muted = !this.muted; });
    q("save").addEventListener("click", () => this.#download());
    q("full").addEventListener("click", () => (document.fullscreenElement ? document.exitFullscreen() : this.requestFullscreen && this.requestFullscreen()));
    this.addEventListener("keydown", (e) => {
      if (!this.controls) return;
      const on = e.composedPath()[0];
      if (e.key === " " && on.tagName !== "BUTTON") { e.preventDefault(); this.#toggle(); }
      if (on.tagName === "INPUT") return;
      if (e.key === "ArrowRight") this.currentTime = this.#at + 1;
      if (e.key === "ArrowLeft") this.currentTime = this.#at - 1;
    });
  }

  connectedCallback() {
    if (!this.hasAttribute("tabindex") && this.controls) this.tabIndex = 0;
    if (this.src && !this.#ready) this.#start();
  }

  disconnectedCallback() { this.pause(); }

  attributeChangedCallback(name, old, now) {
    if (name === "src" && old !== now && this.isConnected) this.#start();
    if (name === "loop") this.#q("loop").setAttribute("aria-pressed", this.loop);
    if (name === "save") this.#q("save").hidden = now === null;
    if (name === "muted" && now !== null) this.muted = true;
    if (name === "values" && old !== now && this.#ready) this.#asked().then((v) => this.set(v)).catch((e) => this.#fail(e));
  }

  get src() { return this.getAttribute("src"); }
  set src(v) { this.setAttribute("src", v); }
  get controls() { return this.hasAttribute("controls"); }
  set controls(v) { this.toggleAttribute("controls", !!v); }
  get loop() { return this.hasAttribute("loop"); }
  set loop(v) { this.toggleAttribute("loop", !!v); }
  get paused() { return this.#paused; }
  get ended() { return this.#ended; }
  get duration() { return this.#info ? this.#info.duration : NaN; }
  get videoWidth() { return this.#info ? this.#info.width : 0; }
  get videoHeight() { return this.#info ? this.#info.height : 0; }
  get values() { return { ...(this.#info ? this.#info.values : {}) }; }
  get ready() { return this.#ready || Promise.reject(new Error("the player has no src yet")); }
  get muted() { return this.#muted; }
  set muted(v) {
    this.#muted = !!v;
    if (this.#tune) this.#tune.muted = this.#muted;
    this.#q("sound").setAttribute("aria-pressed", !this.#muted);
  }
  get volume() { return this.#volume; }
  set volume(v) { this.#volume = Math.max(0, Math.min(1, +v)); if (this.#tune) this.#tune.volume = this.#volume; }
  get currentTime() { return this.#at; }
  set currentTime(t) {
    const go = () => {
      this.#at = Math.max(0, Math.min(this.duration - 1 / this.#info.fps, +t || 0));
      this.#ended = false;
      if (this.#tune) this.#tune.currentTime = this.#at;
      this.#paint();
      return this.#open().then(() => this.#draw()).then(() => { this.#say("seeked"); this.#say("timeupdate"); });
    };
    (this.#info ? go() : this.ready.then(go)).catch(() => {});
  }

  async play() {
    await this.ready;
    await this.#open();
    if (!this.#paused) return;
    if (this.#at >= this.duration - 1.5 / this.#info.fps) this.#at = 0;
    this.#paused = this.#ended = false;
    if (this.#tune) this.#tune.currentTime = this.#at;
    this.#sing(() => { this.muted = true; this.#sing(); });
    this.#last = performance.now();
    this.#state();
    this.#say("play");
    cancelAnimationFrame(this.#run);
    this.#run = requestAnimationFrame((now) => this.#tick(now));
  }

  #sing(no = () => {}) {
    this.#moved = performance.now();
    this.#heard = -1;
    this.#alone = false;
    const tune = this.#tune;
    if (tune) tune.play().catch(() => { if (!this.#paused && this.#tune === tune) no(); });
  }

  #time(now) {
    const tune = this.#tune;
    if (!tune || tune.paused || tune.ended) return null;
    const t = tune.currentTime;
    if (t !== this.#heard) {
      this.#heard = t;
      this.#moved = now;
      if (!this.#alone) return t;
      this.#alone = false;
      if (Math.abs(t - this.#at) > 0.2) tune.currentTime = this.#heard = this.#at;
      return this.#at;
    }
    if (now - this.#moved > 1500) this.#alone = true;
    return this.#alone ? null : t;
  }

  pause() {
    if (this.#paused) return;
    this.#paused = true;
    this.#held = false;
    if (this.#tune) this.#tune.pause();
    this.#state();
    this.#say("pause");
  }

  async set(values) {
    await this.ready;
    this.#wanted = { ...this.#wanted, ...values };
    const e = await this.#open();
    await Promise.resolve();
    const now = this.#wanted;
    this.#wanted = {};
    if (Object.keys(now).length) this.#take(e.change(now));
    this.#say("change");
    return this.values;
  }

  async load(film) {
    await this.ready;
    this.#take((await this.#open()).load(film));
    this.#film = film;
    this.#say("change");
    return this.values;
  }

  async picture(t = this.#at) {
    await this.ready;
    const e = await this.#open();
    while (this.#busy) await this.#busy;
    await e.ready(t);
    const px = e.frame(t);
    this.#drawn = this.#clips ? -1 : this.#drawn;
    return new ImageData(new Uint8ClampedArray(px), this.videoWidth, this.videoHeight);
  }

  #say(name, detail) { this.dispatchEvent(new CustomEvent(name, { detail })); }

  #fail(e) {
    if (this.controls) this.#q("note").textContent = "This film can't play here: " + e.message;
    this.#say("error", e);
  }

  async #asked() {
    const text = this.getAttribute("values");
    if (!text) return {};
    try { return JSON.parse(text); } catch { throw new Error('values must be JSON, like values=\'{"name": "Ada"}\''); }
  }

  #start() {
    this.pause();
    if (this.#tune) this.#tune.pause();
    if (this.#engine) this.#engine.close();
    this.#engine = this.#opening = this.#tune = this.#info = this.#film = null;
    this.#busy = null;
    this.#held = false;
    this.#at = 0;
    this.#drawn = -1;
    this.#wanted = {};
    this.#q("note").textContent = "";
    const home = new URL(this.src.replace(/\/?$/, "/"), document.baseURI);
    const mine = (this.#ready = (async () => {
      const r = await fetch(new URL("film.json", home));
      if (!r.ok) throw new Error(new URL("film.json", home) + " is missing. Give src the folder that embed --live wrote");
      const info = await r.json();
      if (this.#ready !== mine) return;
      this.#info = { ...info, home };
      this.style.aspectRatio ||= `${info.width} / ${info.height}`;
      const c = this.#q("c");
      c.setAttribute("aria-label", this.getAttribute("title") || info.title);
      const first = await this.#asked();
      if (Object.keys(first).length) await this.#open().then((e) => this.#take(e.change(first)));
      else c.style.backgroundImage = `url("${new URL(info.poster, home)}")`;
      if (info.sound) {
        this.#tune = new Audio(new URL("sound.m4a", home));
        this.#tune.muted = this.#muted;
        this.#tune.volume = this.#volume;
      }
      this.#q("sound").hidden = !info.sound;
      this.#paint();
      this.#say("loadedmetadata");
      if (this.hasAttribute("autoplay")) { this.muted = true; setTimeout(() => this.play().catch(() => {})); }
    })());
    mine.catch((e) => this.#ready === mine && this.#fail(e));
  }

  async #make(text = null) {
    const { home, files, facts } = this.#info;
    const get = (f) => fetch(new URL(f.split("/").map(encodeURIComponent).join("/"), home)).then((r) => (r.ok ? r.arrayBuffer() : Promise.reject(new Error(f + " is missing"))));
    const [engine, film, known, ...rest] = await Promise.all([engineAt(new URL("postyframes.wasm", home).href), text ?? get("film.html").then((b) => new TextDecoder().decode(b)), facts ? get("sound.json") : null, ...files.map(get)]);
    return Engine.open({ engine, film, files: Object.fromEntries(files.map((n, i) => [n, rest[i]])), facts: known, clips: this.#info.clips || {}, load: get });
  }

  #open() {
    if (this.#opening) return this.#opening;
    const mine = (this.#opening = (async () => {
      const e = await this.#make();
      if (this.#opening !== mine) throw new Error("another film was opened");
      this.#engine = e;
      e.chip();
      this.#take(e.about);
      return e;
    })());
    mine.catch((e) => { if (this.#opening === mine) { this.#opening = null; this.#fail(e); } });
    return mine;
  }

  async save(options = {}) {
    await this.ready;
    if (this.#saving) throw new Error("this film is being saved already");
    this.#saving = true;
    let own = null;
    try {
      const { save } = await import("./save.js");
      await this.#open();
      this.pause();
      const { home, sound } = this.#info, values = this.values;
      own = await this.#make(this.#film);
      if (Object.keys(values).length) own.change(values);
      await own.chip();
      let tune = null;
      if (sound) {
        const r = await fetch(new URL("sound.m4a", home));
        if (!r.ok) throw new Error("sound.m4a is missing");
        tune = await r.arrayBuffer();
      }
      const told = (p) => { this.#say("saveprogress", p); options.onProgress?.(p); };
      return await save(own, { ...options, sound: tune, onProgress: told });
    } finally {
      if (own) own.close();
      this.#saving = false;
    }
  }

  async #download() {
    if (this.#saving) return;
    const note = this.#q("note");
    try {
      const blob = await this.save({ onProgress: ({ frame, frames }) => { note.textContent = `Saving the video: ${Math.floor((frame * 100) / frames)}%`; } });
      const a = document.createElement("a");
      a.href = URL.createObjectURL(blob);
      a.download = (this.#info.title || "film") + ".mp4";
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 60000);
      note.textContent = "";
    } catch (e) {
      note.textContent = "The video was not saved: " + e.message;
    }
  }

  #take(about) {
    Object.assign(this.#info, about);
    this.#at = Math.min(this.#at, about.duration - 1 / about.fps);
    this.#drawn = -1;
    this.#draw();
    this.#paint();
  }

  get #clips() { return !!this.#info && Object.keys(this.#info.clips || {}).length > 0; }

  #draw() {
    if (!this.#engine) return;
    const { fps, duration } = this.#info, e = this.#engine;
    const n = Math.min(Math.floor(this.#at * fps + 1e-6), Math.ceil(duration * fps) - 1);
    if (n === this.#drawn) return;
    if (!this.#clips && !e.gpu) return this.#put(n);
    if (this.#busy) return this.#busy;
    this.#asking = performance.now();
    const mine = (this.#busy = e.ready(n / fps, Math.min(n / fps + 0.6, duration - 1 / fps)).then(() => {
      if (this.#engine === e) this.#put(n);
      if (this.#busy === mine) this.#busy = null;
      if (this.#engine === e && this.#paused) return this.#draw();
    }, (x) => {
      if (this.#busy === mine) this.#busy = null;
      if (this.#engine !== e) return;
      this.pause();
      this.#fail(x);
    }));
    return mine;
  }

  #put(n) {
    const { fps, width, height } = this.#info, c = this.#q("c");
    if (c.width !== width || c.height !== height) { c.width = width; c.height = height; }
    c.getContext("2d").putImageData(new ImageData(this.#engine.frame(n / fps), width, height), 0, 0);
    c.style.backgroundImage = "";
    this.#drawn = n;
  }

  #paint() {
    const { duration } = this.#info, seek = this.#q("seek");
    seek.value = (this.#at / duration) * 1000;
    seek.style.setProperty("--at", seek.value / 10 + "%");
    this.#q("clock").textContent = show(this.#at) + " / " + show(duration);
  }

  #state() {
    this.#q("bar").classList.toggle("paused", this.#paused);
    this.#q("icon").setAttribute("d", this.#paused ? "M8 5v14l11-7z" : "M6 5h4v14H6zm8 0h4v14h-4z");
    this.#q("play").setAttribute("aria-label", this.#paused ? "Play" : "Pause");
  }

  #toggle() { if (this.#paused) this.play().catch(() => {}); else this.pause(); }

  #tick(now) {
    if (this.#paused) return;
    const { duration, fps, back } = this.#info, tune = this.#tune;
    if (this.#clips && this.#busy && now - this.#asking > 250 && !this.#held) {
      this.#held = true;
      if (tune) tune.pause();
      this.#say("waiting");
    }
    if (this.#held) {
      this.#last = now;
      if (!this.#busy) {
        this.#held = false;
        if (tune && this.#at < tune.duration) { tune.currentTime = this.#at; this.#sing(); }
        this.#say("playing");
      }
      this.#run = requestAnimationFrame((n) => this.#tick(n));
      return;
    }
    const heard = this.#time(now), live = heard !== null;
    this.#at = live ? heard : this.#at + Math.min((now - this.#last) / 1000, 0.25);
    this.#last = now;
    if (tune) tune.loop = !!back && this.loop;
    if (this.#at >= duration) {
      if (this.loop && back && live) this.#at = duration - 1 / fps;
      else if (this.loop) { this.#at = tune ? 0 : this.#at % duration; if (tune) { tune.currentTime = 0; this.#sing(); } }
      else {
        this.#at = duration - 1 / fps;
        this.#draw();
        this.#paint();
        this.pause();
        this.#ended = true;
        this.#say("ended");
        return;
      }
    }
    this.#draw();
    this.#paint();
    if (now - this.#told > 240) { this.#told = now; this.#say("timeupdate"); }
    this.#run = requestAnimationFrame((n) => this.#tick(n));
  }
}

if (globalThis.customElements && !customElements.get("postyframes-film")) customElements.define("postyframes-film", Player);
export default Player;
