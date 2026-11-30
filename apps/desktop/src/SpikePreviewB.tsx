// Preview spike B (M0): can full frames decoded natively reach the WebView fast enough?
// Measures invoke() round trips that return raw RGBA frames + WebGL texture upload + draw.
import { invoke } from "@tauri-apps/api/core";

const SIZES: [number, number][] = [[540, 960], [1080, 1920]];
const SECONDS = 5;

export async function runPreviewB(canvas: HTMLCanvasElement): Promise<void> {
  const gl = canvas.getContext("webgl2")!;
  const tex = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, tex);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
  const results: Record<string, unknown>[] = [];
  for (const [w, h] of SIZES) {
    canvas.width = w;
    canvas.height = h;
    gl.viewport(0, 0, w, h);
    let frames = 0;
    let bytes = 0;
    const lat: number[] = [];
    const t0 = performance.now();
    while (performance.now() - t0 < SECONDS * 1000) {
      const s = performance.now();
      const buf = await invoke<ArrayBuffer>("spike_frame", { width: w, height: h, seq: frames });
      const px = new Uint8Array(buf);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, px);
      gl.finish();
      lat.push(performance.now() - s);
      bytes += px.byteLength;
      frames++;
    }
    const secs = (performance.now() - t0) / 1000;
    lat.sort((a, b) => a - b);
    results.push({
      size: `${w}x${h}`,
      fps: +(frames / secs).toFixed(1),
      mb_per_s: +(bytes / secs / 1e6).toFixed(0),
      p95_frame_ms: +lat[Math.floor(lat.length * 0.95)].toFixed(1),
      enough_for_3_tracks_30fps: frames / secs >= 90,
    });
  }
  await invoke("spike_report", { line: JSON.stringify({ option: "B-native-frames-over-ipc", user_agent: navigator.userAgent, results }) });
}
