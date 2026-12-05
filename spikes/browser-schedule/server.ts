// Spike 1b server: streams a synthetic source as CDNC v1 frames (20 ms PCM s16le)
// and answers time pings. Throwaway code. Run: bun run server.ts
//
// No audio capture here. The source is generated, so the only thing under test is
// browser scheduling (docs/open-questions.md #3, #4, #8).

import { networkInterfaces } from "node:os";

const PORT = Number(process.env.PORT ?? 8787);
const SAMPLE_RATE = 48000;
const CHANNELS = 2;
const FRAME_SAMPLES = 960; // 20 ms
const FRAME_US = (FRAME_SAMPLES * 1_000_000) / SAMPLE_RATE; // 20_000
const BUFFER_MS = 250;
const HEADER_LEN = 28;

type Source = "sine" | "click";
type WsData = { id: string; name: string; source: Source };

// Host clock: monotonic, arbitrary epoch (process start), microseconds.
const hostNowUs = () => Math.round(performance.now() * 1000);

const clients = new Set<Bun.ServerWebSocket<WsData>>();

// Synthetic "capture" timeline: frame k covers host time [start + k*20ms, start + (k+1)*20ms).
const startUs = hostNowUs();
let nextSeq = 0;
let sinePhase = 0;

function encodeFrame(seq: number, playAtUs: number, samples: Int16Array): Uint8Array {
  const payloadLen = samples.byteLength;
  const buf = new ArrayBuffer(HEADER_LEN + payloadLen);
  const dv = new DataView(buf);
  dv.setUint8(0, 0x43); // C
  dv.setUint8(1, 0x44); // D
  dv.setUint8(2, 0x4e); // N
  dv.setUint8(3, 0x43); // C
  dv.setUint8(4, 1); // version
  dv.setUint8(5, 0); // codec: PCM s16le
  dv.setUint8(6, CHANNELS);
  dv.setUint8(7, 0);
  dv.setUint32(8, SAMPLE_RATE, true);
  dv.setUint32(12, seq >>> 0, true);
  dv.setBigUint64(16, BigInt(playAtUs), true);
  dv.setUint16(24, FRAME_SAMPLES, true);
  dv.setUint16(26, payloadLen, true);
  new Int16Array(buf, HEADER_LEN).set(samples);
  return new Uint8Array(buf);
}

function sineFrame(): Int16Array {
  const out = new Int16Array(FRAME_SAMPLES * CHANNELS);
  const step = (2 * Math.PI * 440) / SAMPLE_RATE;
  for (let i = 0; i < FRAME_SAMPLES; i++) {
    const v = Math.round(Math.sin(sinePhase) * 0.25 * 32767);
    out[i * 2] = v;
    out[i * 2 + 1] = v;
    sinePhase = (sinePhase + step) % (2 * Math.PI);
  }
  return out;
}

// A 10 ms, 1 kHz burst at every whole second of host time. Every receiver should
// click at the same instant, which makes echo easy to hear and to measure.
function clickFrame(frameStartUs: number): Int16Array {
  const out = new Int16Array(FRAME_SAMPLES * CHANNELS);
  for (let i = 0; i < FRAME_SAMPLES; i++) {
    const tUs = frameStartUs + (i * 1_000_000) / SAMPLE_RATE;
    const intoSecondUs = tUs % 1_000_000;
    if (intoSecondUs < 10_000) {
      const env = Math.sin((Math.PI * intoSecondUs) / 10_000);
      const v = Math.round(Math.sin((2 * Math.PI * 1000 * intoSecondUs) / 1_000_000) * env * 0.5 * 32767);
      out[i * 2] = v;
      out[i * 2 + 1] = v;
    }
  }
  return out;
}

// Produce every frame whose capture window has ended, then send it.
setInterval(() => {
  const now = hostNowUs();
  while (startUs + (nextSeq + 1) * FRAME_US <= now) {
    const frameStartUs = startUs + nextSeq * FRAME_US;
    const playAtUs = frameStartUs + BUFFER_MS * 1000;
    const sine = encodeFrame(nextSeq, playAtUs, sineFrame());
    const click = encodeFrame(nextSeq, playAtUs, clickFrame(frameStartUs));
    for (const ws of clients) ws.send(ws.data.source === "click" ? click : sine);
    nextSeq++;
  }
}, 5);

const server = Bun.serve({
  port: PORT,
  hostname: "0.0.0.0",
  fetch(req, server) {
    const url = new URL(req.url);
    if (url.pathname === "/ws") {
      const ok = server.upgrade(req, {
        data: { id: "?", name: "?", source: "sine" as Source },
      });
      return ok ? undefined : new Response("upgrade failed", { status: 400 });
    }
    if (url.pathname === "/") {
      return new Response(Bun.file(`${import.meta.dir}/index.html`), {
        headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store" },
      });
    }
    return new Response("not found", { status: 404 });
  },
  websocket: {
    data: {} as WsData,
    open(ws) {
      clients.add(ws);
    },
    message(ws, message) {
      const t1 = hostNowUs();
      if (typeof message !== "string" || message.length > 4096) return;
      let msg: any;
      try {
        msg = JSON.parse(message);
      } catch {
        return;
      }
      switch (msg.type) {
        case "hello":
          ws.data.id = String(msg.client_id).slice(0, 8);
          ws.data.name = String(msg.name).slice(0, 40);
          ws.data.source = msg.source === "click" ? "click" : "sine";
          ws.send(JSON.stringify({ type: "welcome", host_name: "spike-1b", buffer_ms: BUFFER_MS }));
          console.log(`[join] ${ws.data.name} (${ws.data.id}) source=${ws.data.source}`);
          break;
        case "time_ping":
          ws.send(JSON.stringify({ type: "time_pong", t0: msg.t0, t1, t2: hostNowUs() }));
          break;
        case "stats":
          console.log(`[stats] ${ws.data.name} (${ws.data.id}) ${JSON.stringify(msg.stats)}`);
          break;
      }
    },
    close(ws) {
      clients.delete(ws);
      console.log(`[leave] ${ws.data.name} (${ws.data.id})`);
    },
  },
});

console.log(`spike-1b listening on port ${server.port}`);
for (const [name, addrs] of Object.entries(networkInterfaces())) {
  for (const a of addrs ?? []) {
    if (a.family === "IPv4" && !a.internal) console.log(`  http://${a.address}:${server.port}/   (${name})`);
  }
}
