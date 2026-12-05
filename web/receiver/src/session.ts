// Receiver session (docs/receiver.md, "Session"): wires the clock estimator, jitter buffer,
// and playback chain together. Pure: audio output and time are injected, so it runs under
// `bun test`; main.ts supplies the Web Audio implementation.

import { PlaybackChain } from "./chain";
import { OffsetEstimator, computeSample, localPlayMs } from "./clock";
import { JitterBuffer } from "./jitter";
import { type Frame, type HostMessage, SAMPLE_RATE, timePingMessage } from "./protocol";

export interface AudioOut {
  /** AudioContext.currentTime, seconds. */
  currentTimeS(): number;
  /** True once the output clock runs and its timestamps are valid. Nothing is scheduled before. */
  isRunning(): boolean;
  /** performance.now() milliseconds to AudioContext seconds. */
  contextTimeForMs(localMs: number): number;
  outputLatencyMs(): number;
  setVolume(value: number): void;
  play(frame: Frame, whenS: number, playbackRate: number): void;
}

export type SessionOptions = { subtractOutputLatency: boolean };

/** A buffer that would start sooner than this is an underrun. */
export const UNDERRUN_MARGIN_S = 0.003;

export class Session {
  readonly stats = { frames: 0, rejected: 0, scheduled: 0, underruns: 0 };
  hostName: string | null = null;
  bufferMs: number | null = null;
  private readonly estimator = new OffsetEstimator();
  private readonly jitter = new JitterBuffer();
  private readonly chain = new PlaybackChain();
  private delayOffsetMs = 0;

  constructor(
    private readonly out: AudioOut,
    private readonly nowMs: () => number,
    private readonly options: SessionOptions = { subtractOutputLatency: false },
  ) {}

  get settled(): boolean {
    return this.estimator.settled;
  }

  onControl(msg: HostMessage): void {
    switch (msg.type) {
      case "time_pong":
        this.estimator.add(computeSample(msg.t0, msg.t1, msg.t2, this.nowMs()));
        break;
      case "set_volume":
        this.out.setVolume(msg.value);
        break;
      case "set_delay_offset":
        this.delayOffsetMs = msg.ms;
        break;
      case "welcome":
        this.hostName = msg.hostName;
        this.bufferMs = msg.bufferMs;
        break;
      case "set_buffer":
        this.bufferMs = msg.ms;
        break;
    }
  }

  /** Accept a decoded frame. v0.1 plays only 48 kHz stereo PCM. */
  onFrame(frame: Frame): void {
    this.stats.frames++;
    if (frame.codec !== 0 || frame.channels !== 2 || frame.sampleRate !== SAMPLE_RATE) {
      this.stats.rejected++;
      return;
    }
    this.jitter.push(frame);
  }

  pingMessage(): string {
    return timePingMessage(this.nowMs());
  }

  /** Schedule every buffered frame that is still on time. */
  tick(): void {
    const offsetMs = this.estimator.offsetMs;
    if (offsetMs === null || !this.out.isRunning()) return;
    const latencyMs = this.options.subtractOutputLatency ? this.out.outputLatencyMs() : 0;
    for (;;) {
      const frame = this.jitter.next((this.nowMs() + offsetMs) * 1000);
      if (frame === null) return;
      const ideal = this.out.contextTimeForMs(localPlayMs(frame.playAtUs, offsetMs, latencyMs, this.delayOffsetMs));
      const decision = this.chain.next(ideal, frame.frameSamples / SAMPLE_RATE);
      if (decision.whenS < this.out.currentTimeS() + UNDERRUN_MARGIN_S) {
        this.stats.underruns++;
        this.chain.reset();
        continue;
      }
      this.out.play(frame, decision.whenS, decision.playbackRate);
      this.stats.scheduled++;
    }
  }

  /** Forget everything tied to a connection (reconnect, page shown again). */
  reset(): void {
    this.estimator.reset();
    this.jitter.reset();
    this.chain.reset();
    this.delayOffsetMs = 0;
  }

  /** Flat diagnostics for the `stats` message and the status panel. */
  statsSnapshot(): Record<string, number | string | boolean | null> {
    const offset = this.estimator.offsetMs;
    return {
      ...this.stats,
      ...this.jitter.stats,
      buffered: this.jitter.size,
      chainStart: this.chain.stats.start,
      chainGap: this.chain.stats.gap,
      chainResnap: this.chain.stats.resnap,
      settled: this.settled,
      offsetMs: offset === null ? null : Math.round(offset * 1000) / 1000,
      delayOffsetMs: this.delayOffsetMs,
      outputLatencyMs: Math.round(this.out.outputLatencyMs() * 10) / 10,
    };
  }
}
