/**
 * XUI-31: live data is drawn at most once per `LIVE_INTERVAL_MS`, on an animation frame, however
 * fast the frames arrive. The first call after a quiet spell draws on the next frame; calls made
 * while a draw is waiting fold into it. No `~` import, so `node --test` loads it as is.
 */
export const LIVE_INTERVAL_MS = 100;

export interface FrameClock {
  now: () => number;
  /** Runs `fn` after `ms`; returns the cancel. */
  later: (fn: () => void, ms: number) => () => void;
  /** Runs `fn` before the next paint; returns the cancel. */
  frame: (fn: () => void) => () => void;
}

const browserClock: FrameClock = {
  now: () => performance.now(),
  later: (fn, ms) => {
    const id = setTimeout(fn, ms);
    return () => clearTimeout(id);
  },
  frame: (fn) => {
    const id = requestAnimationFrame(fn);
    return () => cancelAnimationFrame(id);
  },
};

export function createFrameThrottle(flush: () => void, clock: FrameClock = browserClock) {
  let cancelWait: (() => void) | null = null;
  let waiting = false;
  let last = Number.NEGATIVE_INFINITY;

  function cancel() {
    cancelWait?.();
    cancelWait = null;
    waiting = false;
  }

  function run() {
    cancelWait = null;
    waiting = false;
    last = clock.now();
    flush();
  }

  function schedule() {
    if (waiting) return;
    waiting = true;
    const wait = last + LIVE_INTERVAL_MS - clock.now();
    if (wait <= 0) cancelWait = clock.frame(run);
    else
      cancelWait = clock.later(() => {
        cancelWait = clock.frame(run);
      }, wait);
  }

  /** Draws at once: for a change the member made (market, grouping), not a stream frame. */
  function flushNow() {
    cancel();
    run();
  }

  return { schedule, flushNow, cancel };
}
