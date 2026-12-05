import { beforeEach, describe, expect, test } from "bun:test";
import { Link, type LinkState, RETRY_MAX_MS, RETRY_START_MS, type SocketHandlers, type SocketLike } from "../src/link";

class FakeSocket implements SocketLike {
  state: LinkState = "connecting";
  closed = false;
  sent: string[] = [];
  constructor(readonly handlers: SocketHandlers) {}
  send(text: string) { this.sent.push(text); }
  close() { this.closed = true; this.state = "closed"; }
}

let sockets: FakeSocket[];
let events: string[];
let timers: { fn: () => void; ms: number; id: number; cleared: boolean }[];
let link: Link;

beforeEach(() => {
  sockets = [];
  events = [];
  timers = [];
  link = new Link(
    (h) => { const s = new FakeSocket(h); sockets.push(s); return s; },
    {
      open: () => events.push("open"),
      message: (d) => events.push(`msg:${String(d)}`),
      disconnected: () => events.push("disconnected"),
    },
    {
      set: (fn, ms) => { const t = { fn, ms, id: timers.length, cleared: false }; timers.push(t); return t.id; },
      clear: (id) => { const t = timers[id as number]; if (t) t.cleared = true; },
    },
  );
});

function open(s: FakeSocket) { s.state = "open"; s.handlers.open(); }
function drop(s: FakeSocket) { s.state = "closed"; s.handlers.close(); }

describe("Link", () => {
  test("connect replaces and closes the previous socket", () => {
    link.connect();
    link.connect();
    expect(sockets).toHaveLength(2);
    expect(sockets[0]!.closed).toBe(true);
    sockets[0]!.handlers.message("stale");
    sockets[0]!.handlers.close();
    expect(events).toEqual([]); // nothing from the replaced socket
    expect(timers).toHaveLength(0); // and no retry scheduled for it
  });

  test("visible while connecting does not open a second socket", () => {
    link.connect();
    expect(link.onVisible()).toBe("wait");
    expect(sockets).toHaveLength(1);
  });

  test("visible while open asks for a resync", () => {
    link.connect();
    open(sockets[0]!);
    expect(link.onVisible()).toBe("resync");
    expect(sockets).toHaveLength(1);
  });

  test("visible after a drop reconnects now and cancels the retry", () => {
    link.connect();
    open(sockets[0]!);
    drop(sockets[0]!);
    expect(timers).toHaveLength(1);
    expect(link.onVisible()).toBe("reconnect");
    expect(sockets).toHaveLength(2);
    expect(timers[0]!.cleared).toBe(true);
  });

  test("retries back off and reset on open", () => {
    link.connect();
    drop(sockets[0]!);
    timers[0]!.fn();
    drop(sockets[1]!);
    timers[1]!.fn();
    drop(sockets[2]!);
    timers[2]!.fn();
    drop(sockets[3]!);
    expect(timers.map((t) => t.ms)).toEqual([RETRY_START_MS, 2000, 4000, RETRY_MAX_MS]);
    timers[3]!.fn();
    open(sockets[4]!);
    drop(sockets[4]!);
    expect(timers[4]!.ms).toBe(RETRY_START_MS);
  });

  test("events and send go through the current socket", () => {
    link.connect();
    open(sockets[0]!);
    sockets[0]!.handlers.message("hi");
    link.send("ping");
    drop(sockets[0]!);
    expect(events).toEqual(["open", "msg:hi", "disconnected"]);
    expect(sockets[0]!.sent).toEqual(["ping"]);
    link.send("lost"); // no open socket: dropped silently
    expect(sockets[0]!.sent).toEqual(["ping"]);
  });
});
