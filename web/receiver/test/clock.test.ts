import { describe, expect, test } from "bun:test";
import { OffsetEstimator, SETTLE_SAMPLES, computeSample, localPlayMs } from "../src/clock";
import { mulberry32 } from "./rng";

const HOST_PROCESSING_MS = 0.1;

/** One ping/pong exchange. Receiver clock in ms; host clock = receiver clock + truthMs. */
function exchange(t0: number, truthMs: number, outMs: number, backMs: number) {
  const t1Us = Math.round((t0 + outMs + truthMs) * 1000);
  const t2Us = t1Us + HOST_PROCESSING_MS * 1000;
  const t3 = t2Us / 1000 - truthMs + backMs;
  return computeSample(t0, t1Us, t2Us, t3);
}

/** Wi-Fi-like one-way delay: 2 ms base plus exponential jitter with a 3 ms mean. */
function jitteredDelay(rng: () => number): number {
  return 2 + -Math.log(1 - rng()) * 3;
}

describe("computeSample", () => {
  test("symmetric delay gives exact offset", () => {
    const s = exchange(1000, 5000, 2, 2);
    expect(s.rttMs).toBeCloseTo(4.0, 9);
    expect(s.offsetMs).toBeCloseTo(5000, 9);
  });

  test("asymmetric delay error is half the difference", () => {
    const s = exchange(1000, 5000, 1, 5);
    expect(s.offsetMs).toBeCloseTo(4998, 9);
    expect(Math.abs(s.offsetMs - 5000)).toBeLessThanOrEqual(s.rttMs / 2);
  });

  test("units: µs inputs equal an all-ms reference", () => {
    // t0 = 10.5 ms, t1 = 20.75 ms, t2 = 21.25 ms, t3 = 13.5 ms
    // rtt = (13.5 - 10.5) - (21.25 - 20.75) = 2.5; offset = ((20.75 - 10.5) + (21.25 - 13.5)) / 2 = 9
    const s = computeSample(10.5, 20_750, 21_250, 13.5);
    expect(s.rttMs).toBeCloseTo(2.5, 9);
    expect(s.offsetMs).toBeCloseTo(9, 9);
  });
});

describe("OffsetEstimator", () => {
  test("not settled before 20 samples", () => {
    expect(SETTLE_SAMPLES).toBe(20);
    const est = new OffsetEstimator();
    for (let i = 0; i < 19; i++) est.add(exchange(i * 50, 5000, 2, 2));
    expect(est.offsetMs).toBeNull();
    expect(est.settled).toBe(false);
    est.add(exchange(19 * 50, 5000, 2, 2));
    expect(est.settled).toBe(true);
    expect(est.offsetMs).toBeCloseTo(5000, 6);
  });

  test("converges under jitter", () => {
    const rng = mulberry32(1);
    const est = new OffsetEstimator();
    for (let i = 0; i < 20; i++) est.add(exchange(i * 50, 5000, jitteredDelay(rng), jitteredDelay(rng)));
    expect(Math.abs((est.offsetMs ?? Infinity) - 5000)).toBeLessThan(0.5);
  });

  test("ignores_burst_of_bad_samples", () => {
    const est = new OffsetEstimator();
    for (let i = 0; i < 20; i++) est.add(exchange(i * 50, 5000, 2, 2));
    const before = est.offsetMs ?? NaN;
    for (let i = 0; i < 10; i++) est.add(exchange(1000 + i * 50, 5000, 200, 10));
    expect(Math.abs((est.offsetMs ?? Infinity) - before)).toBeLessThan(0.5);
  });

  test("tracks 50 ppm drift", () => {
    const rng = mulberry32(2);
    const truthAt = (tMs: number) => 5000 + 0.05 * (tMs / 1000);
    const est = new OffsetEstimator();
    for (let i = 0; i < 20; i++) {
      const t = i * 50;
      est.add(exchange(t, truthAt(t), jitteredDelay(rng), jitteredDelay(rng)));
    }
    let t = 0;
    for (let burstAt = 3000; burstAt <= 600_000; burstAt += 3000) {
      for (let i = 0; i < 5; i++) {
        t = burstAt + i * 50;
        est.add(exchange(t, truthAt(t), jitteredDelay(rng), jitteredDelay(rng)));
      }
    }
    expect(Math.abs((est.offsetMs ?? Infinity) - truthAt(t))).toBeLessThan(2);
  });

  test("reset forgets everything", () => {
    const est = new OffsetEstimator();
    for (let i = 0; i < 20; i++) est.add(exchange(i * 50, 5000, 2, 2));
    est.reset();
    expect(est.offsetMs).toBeNull();
    expect(est.settled).toBe(false);
  });
});

describe("localPlayMs", () => {
  test("localPlayMs follows D-0011 sign", () => {
    expect(localPlayMs(10_000_000, 5000, 0, 35)).toBe(5035);
    expect(localPlayMs(10_000_000, 5000, 0, -150)).toBe(4850);
    expect(localPlayMs(10_000_000, 5000, 20, 0)).toBe(4980);
  });
});
