// Preview spike A: 3 video tracks decoded with WebCodecs, composited in WebGL2, + text overlay,
// paced by the WebAudio clock (2 audio tracks). Reports dropped frames, scrub latency, A/V drift.
import MP4Box from "mp4box";

const q = new URLSearchParams(location.search);
const ASPECT = q.get("aspect") ?? "9x16";
const SECONDS = Number(q.get("seconds") ?? 60);
const SEEKS = Number(q.get("seeks") ?? 100);
const FPS = 30;
const CODEC = q.get("codec") ?? "h264"; // h264 (Edge/WebView2/Chrome) | vp9 (open-source Chromium)
const RENDER = q.get("render") !== "0"; // render=0: decode-only throughput check
const HW = (q.get("hw") ?? "no-preference") as HardwareAcceleration;
const [OUT_W, OUT_H] = ASPECT === "9x16" ? [1080, 1920] : [1920, 1080];
const out = document.getElementById("out")!;
const log = (s: string) => (out.textContent = s);
const stats = { ticks: 0, decoded: 0, compose_ms: 0, first_ts: [] as number[], chunk_ts: [] as number[], t_at_5s_frame0: -1 };

type Track = {
  config: VideoDecoderConfig;
  chunks: EncodedVideoChunk[];
  decoder: VideoDecoder;
  next: number; // next chunk index to feed
  ready: VideoFrame[];
  shown: VideoFrame | null;
  presented: Set<number>;
  tex: WebGLTexture;
  rect: [number, number, number, number]; // x, y, w, h in output pixels
};

async function demux(url: string): Promise<{ config: VideoDecoderConfig; chunks: EncodedVideoChunk[] }> {
  const buf = (await (await fetch(url)).arrayBuffer()) as ArrayBuffer & { fileStart: number };
  buf.fileStart = 0;
  return new Promise((resolve, reject) => {
    const file = MP4Box.createFile();
    const chunks: EncodedVideoChunk[] = [];
    let config: VideoDecoderConfig;
    file.onError = reject;
    file.onReady = (info: any) => {
      const t = info.videoTracks[0];
      const trak = file.getTrackById(t.id);
      let description: Uint8Array | undefined;
      for (const e of trak.mdia.minf.stbl.stsd.entries) {
        const box = e.avcC ?? e.hvcC;
        if (box) {
          const ds = new MP4Box.DataStream(undefined, 0, MP4Box.DataStream.BIG_ENDIAN);
          box.write(ds);
          description = new Uint8Array(ds.buffer, 8);
        }
      }
      config = { codec: t.codec, codedWidth: t.video.width, codedHeight: t.video.height, description, hardwareAcceleration: HW };
      file.setExtractionOptions(t.id, null, { nbSamples: Infinity });
      file.start();
    };
    file.onSamples = (_id: number, _u: unknown, samples: any[]) => {
      for (const s of samples)
        chunks.push(new EncodedVideoChunk({ type: s.is_sync ? "key" : "delta", timestamp: (1e6 * s.cts) / s.timescale, duration: (1e6 * s.duration) / s.timescale, data: s.data }));
    };
    file.appendBuffer(buf);
    file.flush();
    setTimeout(() => resolve({ config: config!, chunks }), 0);
  });
}

// ---------- WebGL2 compositor ----------
const canvas = document.getElementById("c") as HTMLCanvasElement;
canvas.width = OUT_W;
canvas.height = OUT_H;
const gl = canvas.getContext("webgl2", { alpha: false, desynchronized: true })!;
const prog = (() => {
  const vs = `#version 300 es
  in vec2 p; uniform vec4 r; out vec2 uv;
  void main(){ uv = p; vec2 xy = r.xy + p * r.zw; gl_Position = vec4(xy * 2.0 - 1.0, 0, 1); gl_Position.y *= -1.0; }`;
  const fs = `#version 300 es
  precision mediump float; in vec2 uv; uniform sampler2D t; out vec4 o; void main(){ o = texture(t, uv); }`;
  // Texture row 0 is the top of the image, so uv = p (no flip). Fail loudly on any compile/link error.
  const mk = (type: number, src: string) => {
    const s = gl.createShader(type)!;
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error("shader: " + gl.getShaderInfoLog(s));
    return s;
  };
  const p = gl.createProgram()!;
  gl.attachShader(p, mk(gl.VERTEX_SHADER, vs));
  gl.attachShader(p, mk(gl.FRAGMENT_SHADER, fs));
  gl.linkProgram(p);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error("program: " + gl.getProgramInfoLog(p));
  return p;
})();
gl.useProgram(prog);
const vbo = gl.createBuffer();
gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW);
gl.enableVertexAttribArray(0);
gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
gl.enable(gl.BLEND);
gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
const uRect = gl.getUniformLocation(prog, "r");
function newTex() {
  const t = gl.createTexture()!;
  gl.bindTexture(gl.TEXTURE_2D, t);
  for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]])
    gl.texParameteri(gl.TEXTURE_2D, k, v);
  return t;
}
function drawQuad(tex: WebGLTexture, [x, y, w, h]: number[]) {
  gl.bindTexture(gl.TEXTURE_2D, tex);
  gl.uniform4f(uRect, x / OUT_W, y / OUT_H, w / OUT_W, h / OUT_H);
  gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
}

/** Guard: draw a texture whose top half is red and bottom half blue; the canvas top must read red. */
function orientationOk(): boolean {
  const c = new OffscreenCanvas(4, 4);
  const x = c.getContext("2d")!;
  x.fillStyle = "#f00";
  x.fillRect(0, 0, 4, 2);
  x.fillStyle = "#00f";
  x.fillRect(0, 2, 4, 2);
  const t = newTex();
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, c);
  drawQuad(t, [0, 0, OUT_W, OUT_H]);
  const px = new Uint8Array(4);
  gl.readPixels(OUT_W / 2, OUT_H - 2, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px); // GL origin is bottom-left: this is the top row
  gl.deleteTexture(t);
  return px[0] > 200 && px[2] < 50;
}

// Text overlay (Thai), re-rendered only when the text changes.
const textCanvas = new OffscreenCanvas(OUT_W, 220);
const tctx = textCanvas.getContext("2d")!;
const textTex = newTex();
let lastText = "";
function updateText(t: string) {
  if (t === lastText) return;
  lastText = t;
  tctx.clearRect(0, 0, OUT_W, 220);
  tctx.font = "bold 72px 'Leelawadee UI', 'Noto Sans Thai', Tahoma, sans-serif";
  tctx.textAlign = "center";
  tctx.lineWidth = 10;
  tctx.strokeStyle = "black";
  tctx.fillStyle = "#ffe600";
  tctx.strokeText(t, OUT_W / 2, 140);
  tctx.fillText(t, OUT_W / 2, 140);
  gl.bindTexture(gl.TEXTURE_2D, textTex);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, textCanvas);
}
const LINES = ["รู้ไหมว่า… ปู่ที่น้ำตกญี่ปุ่น", "ฤๅษีก็ได้ 60 นาที", "เด็กๆ ชอบมาก ราคา 1,250 บาท"];

// ---------- tracks ----------
function layout(i: number): [number, number, number, number] {
  if (ASPECT === "9x16") return [[0, 0, 1080, 1920], [90, 300, 900, 900], [240, 1150, 600, 600]][i] as any;
  return [[0, 0, 1920, 1080], [1100, 80, 720, 405], [100, 600, 640, 360]][i] as any;
}

async function makeTrack(i: number): Promise<Track> {
  const { config, chunks } = await demux(`/media/v${i + 1}_${ASPECT}_${CODEC}.mp4`);
  const tr = { config, chunks, next: 0, ready: [], shown: null, presented: new Set(), tex: newTex(), rect: layout(i) } as unknown as Track;
  tr.decoder = new VideoDecoder({ output: (f) => { stats.decoded++; if (stats.first_ts.length < 5) stats.first_ts.push(f.timestamp); tr.ready.push(f); }, error: (e) => console.error(e) });
  tr.decoder.configure(config);
  if (i === 0) stats.chunk_ts = chunks.slice(0, 5).map((c) => c.timestamp);
  return tr;
}

function feed(tr: Track, ahead = 10) {
  while (tr.next < tr.chunks.length && tr.ready.length + tr.decoder.decodeQueueSize < ahead) tr.decoder.decode(tr.chunks[tr.next++]);
}

/** Show the newest decoded frame with timestamp ≤ t (late frames still advance the picture; skipped ones are drops). */
function select(tr: Track, t: number): VideoFrame | null {
  let cand: VideoFrame | null = null;
  while (tr.ready.length && tr.ready[0].timestamp <= t) {
    cand?.close();
    cand = tr.ready.shift()!;
  }
  if (cand) {
    tr.shown?.close();
    tr.shown = cand;
    tr.presented.add(cand.timestamp);
  }
  return tr.shown;
}

function compose(tracks: Track[]) {
  for (const tr of tracks) {
    if (!tr.shown) continue;
    gl.bindTexture(gl.TEXTURE_2D, tr.tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, tr.shown);
    drawQuad(tr.tex, tr.rect);
  }
  drawQuad(textTex, [0, OUT_H - 420, OUT_W, 220]);
}

async function playback(tracks: Track[], audio: AudioBuffer[]) {
  const ctx = new AudioContext();
  for (const tr of tracks) feed(tr);
  await new Promise((r) => setTimeout(r, 300)); // pre-roll
  const t0 = ctx.currentTime + 0.1;
  (window as any).__probe = () => ({ t: (ctx.currentTime - t0) * 1e6, state: ctx.state, ready: tracks[0].ready.map((f) => f.timestamp), shown: tracks[0].shown?.timestamp, q: tracks[0].decoder.decodeQueueSize, next: tracks[0].next });
  for (const b of audio) {
    const s = ctx.createBufferSource();
    s.buffer = b;
    s.connect(ctx.destination);
    s.start(t0, 0, SECONDS);
  }
  const staleness: number[] = [];
  // Decode pump: independent of rendering so slow frames never starve the decoders.
  const pump = setInterval(() => {
    const t = (ctx.currentTime - t0) * 1e6;
    for (const tr of tracks) {
      while (tr.ready.length > 1 && tr.ready[1].timestamp <= t) tr.ready.shift()!.close();
      feed(tr);
    }
  }, 4);
  return new Promise<{ dropped_pct: number; av_drift_p95_ms: number; av_drift_max_ms: number }>((resolve) => {
    const tick = () => {
      const t = (ctx.currentTime - t0) * 1e6;
      if (t >= SECONDS * 1e6) {
        clearInterval(pump);
        const expected = SECONDS * FPS;
        const presented = Math.min(...tracks.map((tr) => tr.presented.size));
        staleness.sort((a, b) => a - b);
        ctx.close();
        resolve({
          dropped_pct: +((100 * (expected - presented)) / expected).toFixed(2),
          av_drift_p95_ms: +(staleness[Math.floor(staleness.length * 0.95)] / 1000).toFixed(1),
          av_drift_max_ms: +(staleness[staleness.length - 1] / 1000).toFixed(1),
        });
        return;
      }
      stats.ticks++;
      if (t >= 0) {
        for (const tr of tracks) {
          const f = select(tr, t);
          if (f) staleness.push(Math.max(0, t - (f.timestamp + (f.duration ?? 33_333))));
          feed(tr);
        }
        updateText(LINES[Math.floor(t / 2e6) % LINES.length]);
        const c0 = performance.now();
        if (RENDER) compose(tracks);
        stats.compose_ms += performance.now() - c0;
      }
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });
}

async function seekOnce(tr: Track, target: number): Promise<void> {
  tr.decoder.reset();
  tr.decoder.configure(tr.config);
  tr.ready.forEach((f) => f.close());
  tr.ready = [];
  let k = tr.chunks.findIndex((c) => c.timestamp > target) - 1;
  if (k < 0) k = tr.chunks.length - 1;
  while (k > 0 && tr.chunks[k].type !== "key") k--;
  tr.next = k;
  for (;;) {
    feed(tr, 30);
    await new Promise((r) => setTimeout(r, 0));
    const hit = tr.ready.findIndex((f) => f.timestamp + (f.duration ?? 33_333) > target);
    if (hit >= 0) {
      tr.ready.splice(0, hit).forEach((f) => f.close());
      select(tr, target + 1);
      return;
    }
    if (tr.next >= tr.chunks.length && tr.decoder.decodeQueueSize === 0) await tr.decoder.flush();
  }
}

async function scrub(tracks: Track[]) {
  const times: number[] = [];
  let seed = 42;
  const rnd = () => ((seed = (seed * 1103515245 + 12345) % 2 ** 31) / 2 ** 31);
  for (let i = 0; i < SEEKS; i++) {
    const target = rnd() * (SECONDS - 1) * 1e6;
    const s = performance.now();
    await Promise.all(tracks.map((tr) => seekOnce(tr, target)));
    compose(tracks);
    gl.finish();
    times.push(performance.now() - s);
  }
  times.sort((a, b) => a - b);
  return { scrub_p95_ms: +times[Math.floor(times.length * 0.95)].toFixed(1), scrub_max_ms: +times[times.length - 1].toFixed(1) };
}

(async () => {
  if (!("VideoDecoder" in window)) {
    log("WebCodecs not available");
    (window as any).__results = { error: "no WebCodecs" };
    return;
  }
  const orientation_ok = orientationOk();
  const tracks = await Promise.all([0, 1, 2].map(makeTrack));
  const hw = await VideoDecoder.isConfigSupported({ ...tracks[0].config, hardwareAcceleration: "prefer-hardware" });
  const actx = new AudioContext();
  const audio = await Promise.all(["a1", "a2"].map(async (n) => actx.decodeAudioData(await (await fetch(`/media/${n}.wav`)).arrayBuffer())));
  await actx.close();
  log(`playing ${SECONDS}s ${ASPECT}…`);
  const play = await playback(tracks, audio);
  log("scrubbing…");
  const sc = await scrub(tracks);
  const results = {
    option: "A-webcodecs-webgl2", render: RENDER, aspect: ASPECT, codec: CODEC, hw_preference: HW, output: `${OUT_W}x${OUT_H}`, seconds: SECONDS,
    user_agent: navigator.userAgent, hw_decode_supported: hw.supported, codec_string: tracks[0].config.codec, ...play, ...sc,
    ticks: stats.ticks, decoded: stats.decoded, first_ts: stats.first_ts, chunk_ts: stats.chunk_ts, presented0: tracks[0].presented.size, compose_avg_ms: +(stats.compose_ms / Math.max(stats.ticks, 1)).toFixed(2),
    orientation_ok,
    pass: orientation_ok && play.dropped_pct < 1 && sc.scrub_p95_ms < 150 && play.av_drift_max_ms <= 40,
  };
  (window as any).__results = results;
  log(JSON.stringify(results, null, 2));
})();
