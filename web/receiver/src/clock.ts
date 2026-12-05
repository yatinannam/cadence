// Clock sync math for the receiver (docs/clock-sync.md). Pure: no timers, no I/O.
//
// Receiver time is ms (performance.now()). Host time is µs. Convert first, then compute.

export const SETTLE_SAMPLES = 20;
export const WINDOW_SAMPLES = 60;
export const BEST_FRACTION = 0.25;
export const MIN_BEST = 3;
export const EMA_ALPHA = 0.1;

export type SyncSample = { rttMs: number; offsetMs: number };

/**
 * One ping/pong exchange. `t0Ms`/`t3Ms`: receiver clock, ms. `t1Us`/`t2Us`: host clock, µs.
 * `offsetMs` estimates host_time - receiver_time.
 */
export function computeSample(t0Ms: number, t1Us: number, t2Us: number, t3Ms: number): SyncSample {
  const t1Ms = t1Us / 1000;
  const t2Ms = t2Us / 1000;
  return {
    rttMs: t3Ms - t0Ms - (t2Ms - t1Ms),
    offsetMs: (t1Ms - t0Ms + (t2Ms - t3Ms)) / 2,
  };
}

/**
 * Keeps the last WINDOW_SAMPLES samples. The estimate is the median offset of the
 * lowest-RTT quarter (at least MIN_BEST). `offsetMs` is null until SETTLE_SAMPLES
 * samples have arrived; after that it moves EMA_ALPHA of the way toward each new estimate.
 */
export class OffsetEstimator {
  private samples: SyncSample[] = [];
  private total = 0;
  private current: number | null = null;

  add(sample: SyncSample): void {
    this.samples.push(sample);
    if (this.samples.length > WINDOW_SAMPLES) this.samples.shift();
    this.total++;
    if (this.total < SETTLE_SAMPLES) return;
    const estimate = this.estimate();
    this.current = this.current === null ? estimate : this.current + EMA_ALPHA * (estimate - this.current);
  }

  get offsetMs(): number | null {
    return this.current;
  }

  get settled(): boolean {
    return this.current !== null;
  }

  reset(): void {
    this.samples = [];
    this.total = 0;
    this.current = null;
  }

  private estimate(): number {
    const n = Math.max(MIN_BEST, Math.floor(this.samples.length * BEST_FRACTION));
    const best = [...this.samples]
      .sort((a, b) => a.rttMs - b.rttMs)
      .slice(0, n)
      .map((s) => s.offsetMs)
      .sort((a, b) => a - b);
    const mid = Math.floor(best.length / 2);
    const upper = best[mid] ?? NaN;
    return best.length % 2 === 1 ? upper : ((best[mid - 1] ?? NaN) + upper) / 2;
  }
}

/**
 * When a frame's first sample must be heard, on the receiver clock (ms).
 * `delayOffsetMs`: positive = this receiver plays later (D-0011).
 */
export function localPlayMs(playAtUs: number, offsetMs: number, outputLatencyMs: number, delayOffsetMs: number): number {
  return playAtUs / 1000 - offsetMs - outputLatencyMs + delayOffsetMs;
}
