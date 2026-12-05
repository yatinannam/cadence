// The receiver's connection to the host: one socket at a time, retry with backoff, and the
// right reaction when the page becomes visible again (docs/receiver.md, "The page").
// Pure: the socket factory and timers are injected, so it runs under `bun test`.

export type LinkState = "connecting" | "open" | "closed";

export interface SocketLike {
  readonly state: LinkState;
  send(text: string): void;
  /** Close and stop delivering events. */
  close(): void;
}

export type SocketHandlers = { open(): void; message(data: string | ArrayBuffer): void; close(): void };
export type LinkEvents = { open(): void; message(data: string | ArrayBuffer): void; disconnected(): void };
export type Timers = { set(fn: () => void, ms: number): unknown; clear(id: unknown): void };

export const RETRY_START_MS = 1000;
export const RETRY_MAX_MS = 5000;

const realTimers: Timers = {
  set: (fn, ms) => setTimeout(fn, ms),
  clear: (id) => clearTimeout(id as ReturnType<typeof setTimeout>),
};

export class Link {
  private socket: SocketLike | null = null;
  private generation = 0;
  private retry: unknown = null;
  private retryDelayMs = RETRY_START_MS;

  constructor(
    private readonly factory: (handlers: SocketHandlers) => SocketLike,
    private readonly events: LinkEvents,
    private readonly timers: Timers = realTimers,
  ) {}

  /** Open a new socket, replacing (and silencing) any previous one. */
  connect(): void {
    this.cancelRetry();
    if (this.socket) this.socket.close();
    const generation = ++this.generation;
    const current = () => generation === this.generation;
    this.socket = this.factory({
      open: () => {
        if (!current()) return;
        this.retryDelayMs = RETRY_START_MS;
        this.events.open();
      },
      message: (data) => {
        if (current()) this.events.message(data);
      },
      close: () => {
        if (!current()) return;
        this.socket = null;
        this.events.disconnected();
        this.retry = this.timers.set(() => {
          this.retry = null;
          this.connect();
        }, this.retryDelayMs);
        this.retryDelayMs = Math.min(this.retryDelayMs * 2, RETRY_MAX_MS);
      },
    });
  }

  /**
   * The page is visible again. "resync": the socket survived, so resync the clock.
   * "wait": a connection attempt is in progress. "reconnect": a new socket was opened.
   */
  onVisible(): "resync" | "wait" | "reconnect" {
    if (this.socket?.state === "open") return "resync";
    if (this.socket?.state === "connecting") return "wait";
    this.connect();
    return "reconnect";
  }

  /** Send on the open socket; dropped when there is none. */
  send(text: string): void {
    if (this.socket?.state === "open") this.socket.send(text);
  }

  private cancelRetry(): void {
    if (this.retry !== null) {
      this.timers.clear(this.retry);
      this.retry = null;
    }
  }
}
