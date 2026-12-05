import { describe, expect, test } from "bun:test";
import frames from "../../../crates/protocol/vectors/frames.json";
import control from "../../../crates/protocol/vectors/control.json";
import { decodeFrame, helloMessage, parseHostMessage, statsMessage, timePingMessage } from "../src/protocol";

function hexToBuffer(hex: string): ArrayBuffer {
  const bytes = new Uint8Array(hex.length / 2);
  for (let i = 0; i < bytes.length; i++) bytes[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  return bytes.buffer;
}

function toHex(bytes: Uint8Array): string {
  return [...bytes].map((b) => b.toString(16).padStart(2, "0")).join("");
}

describe("frames", () => {
  test("valid frame vectors decode", () => {
    for (const v of frames.valid) {
      const result = decodeFrame(hexToBuffer(v.hex));
      if (!result.ok) throw new Error(`${v.name}: ${result.error}`);
      const f = result.frame;
      const got: unknown = { name: v.name, codec: f.codec, channels: f.channels, sampleRate: f.sampleRate, seq: f.seq, playAtUs: f.playAtUs, frameSamples: f.frameSamples };
      expect(got).toEqual({ name: v.name, codec: v.header.codec, channels: v.header.channels, sampleRate: v.header.sample_rate, seq: v.header.seq, playAtUs: v.header.play_at_us, frameSamples: v.header.frame_samples });
      expect(toHex(f.payload)).toBe(v.payload_hex);
    }
  });

  test("largest safe timestamp is exact", () => {
    const v = frames.valid.find((x) => x.name === "seq_max_safe_timestamp");
    if (!v) throw new Error("vector missing");
    const result = decodeFrame(hexToBuffer(v.hex));
    expect(result.ok && result.frame.playAtUs).toBe(9007199254740991);
    expect(result.ok && result.frame.seq).toBe(4294967295);
  });

  test("invalid frame vectors rejected", () => {
    for (const v of frames.invalid) {
      const got: unknown = { name: v.name, result: decodeFrame(hexToBuffer(v.hex)) };
      expect(got).toEqual({ name: v.name, result: { ok: false, error: v.error } });
    }
  });
});

describe("host messages", () => {
  test("host valid vectors parse", () => {
    const parsed = control.host_to_receiver.valid.map((v) => parseHostMessage(v.json));
    expect(parsed).toEqual([
      { ok: true, msg: { type: "welcome", hostName: "Living-Room-Laptop", bufferMs: 250 } },
      { ok: true, msg: { type: "time_pong", t0: 123456.789, t1: 9876543210, t2: 9876543250 } },
      { ok: true, msg: { type: "set_volume", value: 0.8 } },
      { ok: true, msg: { type: "set_delay_offset", ms: -150 } },
      { ok: true, msg: { type: "set_buffer", ms: 300 } },
    ]);
  });

  test("host unknown type ignored", () => {
    for (const v of control.host_to_receiver.ignored) {
      expect(parseHostMessage(v.json)).toEqual({ ok: true, msg: null });
    }
  });

  test("host invalid vectors rejected", () => {
    for (const v of control.host_to_receiver.invalid) {
      const got: unknown = { json: v.json, result: parseHostMessage(v.json) };
      expect(got).toEqual({ json: v.json, result: { ok: false, error: v.error } });
    }
  });

  test("set_volume is clamped", () => {
    expect(parseHostMessage('{"type":"set_volume","value":1.7}')).toEqual({ ok: true, msg: { type: "set_volume", value: 1 } });
    expect(parseHostMessage('{"type":"set_volume","value":-0.2}')).toEqual({ ok: true, msg: { type: "set_volume", value: 0 } });
  });

  test("oversized and non-object messages rejected", () => {
    expect(parseHostMessage(`{"type":"welcome","pad":"${"x".repeat(4096)}"}`)).toEqual({ ok: false, error: "too_large" });
    expect(parseHostMessage("not json")).toEqual({ ok: false, error: "malformed" });
    expect(parseHostMessage("[1,2]")).toEqual({ ok: false, error: "malformed" });
    expect(parseHostMessage('{"type":"welcome","host_name":"x"}')).toEqual({ ok: false, error: "malformed" });
  });
});

describe("receiver messages", () => {
  test("receiver messages match vectors", () => {
    const [hello, ping] = control.receiver_to_host.valid;
    if (!hello || !ping) throw new Error("vectors missing");
    const expectedHello = JSON.parse(hello.json);
    expect(JSON.parse(helloMessage(expectedHello.client_id, "Pixel 8"))).toEqual(expectedHello);
    expect(JSON.parse(timePingMessage(123456.789))).toEqual(JSON.parse(ping.json));
  });

  test("statsMessage round-trips", () => {
    const stats = control.receiver_to_host.valid[2];
    if (!stats) throw new Error("vector missing");
    expect(JSON.parse(statsMessage({ late: 0, underruns: 1 }))).toEqual(JSON.parse(stats.json));
  });
});
