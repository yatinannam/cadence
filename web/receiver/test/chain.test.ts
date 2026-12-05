import { describe, expect, test } from "bun:test";
import { MAX_RATE_DEVIATION, PlaybackChain, RESNAP_THRESHOLD_S, type ChainDecision } from "../src/chain";
import { mulberry32 } from "./rng";

const DUR = 0.02;
const T0 = 10;

/** Feeds `count` buffers whose ideal start times come from `idealAt(k)`. */
function run(chain: PlaybackChain, count: number, idealAt: (k: number) => number, from = 0): ChainDecision[] {
  const out: ChainDecision[] = [];
  for (let k = from; k < from + count; k++) out.push(chain.next(idealAt(k), DUR));
  return out;
}

const end = (d: ChainDecision) => d.whenS + DUR / d.playbackRate;

describe("PlaybackChain", () => {
  test("first buffer starts at ideal", () => {
    const chain = new PlaybackChain();
    expect(chain.next(T0, DUR)).toEqual({ whenS: T0, playbackRate: 1, kind: "start" });
  });

  test("perfect timeline chains with rate 1", () => {
    const chain = new PlaybackChain();
    const ds = run(chain, 100, (k) => T0 + k * DUR);
    for (let i = 1; i < ds.length; i++) {
      const d = ds[i]!;
      expect(d.kind).toBe("chained");
      expect(d.playbackRate).toBe(1);
      expect(Math.abs(d.whenS - end(ds[i - 1]!))).toBeLessThan(1e-12);
    }
  });

  test("jittered ideal never breaks the chain", () => {
    const rng = mulberry32(7);
    const chain = new PlaybackChain();
    const ds = run(chain, 3000, (k) => T0 + k * DUR + (rng() - 0.5) * 0.0006);
    expect(chain.stats.gap + chain.stats.resnap).toBe(0);
    for (let i = 1; i < ds.length; i++) expect(ds[i]!.whenS).toBe(end(ds[i - 1]!));
    expect(ds.filter((d) => d.playbackRate === 1).length / ds.length).toBeGreaterThanOrEqual(0.95);
  });

  test("steers a 5 ms lag back", () => {
    const chain = new PlaybackChain();
    run(chain, 10, (k) => T0 + k * DUR);
    const shifted = (k: number) => T0 + k * DUR - 0.005;
    const ds = run(chain, 1000, shifted, 10);
    expect(chain.stats.resnap).toBe(0);
    for (const d of ds) {
      expect(d.playbackRate).toBeGreaterThanOrEqual(1 - MAX_RATE_DEVIATION);
      expect(d.playbackRate).toBeLessThanOrEqual(1 + MAX_RATE_DEVIATION);
    }
    expect(Math.abs(end(ds.at(-1)!) - shifted(1010))).toBeLessThan(0.0015);
  });

  test("tracks 50 ppm drift for 10 minutes", () => {
    const chain = new PlaybackChain();
    const idealAt = (k: number) => T0 + k * DUR * (1 + 50e-6);
    const ds = run(chain, 30000, idealAt);
    expect(chain.stats.resnap + chain.stats.gap).toBe(0);
    expect(Math.abs(end(ds.at(-1)!) - idealAt(30000))).toBeLessThan(0.0015);
  });

  test("silence_gap_starts_new_run", () => {
    const chain = new PlaybackChain();
    run(chain, 50, (k) => T0 + k * DUR);
    const resumeAt = T0 + 50 * DUR + 7;
    expect(chain.next(resumeAt, DUR)).toEqual({ whenS: resumeAt, playbackRate: 1, kind: "gap" });
    expect(chain.next(resumeAt + DUR, DUR).kind).toBe("chained");
  });

  test("large lag resnaps", () => {
    expect(RESNAP_THRESHOLD_S).toBe(0.02);
    const chain = new PlaybackChain();
    run(chain, 10, (k) => T0 + k * DUR);
    const ideal = T0 + 10 * DUR - 0.03;
    expect(chain.next(ideal, DUR)).toEqual({ whenS: ideal, playbackRate: 1, kind: "resnap" });
  });

  test("reset starts fresh", () => {
    const chain = new PlaybackChain();
    run(chain, 10, (k) => T0 + k * DUR);
    chain.reset();
    expect(chain.next(T0 + 100, DUR).kind).toBe("start");
  });
});
