import { beforeEach, describe, expect, test } from "bun:test";
import type { Frame, HostMessage } from "../src/protocol";
import { type AudioOut, Session, UNDERRUN_MARGIN_S } from "../src/session";

const TRUTH_MS = 5000; // host clock = receiver clock + 5 s

class FakeOut implements AudioOut {
  now = 0;
  latencyMs = 40;
  running = true;
  volume: number | null = null;
  played: { seq: number; whenS: number; rate: number }[] = [];
  currentTimeS() { return this.now; }
  isRunning() { return this.running; }
  contextTimeForMs(localMs: number) { return localMs / 1000; }
  outputLatencyMs() { return this.latencyMs; }
  setVolume(value: number) { this.volume = value; }
  play(frame: Frame, whenS: number, playbackRate: number) { this.played.push({ seq: frame.seq, whenS, rate: playbackRate }); }
}

function frame(seq: number, playAtUs: number, over: Partial<Frame> = {}): Frame {
  return { codec: 0, channels: 2, sampleRate: 48000, seq, playAtUs, frameSamples: 960, payload: new Uint8Array(3840), ...over };
}

let out: FakeOut;
let nowMs: number;
let session: Session;

/** Zero-delay pongs for TRUTH_MS, as if each ping were answered instantly. */
function pongs(s: Session, n: number) {
  for (let i = 0; i < n; i++) {
    const t = nowMs;
    const hostUs = (t + TRUTH_MS) * 1000;
    s.onControl({ type: "time_pong", t0: t, t1: hostUs, t2: hostUs });
  }
}

beforeEach(() => {
  out = new FakeOut();
  nowMs = 1000;
  session = new Session(out, () => nowMs);
});

describe("Session", () => {
  test("does not play before settled", () => {
    pongs(session, 19);
    session.onFrame(frame(0, 6_250_000));
    session.tick();
    expect(session.settled).toBe(false);
    expect(out.played).toEqual([]);
  });

  test("schedules at the host play time", () => {
    pongs(session, 20);
    session.onFrame(frame(0, 6_250_000));
    session.tick();
    expect(out.played).toHaveLength(1);
    expect(out.played[0]!.whenS).toBeCloseTo(1.25, 9);
    expect(out.played[0]!.rate).toBe(1);
  });

  test("chains consecutive frames", () => {
    pongs(session, 20);
    session.onFrame(frame(0, 6_250_000));
    session.onFrame(frame(1, 6_270_000));
    session.tick();
    expect(out.played.map((p) => p.seq)).toEqual([0, 1]);
    expect(out.played[1]!.whenS).toBeCloseTo(out.played[0]!.whenS + 0.02, 12);
  });

  test("rejects unsupported frames", () => {
    pongs(session, 20);
    session.onFrame(frame(0, 6_250_000, { channels: 1, payload: new Uint8Array(1920) }));
    session.onFrame(frame(1, 6_270_000, { sampleRate: 44100 }));
    session.onFrame(frame(2, 6_290_000, { codec: 1 }));
    session.tick();
    expect(session.stats.rejected).toBe(3);
    expect(out.played).toEqual([]);
  });

  test("underrun resets the chain", () => {
    pongs(session, 20);
    out.now = 1.25 - UNDERRUN_MARGIN_S + 0.001; // audio clock already too close to the play time
    session.onFrame(frame(0, 6_250_000));
    session.tick();
    expect(session.stats.underruns).toBe(1);
    expect(out.played).toEqual([]);
    out.now = 1.0;
    session.onFrame(frame(1, 6_300_000));
    session.tick();
    expect(out.played).toHaveLength(1);
    expect(out.played[0]!.whenS).toBeCloseTo(1.3, 9); // its own ideal time: a fresh start
  });

  test("silence_gap_starts_new_run", () => {
    pongs(session, 20);
    session.onFrame(frame(0, 6_250_000));
    session.onFrame(frame(1, 6_270_000));
    session.onFrame(frame(2, 13_290_000)); // host was silent for 7 s
    session.tick();
    expect(out.played[2]!.whenS).toBeCloseTo(8.29, 9);
  });

  test("delay offset shifts later", () => {
    pongs(session, 20);
    session.onControl({ type: "set_delay_offset", ms: 35 });
    session.onFrame(frame(0, 6_250_000));
    session.tick();
    expect(out.played[0]!.whenS).toBeCloseTo(1.285, 9);
  });

  test("outputLatency only when asked", () => {
    const asked = new Session(out, () => nowMs, { subtractOutputLatency: true });
    pongs(asked, 20);
    asked.onFrame(frame(0, 6_250_000));
    asked.tick();
    expect(out.played[0]!.whenS).toBeCloseTo(1.21, 9);
  });

  test("set_volume reaches output", () => {
    session.onControl({ type: "set_volume", value: 0.3 });
    expect(out.volume).toBe(0.3);
  });

  test("reset_clears_state", () => {
    pongs(session, 20);
    session.reset();
    expect(session.settled).toBe(false);
    session.onFrame(frame(0, 6_250_000));
    session.tick();
    expect(out.played).toEqual([]);
    pongs(session, 20);
    session.tick();
    expect(out.played).toHaveLength(1);
  });

  test("pingMessage carries now", () => {
    nowMs = 1234.5;
    expect(JSON.parse(session.pingMessage())).toEqual({ type: "time_ping", t0: 1234.5 });
  });

  test("statsSnapshot is flat", () => {
    pongs(session, 20);
    const snap = session.statsSnapshot();
    for (const key of ["late", "missing", "underruns", "offsetMs", "scheduled", "rejected"]) expect(key in snap).toBe(true);
    for (const v of Object.values(snap)) expect(v === null || ["number", "string", "boolean"].includes(typeof v)).toBe(true);
  });

  test("waits for the audio clock to run", () => {
    pongs(session, 20);
    out.running = false;
    session.onFrame(frame(0, 6_250_000));
    session.tick();
    expect(out.played).toEqual([]);
    out.running = true;
    session.tick();
    expect(out.played).toHaveLength(1);
    expect(out.played[0]!.whenS).toBeCloseTo(1.25, 9);
  });

  test("welcome is remembered", () => {
    const msg: HostMessage = { type: "welcome", hostName: "Den", bufferMs: 250 };
    session.onControl(msg);
    expect(session.hostName).toBe("Den");
  });
});
