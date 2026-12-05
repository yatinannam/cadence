// Browser glue for the receiver: DOM, WebSocket, and Web Audio. All timing logic lives in
// Session (tested); this file only adapts it. Untrusted text is shown with textContent.

import { type Frame, decodeFrame, helloMessage, parseHostMessage, statsMessage } from "./protocol";
import { Link, type LinkState } from "./link";
import { type AudioOut, Session } from "./session";

const params = new URLSearchParams(location.search);
const debug = params.get("debug") === "1";
const subtractOutputLatency = params.get("ol") === "1";

function el(id: string): HTMLElement {
  const found = document.getElementById(id);
  if (!found) throw new Error(`missing #${id}`);
  return found;
}

class WebAudioOut implements AudioOut {
  constructor(
    private readonly ctx: AudioContext,
    private readonly gain: GainNode,
  ) {}

  currentTimeS(): number {
    return this.ctx.currentTime;
  }

  isRunning(): boolean {
    if (this.ctx.state !== "running") return false;
    if (typeof this.ctx.getOutputTimestamp !== "function") return this.ctx.currentTime > 0;
    const ts = this.ctx.getOutputTimestamp();
    return ts.performanceTime !== undefined && ts.performanceTime > 0;
  }

  contextTimeForMs(localMs: number): number {
    const ts = typeof this.ctx.getOutputTimestamp === "function" ? this.ctx.getOutputTimestamp() : null;
    if (ts && ts.performanceTime !== undefined && ts.performanceTime > 0 && ts.contextTime !== undefined) {
      return ts.contextTime + (localMs - ts.performanceTime) / 1000;
    }
    return this.ctx.currentTime + (localMs - performance.now()) / 1000;
  }

  outputLatencyMs(): number {
    return (this.ctx.outputLatency || 0) * 1000;
  }

  setVolume(value: number): void {
    this.gain.gain.setTargetAtTime(value, this.ctx.currentTime, 0.015);
  }

  play(frame: Frame, whenS: number, playbackRate: number): void {
    const n = frame.frameSamples;
    const buffer = this.ctx.createBuffer(2, n, 48000);
    const pcm = new Int16Array(frame.payload.buffer, frame.payload.byteOffset, n * 2);
    const left = buffer.getChannelData(0);
    const right = buffer.getChannelData(1);
    for (let i = 0; i < n; i++) {
      left[i] = (pcm[2 * i] ?? 0) / 32768;
      right[i] = (pcm[2 * i + 1] ?? 0) / 32768;
    }
    const source = this.ctx.createBufferSource();
    source.buffer = buffer;
    source.playbackRate.value = playbackRate;
    source.connect(this.gain);
    source.start(whenS);
  }
}

function clientId(): string {
  const key = "cadence.clientId";
  const stored = localStorage.getItem(key);
  if (stored) return stored;
  // crypto.randomUUID() needs a secure context; getRandomValues does not.
  const b = crypto.getRandomValues(new Uint8Array(16));
  b[6] = ((b[6] ?? 0) & 0x0f) | 0x40;
  b[8] = ((b[8] ?? 0) & 0x3f) | 0x80;
  const h = [...b].map((x) => x.toString(16).padStart(2, "0")).join("");
  const id = `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20)}`;
  localStorage.setItem(key, id);
  return id;
}

function deviceName(): string {
  const ua = navigator.userAgent;
  const os = /Android/.test(ua) ? "Android" : /iPhone|iPad/.test(ua) ? "iOS" : /Windows/.test(ua) ? "Windows" : /Mac/.test(ua) ? "Mac" : "Device";
  const browser = /Edg\//.test(ua) ? "Edge" : /Chrome\//.test(ua) ? "Chrome" : /Firefox\//.test(ua) ? "Firefox" : /Safari\//.test(ua) ? "Safari" : "Browser";
  return (params.get("name") ?? `${os} ${browser}`).slice(0, 64);
}

let session: Session | null = null;
let pingTimer: ReturnType<typeof setInterval> | undefined;
let state = "Not joined";

function setState(text: string): void {
  state = text;
  el("state").textContent = text;
}

function burst(count: number): void {
  for (let i = 0; i < count; i++) setTimeout(() => session && link.send(session.pingMessage()), i * 50);
}

const link: Link = new Link(
  (handlers) => {
    const socket = new WebSocket(`ws://${location.host}/ws`);
    socket.binaryType = "arraybuffer";
    socket.onopen = () => handlers.open();
    socket.onmessage = (event: MessageEvent) => handlers.message(event.data as string | ArrayBuffer);
    socket.onclose = () => handlers.close();
    return {
      get state(): LinkState {
        if (socket.readyState === WebSocket.OPEN) return "open";
        return socket.readyState === WebSocket.CONNECTING ? "connecting" : "closed";
      },
      send: (text) => socket.send(text),
      close: () => {
        socket.onopen = null;
        socket.onmessage = null;
        socket.onclose = null;
        socket.close();
      },
    };
  },
  {
    open: () => {
      setState("Syncing clock…");
      link.send(helloMessage(clientId(), deviceName()));
      burst(20);
      clearInterval(pingTimer);
      pingTimer = setInterval(() => burst(5), 3000);
    },
    message: (data) => {
      if (!session) return;
      if (typeof data === "string") {
        const parsed = parseHostMessage(data);
        if (!parsed.ok || parsed.msg === null) return;
        session.onControl(parsed.msg);
        if (parsed.msg.type === "welcome") el("host").textContent = `Host: ${parsed.msg.hostName}`;
        return;
      }
      const decoded = decodeFrame(data);
      if (decoded.ok) {
        session.onFrame(decoded.frame);
        session.tick();
      }
    },
    disconnected: () => {
      clearInterval(pingTimer);
      session?.reset();
      setState("Reconnecting…");
    },
  },
);

function connect(): void {
  session?.reset();
  setState("Connecting…");
  link.connect();
}

function render(): void {
  if (!session) return;
  if (session.settled && state !== "Playing") setState("Playing");
  const snap = session.statsSnapshot();
  el("stats").textContent = Object.entries(snap)
    .map(([k, v]) => `${k}: ${v}`)
    .join("\n");
}

async function join(): Promise<void> {
  if (session) return;
  const button = el("join") as HTMLButtonElement;
  button.disabled = true;
  button.textContent = "Joined";
  let ctx: AudioContext;
  try {
    ctx = new AudioContext({ sampleRate: 48000 });
  } catch {
    ctx = new AudioContext();
  }
  await ctx.resume();
  const gain = ctx.createGain();
  gain.connect(ctx.destination);
  session = new Session(new WebAudioOut(ctx, gain), () => performance.now(), { subtractOutputLatency });
  setInterval(() => session?.tick(), 10);
  setInterval(render, 500);
  if (debug) setInterval(() => session && link.send(statsMessage(session.statsSnapshot())), 2000);
  connect();
}

// After a screen lock the socket may be gone and outputLatency may have changed:
// start over cleanly (docs/receiver.md, "Session").
document.addEventListener("visibilitychange", () => {
  if (document.hidden || !session) return;
  switch (link.onVisible()) {
    case "resync":
      session.reset();
      burst(20);
      break;
    case "reconnect":
      session.reset();
      setState("Connecting…");
      break;
    case "wait":
      break;
  }
});

el("join").addEventListener("click", () => void join());
if (params.get("auto") === "1") void join();
