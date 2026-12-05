// Jitter buffer (docs/receiver.md, "Jitter buffer"). Pure: the caller passes the
// current host time, so there is no clock math in here.
//
// The WebSocket delivers frames in order, so a seq gap means the host dropped frames
// for a slow receiver. Those frames will never arrive, and the buffer skips them.

import type { Frame } from "./protocol";

/** A frame due sooner than this (host clock) is dropped as late. */
export const LATE_MARGIN_US = 5000;
/** Frames held at most: 64 × 20 ms = 1.28 s. */
export const DEFAULT_CAPACITY = 64;

export type PushResult = "accepted" | "duplicate" | "stale";

/** Signed wrap-aware distance `a - b` over u32 seq numbers, in [-2^31, 2^31). */
export function seqDiff(a: number, b: number): number {
  return ((a - b + 0x80000000) >>> 0) - 0x80000000;
}

export class JitterBuffer {
  readonly stats = { accepted: 0, duplicate: 0, stale: 0, late: 0, missing: 0, overflow: 0 };
  private frames = new Map<number, Frame>();
  /** Next seq expected after the last one released. Null until the first release. */
  private expected: number | null = null;

  constructor(private readonly capacity: number = DEFAULT_CAPACITY) {}

  get size(): number {
    return this.frames.size;
  }

  push(frame: Frame): PushResult {
    if (this.expected !== null && seqDiff(frame.seq, this.expected) < 0) {
      this.stats.stale++;
      return "stale";
    }
    if (this.frames.has(frame.seq)) {
      this.stats.duplicate++;
      return "duplicate";
    }
    this.frames.set(frame.seq, frame);
    this.stats.accepted++;
    while (this.frames.size > this.capacity) {
      const oldest = this.lowestSeq();
      if (oldest === null) break;
      this.frames.delete(oldest);
      this.stats.overflow++;
      // Overflowed frames are counted once, as overflow, not again as missing.
      if (this.expected !== null && seqDiff(oldest, this.expected) >= 0) this.expected = (oldest + 1) >>> 0;
    }
    return "accepted";
  }

  /** Next frame to schedule, in seq order, skipping late ones. Null when none is held. */
  next(nowHostUs: number): Frame | null {
    for (;;) {
      const seq = this.lowestSeq();
      if (seq === null) return null;
      const frame = this.frames.get(seq);
      this.frames.delete(seq);
      if (frame === undefined) return null;
      if (this.expected !== null) {
        const skipped = seqDiff(seq, this.expected);
        if (skipped > 0) this.stats.missing += skipped;
      }
      this.expected = (seq + 1) >>> 0;
      if (frame.playAtUs < nowHostUs + LATE_MARGIN_US) {
        this.stats.late++;
        continue;
      }
      return frame;
    }
  }

  /** Forget all frames and the seq position (reconnect, host restart). Stats are kept. */
  reset(): void {
    this.frames.clear();
    this.expected = null;
  }

  private lowestSeq(): number | null {
    let lowest: number | null = null;
    for (const seq of this.frames.keys()) {
      if (lowest === null || seqDiff(seq, lowest) < 0) lowest = seq;
    }
    return lowest;
  }
}
