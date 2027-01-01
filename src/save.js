const MOVIE = 1000;

const bytes = (...all) => {
  let n = 0;
  for (const a of all) n += a.length;
  const out = new Uint8Array(n);
  let at = 0;
  for (const a of all) { out.set(a, at); at += a.length; }
  return out;
};
const u32 = (...n) => {
  const out = new Uint8Array(n.length * 4), view = new DataView(out.buffer);
  n.forEach((v, i) => view.setUint32(i * 4, v >>> 0));
  return out;
};
const u16 = (...n) => bytes(...n.map((v) => Uint8Array.of(v >> 8, v & 255)));
const letters = (s) => Uint8Array.from(s, (c) => c.charCodeAt(0));
const box = (name, ...inside) => {
  const body = bytes(...inside);
  return bytes(u32(body.length + 8), letters(name), body);
};
const full = (name, version, flags, ...inside) => box(name, u32(version * 16777216 + flags), ...inside);
const runs = (list) => list.reduce((out, v) => {
  if (out.length && out.at(-1)[1] === v) out.at(-1)[0]++;
  else out.push([1, v]);
  return out;
}, []);

const boxes = (data, from = 0, to = data.length) => {
  const out = [], view = new DataView(data.buffer, data.byteOffset);
  for (let at = from; at + 8 <= to;) {
    let size = view.getUint32(at), head = 8;
    if (size === 1) { size = Number(view.getBigUint64(at + 8)); head = 16; }
    if (size === 0) size = to - at;
    if (size < head || at + size > to) throw new Error("the sound file is cut short");
    out.push({ name: String.fromCharCode(...data.subarray(at + 4, at + 8)), at, body: at + head, end: at + size });
    at += size;
  }
  return out;
};

export const heard = (file) => {
  const data = new Uint8Array(file), view = new DataView(data.buffer, data.byteOffset);
  const inside = (b, ...path) => path.reduce((x, name) => x && boxes(data, x.body, x.end).find((c) => c.name === name), b);
  const moov = boxes(data).find((b) => b.name === "moov");
  const trak = moov && boxes(data, moov.body, moov.end).find((t) => t.name === "trak" && String.fromCharCode(...data.subarray(inside(t, "mdia", "hdlr").body + 8, inside(t, "mdia", "hdlr").body + 12)) === "soun");
  const table = trak && inside(trak, "mdia", "minf", "stbl");
  if (!table) throw new Error("the sound file of this page holds no sound that can be copied");
  const need = (name) => inside(table, name);
  const word = (at) => view.getUint32(at);
  const head = inside(trak, "mdia", "mdhd"), scale = word(head.body + (data[head.body] ? 20 : 12));
  const entry = need("stsd"), sizes = need("stsz"), times = need("stts"), groups = need("stsc"), places = need("stco") || need("co64");
  const count = word(sizes.body + 8), each = word(sizes.body + 4);
  const size = Array.from({ length: count }, (_, i) => each || word(sizes.body + 12 + i * 4));
  const long = [];
  for (let i = 0; i < word(times.body + 4); i++) for (let k = 0; k < word(times.body + 8 + i * 8); k++) long.push(word(times.body + 12 + i * 8));
  const wide = places.name === "co64", chunks = word(places.body + 4);
  const samples = [];
  for (let c = 0, g = 0; c < chunks && samples.length < count; c++) {
    while (g + 1 < word(groups.body + 4) && word(groups.body + 8 + (g + 1) * 12) <= c + 1) g++;
    let at = wide ? Number(view.getBigUint64(places.body + 8 + c * 8)) : word(places.body + 8 + c * 4);
    for (let k = word(groups.body + 12 + g * 12); k > 0 && samples.length < count; k--) {
      const i = samples.length;
      samples.push({ data: data.subarray(at, at + size[i]), long: long[i] });
      at += size[i];
    }
  }
  const edit = inside(trak, "edts", "elst");
  const skip = edit ? (data[edit.body] ? Number(view.getBigInt64(edit.body + 16)) : view.getInt32(edit.body + 12)) : 0;
  return { scale, skip: Math.max(0, skip), entry: data.slice(entry.at, entry.end), samples };
};

class Pile {
  parts = [];
  waiting = [];
  held = 0;
  length = 0;

  add(data) {
    this.waiting.push(data);
    this.held += data.length;
    this.length += data.length;
    if (this.held > 4e6) this.settle();
  }

  settle() {
    if (this.waiting.length) this.parts.push(new Blob(this.waiting));
    this.waiting = [];
    this.held = 0;
  }
}

class Track {
  sizes = [];
  longs = [];
  places = [];
  counts = [];
  keys = [];
  lags = [];

  chunk(pile, list) {
    if (!list.length) return;
    this.places.push(pile.length);
    this.counts.push(list.length);
    for (const s of list) {
      pile.add(s.data);
      this.sizes.push(s.data.length);
      this.longs.push(s.long);
      this.lags.push(s.lag || 0);
      if (s.key) this.keys.push(this.sizes.length);
    }
  }

  table(entry, from) {
    const time = runs(this.longs), groups = [];
    this.counts.forEach((n, i) => { if (!i || this.counts[i - 1] !== n) groups.push(i + 1, n, 1); });
    const lag = runs(this.lags);
    return box("stbl",
      entry,
      full("stts", 0, 0, u32(time.length, ...time.flat())),
      ...(this.lags.some(Boolean) ? [full("ctts", 1, 0, u32(lag.length, ...lag.flat()))] : []),
      ...(this.keys.length ? [full("stss", 0, 0, u32(this.keys.length, ...this.keys))] : []),
      full("stsc", 0, 0, u32(groups.length / 3, ...groups)),
      full("stsz", 0, 0, u32(0, this.sizes.length, ...this.sizes)),
      full("stco", 0, 0, u32(this.places.length, ...this.places.map((p) => p + from))));
  }
}

const MATRIX = u32(65536, 0, 0, 0, 65536, 0, 0, 0, 1073741824);

const trak = ({ id, kind, scale, ticks, shown, skip, width = 0, height = 0, entry, track }, from) => box("trak",
  full("tkhd", 0, 3, u32(0, 0, id, 0, shown), u32(0, 0), u16(0, 0, kind === "soun" ? 256 : 0, 0), MATRIX, u32(width * 65536, height * 65536)),
  box("edts", full("elst", 0, 0, u32(1, shown, skip), u16(1, 0))),
  box("mdia",
    full("mdhd", 0, 0, u32(0, 0, scale, ticks), u16(0x55c4, 0)),
    full("hdlr", 0, 0, u32(0), letters(kind), u32(0, 0, 0), letters(kind === "soun" ? "sound\0" : "video\0")),
    box("minf",
      kind === "soun" ? full("smhd", 0, 0, u32(0)) : full("vmhd", 0, 1, u32(0, 0)),
      box("dinf", full("dref", 0, 0, u32(1), full("url ", 0, 1))),
      track.table(entry, from))));

const picture = (width, height, setup) => full("stsd", 0, 0, u32(1), box("avc1",
  new Uint8Array(6), u16(1), new Uint8Array(16), u16(width, height), u32(0x480000, 0x480000, 0), u16(1), new Uint8Array(32), u16(24, 0xffff),
  box("avcC", setup),
  box("colr", letters("nclx"), u16(1, 1, 1), Uint8Array.of(0)),
  box("pasp", u32(1, 1))));

export const movie = ({ width, height, fps, frames, sound = null }) => {
  const pile = new Pile(), seen = new Track(), told = new Track();
  const scale = fps * 512, seconds = frames / fps, shown = Math.round(seconds * MOVIE);
  let setup = null, waiting = [], written = 0, next = 0, heardTo = 0;
  const flush = () => {
    seen.chunk(pile, waiting);
    written += waiting.length;
    waiting = [];
    if (!sound) return;
    const until = written >= frames ? sound.skip + Math.round(seconds * sound.scale) : sound.skip + Math.round((written / fps) * sound.scale);
    const list = [];
    while (next < sound.samples.length && heardTo < until) {
      heardTo += sound.samples[next].long;
      list.push(sound.samples[next++]);
    }
    told.chunk(pile, list);
  };
  return {
    add(data, { key, time, description }) {
      if (description) {
        const d = new Uint8Array(description.buffer || description, description.byteOffset || 0, description.byteLength).slice();
        if (setup && (setup.length !== d.length || setup.some((v, i) => v !== d[i]))) throw new Error("the video encoder changed its settings in the middle of the film");
        setup = d;
      }
      const at = written + waiting.length;
      waiting.push({ data, key, long: 512, lag: (Math.round(time * fps) - at) * 512 });
      if (waiting.length >= fps) flush();
    },
    blob() {
      flush();
      pile.settle();
      if (!setup || written !== frames) throw new Error(`the video encoder gave ${written} of ${frames} pictures`);
      if (pile.length > 4.2e9) throw new Error("the video is over 4 GB, which this writer can't hold");
      const tracks = [{ id: 1, kind: "vide", scale, ticks: frames * 512, shown, skip: 0, width, height, entry: picture(width, height, setup), track: seen }];
      if (sound && told.sizes.length) tracks.push({ id: 2, kind: "soun", scale: sound.scale, ticks: told.longs.reduce((a, b) => a + b, 0), shown: Math.min(shown, Math.round(((heardTo - sound.skip) / sound.scale) * MOVIE)), skip: sound.skip, entry: sound.entry, track: told });
      const ftyp = box("ftyp", letters("isom"), u32(512), letters("isomiso2avc1mp41"));
      const moov = (from) => box("moov", full("mvhd", 0, 0, u32(0, 0, MOVIE, shown, 65536), u16(256, 0), u32(0, 0), MATRIX, u32(0, 0, 0, 0, 0, 0, tracks.length + 1)), ...tracks.map((t) => trak(t, from)));
      const from = ftyp.length + moov(0).length + 8;
      return new Blob([ftyp, moov(from), u32(pile.length + 8), letters("mdat"), ...pile.parts], { type: "video/mp4" });
    },
  };
};

const LEVELS = [[30, 40500, 1620], [31, 108000, 3600], [32, 216000, 5120], [40, 245760, 8192], [42, 522240, 8704], [50, 589824, 22080], [51, 983040, 36864], [52, 2073600, 36864], [60, 4177920, 139264]];

const chosen = async (width, height, fps, bitrate) => {
  const many = Math.ceil(width / 16) * Math.ceil(height / 16);
  const level = (LEVELS.find(([, rate, size]) => many <= size && many * fps <= rate) || LEVELS.at(-1))[0].toString(16).padStart(2, "0");
  for (const profile of ["6400", "4d00", "42e0"]) {
    const config = { codec: "avc1." + profile + level, width, height, framerate: fps, bitrate, latencyMode: "quality", avc: { format: "avc" } };
    try { if ((await VideoEncoder.isConfigSupported(config)).supported) return config; } catch {}
  }
  throw new Error(`this browser can't encode H.264 at ${width} x ${height}, ${fps} pictures a second, so it can't save this film as .mp4. Try Chrome, Edge or Safari on a computer`);
};

const breathe = () => new Promise((go) => {
  const way = new MessageChannel();
  way.port1.onmessage = () => { way.port1.close(); go(); };
  way.port2.postMessage(0);
});

export async function save(engine, { sound = null, onProgress = () => {}, signal = null, bitrate = 0, blur = true } = {}) {
  const { width, height, fps, duration, clear } = engine.about;
  if (clear) throw new Error("this film has a see-through background, and .mp4 can't hold that");
  if (!globalThis.VideoEncoder || !globalThis.VideoFrame) {
    throw new Error(globalThis.isSecureContext === false ? "a film can be saved only on an https page (or localhost)" : "this browser has no video encoder (WebCodecs VideoEncoder), so it can't save the film. Chrome, Edge, Safari 16.4 and newer and Firefox 130 and newer on a computer have one");
  }
  const frames = Math.round(duration * fps), clips = Object.keys(engine.clips).length > 0;
  const config = await chosen(width, height, fps, bitrate || Math.round(Math.max(1e6, width * height * fps * 0.18)));
  const out = movie({ width, height, fps, frames, sound: sound && heard(sound) });
  const soft = blur && !clips;
  let failed = null;
  const encoder = new VideoEncoder({
    output: (chunk, about) => {
      try {
        const data = new Uint8Array(chunk.byteLength);
        chunk.copyTo(data);
        out.add(data, { key: chunk.type === "key", time: chunk.timestamp / 1e6, description: about?.decoderConfig?.description });
      } catch (e) { failed ||= e; }
    },
    error: (e) => { failed ||= e; },
  });
  const sound709 = { primaries: "bt709", transfer: "bt709", matrix: "bt709", fullRange: false };
  const check = () => {
    signal?.throwIfAborted();
    if (failed) throw new Error("the video encoder failed: " + (failed.message || failed));
  };
  try {
    encoder.configure(config);
    for (let n = 0; n < frames; n++) {
      check();
      if (clips) await engine.clipped(n / fps, Math.min(n / fps + 0.6, duration - 1 / fps));
      if (engine.gpu) for (const t of engine.times(n, soft)) await engine.deep(t);
      const frame = new VideoFrame(engine.video(n, soft), { format: "I420", codedWidth: width, codedHeight: height, timestamp: Math.round((n * 1e6) / fps), duration: Math.round(1e6 / fps), colorSpace: sound709 });
      try { encoder.encode(frame, { keyFrame: n % (fps * 2) === 0 }); } finally { frame.close(); }
      while (encoder.encodeQueueSize > 4 && !failed) await new Promise((go) => { encoder.addEventListener?.("dequeue", go, { once: true }); setTimeout(go, 20); });
      onProgress({ frame: n + 1, frames, blur: soft });
      await breathe();
    }
    check();
    await encoder.flush();
    check();
    return out.blob();
  } finally {
    if (encoder.state !== "closed") encoder.close();
  }
}
