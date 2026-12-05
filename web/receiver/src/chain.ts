// Playback chain (D-0017, docs/receiver.md "Seams between frames" and "Drift correction").
// Pure: the caller passes each buffer's ideal start time in AudioContext seconds.
//
// Each buffer starts exactly where the previous one ended, so seams never click. The
// ideal time is only used to measure how far the chain has drifted, and the drift is
// steered back with a tiny playbackRate change. Only a real discontinuity jumps.

/** Beyond this error the chain jumps to the ideal time instead of steering. */
export const RESNAP_THRESHOLD_S = 0.02;
/** Smoothed errors smaller than this are left alone (the ideal time itself jitters). */
export const DEAD_BAND_S = 0.001;
/** playbackRate stays within 1 ± this (0.1%, inaudible). */
export const MAX_RATE_DEVIATION = 0.001;
/** Smoothing applied to the per-buffer error before steering. */
export const ERROR_EMA_ALPHA = 0.05;
/** Steer as if to remove the current error over this many seconds. */
export const STEER_TIME_S = 2;

export type ChainKind = "start" | "chained" | "gap" | "resnap";
export type ChainDecision = { whenS: number; playbackRate: number; kind: ChainKind };

export class PlaybackChain {
  readonly stats: Record<ChainKind, number> = { start: 0, chained: 0, gap: 0, resnap: 0 };
  private prevEndS: number | null = null;
  private smoothedErrS = 0;

  /** Decide when (AudioContext seconds) and how fast to play the next buffer. */
  next(idealStartS: number, durationS: number): ChainDecision {
    let decision: ChainDecision;
    if (this.prevEndS === null) {
      decision = this.jump(idealStartS, "start");
    } else {
      const errS = this.prevEndS - idealStartS; // positive: the chain is behind the timeline
      if (errS < -RESNAP_THRESHOLD_S) {
        decision = this.jump(idealStartS, "gap");
      } else if (errS > RESNAP_THRESHOLD_S) {
        decision = this.jump(idealStartS, "resnap");
      } else {
        this.smoothedErrS += ERROR_EMA_ALPHA * (errS - this.smoothedErrS);
        const steer = Math.max(-MAX_RATE_DEVIATION, Math.min(MAX_RATE_DEVIATION, this.smoothedErrS / STEER_TIME_S));
        const playbackRate = Math.abs(this.smoothedErrS) < DEAD_BAND_S ? 1 : 1 + steer;
        decision = { whenS: this.prevEndS, playbackRate, kind: "chained" };
      }
    }
    this.stats[decision.kind]++;
    this.prevEndS = decision.whenS + durationS / decision.playbackRate;
    return decision;
  }

  /** Forget the chain (reconnect, resume after the page was hidden). */
  reset(): void {
    this.prevEndS = null;
    this.smoothedErrS = 0;
  }

  private jump(whenS: number, kind: ChainKind): ChainDecision {
    this.smoothedErrS = 0;
    return { whenS, playbackRate: 1, kind };
  }
}
