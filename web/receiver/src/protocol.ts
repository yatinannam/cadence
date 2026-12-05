// CDNC v1 wire format for the browser receiver. Mirrors crates/protocol (the source of
// truth); both are checked against crates/protocol/vectors/*.json. See docs/protocol.md.

export const HEADER_LEN = 28;
export const SAMPLE_RATE = 48000;
export const FRAME_SAMPLES = 960;
export const FRAME_DURATION_US = 20000;
export const MAX_CONTROL_MESSAGE_BYTES = 4096;

const MAGIC = 0x43444e43; // "CDNC" read big-endian
const VERSION = 1;

export type Frame = {
  codec: 0 | 1;
  channels: number;
  sampleRate: number;
  seq: number;
  /** Host clock, microseconds. */
  playAtUs: number;
  frameSamples: number;
  /** View into the received buffer (no copy). */
  payload: Uint8Array;
};

export type FrameErrorKind =
  | "too_short"
  | "bad_magic"
  | "unsupported_version"
  | "unsupported_codec"
  | "length_mismatch"
  | "pcm_size_mismatch"
  | "timestamp_out_of_range";

/** Decode and validate a binary frame, in the order docs/protocol.md lists. */
export function decodeFrame(buf: ArrayBuffer): { ok: true; frame: Frame } | { ok: false; error: FrameErrorKind } {
  if (buf.byteLength < HEADER_LEN) return { ok: false, error: "too_short" };
  const dv = new DataView(buf);
  if (dv.getUint32(0, false) !== MAGIC) return { ok: false, error: "bad_magic" };
  if (dv.getUint8(4) !== VERSION) return { ok: false, error: "unsupported_version" };
  const codec = dv.getUint8(5);
  if (codec !== 0 && codec !== 1) return { ok: false, error: "unsupported_codec" };
  const payloadLen = dv.getUint16(26, true);
  if (HEADER_LEN + payloadLen !== buf.byteLength) return { ok: false, error: "length_mismatch" };
  const playAt = dv.getBigUint64(16, true);
  if (playAt > BigInt(Number.MAX_SAFE_INTEGER)) return { ok: false, error: "timestamp_out_of_range" };
  const channels = dv.getUint8(6);
  const frameSamples = dv.getUint16(24, true);
  if (codec === 0 && payloadLen !== frameSamples * channels * 2) return { ok: false, error: "pcm_size_mismatch" };
  return {
    ok: true,
    frame: {
      codec,
      channels,
      sampleRate: dv.getUint32(8, true),
      seq: dv.getUint32(12, true),
      playAtUs: Number(playAt),
      frameSamples,
      payload: new Uint8Array(buf, HEADER_LEN, payloadLen),
    },
  };
}

export type HostMessage =
  | { type: "welcome"; hostName: string; bufferMs: number }
  | { type: "time_pong"; t0: number; t1: number; t2: number }
  | { type: "set_volume"; value: number }
  | { type: "set_delay_offset"; ms: number }
  | { type: "set_buffer"; ms: number };

export type ControlErrorKind = "too_large" | "malformed" | "field_out_of_range";
type Parsed = { ok: true; msg: HostMessage | null } | { ok: false; error: ControlErrorKind };

class FieldError extends Error {
  constructor(readonly kind: ControlErrorKind) {
    super(kind);
  }
}

function num(o: Record<string, unknown>, key: string): number {
  const v = o[key];
  if (typeof v !== "number" || !Number.isFinite(v)) throw new FieldError("malformed");
  return v;
}

function str(o: Record<string, unknown>, key: string): string {
  const v = o[key];
  if (typeof v !== "string") throw new FieldError("malformed");
  return v;
}

function inRange(v: number, min: number, max: number, integer: boolean): number {
  if ((integer && !Number.isInteger(v)) || v < min || v > max) throw new FieldError("field_out_of_range");
  return v;
}

const bufferMs = (v: number) => inRange(v, 50, 2000, true);
const hostTimeUs = (v: number) => inRange(v, 0, Number.MAX_SAFE_INTEGER, true);

/**
 * Parse a text frame from the host. Unknown `type` values give `msg: null` (ignored).
 * Limits: docs/protocol.md, "Limits".
 */
export function parseHostMessage(text: string): Parsed {
  if (new TextEncoder().encode(text).length > MAX_CONTROL_MESSAGE_BYTES) return { ok: false, error: "too_large" };
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    return { ok: false, error: "malformed" };
  }
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) return { ok: false, error: "malformed" };
  const o = raw as Record<string, unknown>;
  try {
    switch (str(o, "type")) {
      case "welcome":
        return { ok: true, msg: { type: "welcome", hostName: str(o, "host_name"), bufferMs: bufferMs(num(o, "buffer_ms")) } };
      case "time_pong":
        return { ok: true, msg: { type: "time_pong", t0: num(o, "t0"), t1: hostTimeUs(num(o, "t1")), t2: hostTimeUs(num(o, "t2")) } };
      case "set_volume":
        return { ok: true, msg: { type: "set_volume", value: Math.min(1, Math.max(0, num(o, "value"))) } };
      case "set_delay_offset":
        return { ok: true, msg: { type: "set_delay_offset", ms: inRange(num(o, "ms"), -5000, 5000, false) } };
      case "set_buffer":
        return { ok: true, msg: { type: "set_buffer", ms: bufferMs(num(o, "ms")) } };
      default:
        return { ok: true, msg: null };
    }
  } catch (e) {
    if (e instanceof FieldError) return { ok: false, error: e.kind };
    throw e;
  }
}

/** `hello` text frame. `clientId` must come from crypto.getRandomValues (randomUUID needs a secure context). */
export function helloMessage(clientId: string, name: string): string {
  return JSON.stringify({ type: "hello", client_id: clientId, name, kind: "browser" });
}

/** `stats` text frame: flat diagnostics for the host log (sent with ?debug=1). */
export function statsMessage(stats: Record<string, number | string | boolean | null>): string {
  return JSON.stringify({ type: "stats", stats });
}

/** `time_ping` text frame. `t0Ms` is performance.now(). */
export function timePingMessage(t0Ms: number): string {
  return JSON.stringify({ type: "time_ping", t0: t0Ms });
}
