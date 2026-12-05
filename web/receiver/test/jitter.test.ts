import { describe, expect, test } from "bun:test";
import type { Frame } from "../src/protocol";
import { DEFAULT_CAPACITY, JitterBuffer, LATE_MARGIN_US, seqDiff } from "../src/jitter";

const FAR_FUTURE_US = 1e15;

function f(seq: number, playAtUs: number = FAR_FUTURE_US): Frame {
  return { codec: 0, channels: 2, sampleRate: 48000, seq, playAtUs, frameSamples: 0, payload: new Uint8Array(0) };
}

function drain(buf: JitterBuffer, nowUs: number): number[] {
  const out: number[] = [];
  for (let fr = buf.next(nowUs); fr !== null; fr = buf.next(nowUs)) out.push(fr.seq);
  return out;
}

describe("seqDiff", () => {
  test("seqDiff wraps", () => {
    expect(seqDiff(0, 0xffffffff)).toBe(1);
    expect(seqDiff(0xffffffff, 0)).toBe(-1);
    expect(seqDiff(5, 3)).toBe(2);
    expect(seqDiff(3, 5)).toBe(-2);
  });
});

describe("JitterBuffer", () => {
  test("returns frames in seq order", () => {
    const buf = new JitterBuffer();
    for (const s of [1, 2, 3]) expect(buf.push(f(s))).toBe("accepted");
    expect(drain(buf, 0)).toEqual([1, 2, 3]);
    expect(buf.next(0)).toBeNull();
  });

  test("orders across the u32 wrap", () => {
    const buf = new JitterBuffer();
    for (const s of [0xfffffffe, 0xffffffff, 0, 1]) buf.push(f(s));
    expect(drain(buf, 0)).toEqual([0xfffffffe, 0xffffffff, 0, 1]);
    expect(buf.stats.missing).toBe(0);
  });

  test("skips missing seq", () => {
    const buf = new JitterBuffer();
    for (const s of [1, 2, 4]) buf.push(f(s));
    expect(drain(buf, 0)).toEqual([1, 2, 4]);
    expect(buf.stats.missing).toBe(1);
  });

  test("drops late frames", () => {
    expect(LATE_MARGIN_US).toBe(5000);
    const buf = new JitterBuffer();
    buf.push(f(1, 1_004_000));
    buf.push(f(2, 1_006_000));
    expect(buf.next(1_000_000)?.seq).toBe(2);
    expect(buf.stats.late).toBe(1);
  });

  test("duplicate and stale", () => {
    const buf = new JitterBuffer();
    expect(buf.push(f(5))).toBe("accepted");
    expect(buf.push(f(5))).toBe("duplicate");
    expect(buf.next(0)?.seq).toBe(5);
    expect(buf.push(f(5))).toBe("stale");
    expect(buf.push(f(4))).toBe("stale");
    expect(buf.stats).toMatchObject({ accepted: 1, duplicate: 1, stale: 2 });
  });

  test("overflow drops oldest", () => {
    expect(DEFAULT_CAPACITY).toBe(64);
    const buf = new JitterBuffer();
    for (let s = 0; s < 70; s++) buf.push(f(s));
    expect(buf.stats.overflow).toBe(6);
    expect(buf.next(0)?.seq).toBe(6);
  });

  test("overflow is not also counted as missing", () => {
    const buf = new JitterBuffer();
    buf.push(f(1));
    expect(buf.next(0)?.seq).toBe(1);
    for (let s = 2; s <= 70; s++) buf.push(f(s));
    expect(buf.stats.overflow).toBe(5);
    expect(buf.next(0)?.seq).toBe(7);
    expect(buf.stats.missing).toBe(0);
  });

  test("frozen_then_resumed", () => {
    const now = 10_000_000;
    const buf = new JitterBuffer();
    for (let s = 0; s < 100; s++) buf.push(f(s, now - 1_500_000 + s * 20_000));
    expect(buf.size).toBeLessThanOrEqual(64);
    const first = buf.next(now);
    expect(first?.seq).toBe(76); // now - 1.5 s + 76 × 20 ms = now + 20 ms; seq 75 lands at now, inside the margin
    expect(first !== null && first.playAtUs >= now + LATE_MARGIN_US).toBe(true);
    expect(buf.stats.late + buf.stats.overflow).toBe(76);
  });

  test("reset_accepts_new_stream", () => {
    const buf = new JitterBuffer();
    buf.push(f(5000));
    expect(buf.next(0)?.seq).toBe(5000);
    buf.reset();
    expect(buf.push(f(0))).toBe("accepted");
    expect(buf.next(0)?.seq).toBe(0);
  });
});
