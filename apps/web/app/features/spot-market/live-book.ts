// XUI-8 / XUI-31: the live order book without Vue. Diffs apply to the book as they arrive (MKD-12);
// the screen hears about it through `draw`, which the caller throttles. A resync keeps the last
// book on screen until the new snapshot is in, so a gap or a reconnect never blanks the panel.
// No `~` import, so `node --test` loads it as is.
import { applyDiff, applySnapshot, emptyBook, type BookState } from './depth-sync.ts';
import type { DepthDiff, DepthSnapshot } from './spot-market-types.ts';

/** Diffs held while the snapshot loads; past this the snapshot is stale anyway and a resync starts (MKD-12). */
const MAX_BUFFER = 500;

export interface LiveBookState {
  book: BookState;
  /** A snapshot of the current market is in: the book can be drawn (it may be resyncing). */
  ready: boolean;
  /** The last snapshot read failed. */
  failed: boolean;
}

export interface LiveBookOptions {
  /** Reads the snapshot of the market that is current when it is called. */
  loadSnapshot: () => Promise<DepthSnapshot>;
  /** Something drawable changed. */
  draw: () => void;
}

export function createLiveBook({ loadSnapshot, draw }: LiveBookOptions) {
  const state: LiveBookState = { book: emptyBook(), ready: false, failed: false };
  let buffer: DepthDiff[] = [];
  let syncing = false;
  /** Bumped by `reset`: a snapshot of the previous market is dropped. */
  let market = 0;

  function hold(diff: DepthDiff) {
    buffer.push(diff);
    if (buffer.length > MAX_BUFFER) buffer = buffer.slice(-MAX_BUFFER);
  }

  async function resync(): Promise<void> {
    if (syncing) return;
    syncing = true;
    state.failed = false;
    buffer = [];
    draw();
    const mine = market;
    try {
      const snapshot = await loadSnapshot();
      if (mine !== market) return;
      const fresh = emptyBook();
      applySnapshot(fresh, snapshot);
      const pending = buffer;
      buffer = [];
      syncing = false;
      let gap = false;
      for (const diff of pending) {
        if (applyDiff(fresh, diff) === 'gap') {
          gap = true;
          break;
        }
      }
      state.book = fresh;
      state.ready = true;
      draw();
      if (gap) void resync();
    } catch {
      if (mine !== market) return;
      // The panel offers a retry and keeps what it had; the next gap or reconnect also resyncs.
      syncing = false;
      state.failed = true;
      draw();
    }
  }

  function onDiff(diff: DepthDiff) {
    if (syncing || !state.ready) {
      hold(diff);
      return;
    }
    const result = applyDiff(state.book, diff);
    if (result === 'gap') {
      void resync();
      hold(diff);
    } else if (result === 'applied') draw();
  }

  /** Another market: the old book is not shown for it. */
  function reset() {
    market += 1;
    syncing = false;
    buffer = [];
    state.book = emptyBook();
    state.ready = false;
    state.failed = false;
    return resync();
  }

  return { state, onDiff, resync, reset };
}
