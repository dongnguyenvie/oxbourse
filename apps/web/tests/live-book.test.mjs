// XUI-31 (OXB-15.49): the live order book is drawn through a throttle and a fixed ladder, so a
// requoting market never makes the panel jump or blink. Plain `node --test`; core must be built.
import assert from 'node:assert/strict';
import { test } from 'node:test';

const throttleModule = () => import('../app/shared/utils/frame-throttle.ts');
const liveBook = () => import('../app/features/spot-market/live-book.ts');
const ladder = () => import('../app/features/spot-market/book-ladder.ts');
const trades = () => import('../app/features/spot-market/trade-list.ts');

/** A clock the test advances by hand; a frame is 16 ms. */
function fakeClock() {
  let time = 0;
  let tasks = [];
  const add = (fn, ms) => {
    const task = { fn, at: time + ms };
    tasks.push(task);
    return () => {
      tasks = tasks.filter((t) => t !== task);
    };
  };
  return {
    now: () => time,
    later: add,
    frame: (fn) => add(fn, 16),
    advance(ms) {
      const end = time + ms;
      for (;;) {
        const due = tasks.filter((t) => t.at <= end).sort((a, b) => a.at - b.at)[0];
        if (!due) break;
        tasks = tasks.filter((t) => t !== due);
        time = due.at;
        due.fn();
      }
      time = end;
    },
  };
}

const diff = (u, b = [], a = []) => ({ U: u, u, b, a });
const settle = () => new Promise((resolve) => setImmediate(resolve));
const scale = { tickSize: '0.01', lotSize: '0.001' };

test('a burst of diffs draws at most ten times a second (XUI-31)', async () => {
  const { createFrameThrottle } = await throttleModule();
  const { createLiveBook } = await liveBook();
  const clock = fakeClock();
  let draws = 0;
  let shown = 0n;
  const throttle = createFrameThrottle(() => {
    draws += 1;
    shown = live.state.book.bids.get(100n) ?? 0n;
  }, clock);
  const live = createLiveBook({
    loadSnapshot: async () => ({ lastUpdateId: 0, bids: [['100', '1']], asks: [] }),
    draw: throttle.schedule,
  });
  await live.reset();
  clock.advance(200);
  draws = 0;
  // 200 diffs over one second.
  for (let u = 1; u <= 200; u += 1) {
    live.onDiff(diff(u, [['100', String(u)]]));
    clock.advance(5);
  }
  assert.ok(draws <= 10, `${draws} draws`);
  assert.ok(draws >= 7, `${draws} draws`);
  clock.advance(200);
  assert.equal(shown, 200n, 'the last diff is drawn');
});

test('the throttle draws the first change on the next frame and cancels cleanly', async () => {
  const { createFrameThrottle } = await throttleModule();
  const clock = fakeClock();
  let draws = 0;
  const throttle = createFrameThrottle(() => (draws += 1), clock);
  throttle.schedule();
  throttle.schedule();
  clock.advance(16);
  assert.equal(draws, 1);
  throttle.schedule();
  throttle.cancel();
  clock.advance(500);
  assert.equal(draws, 1);
  throttle.flushNow();
  assert.equal(draws, 2);
});

test('a gap keeps the old book on screen until the new snapshot is in (XUI-8)', async () => {
  const { createLiveBook } = await liveBook();
  let answer;
  const live = createLiveBook({
    loadSnapshot: () => new Promise((resolve) => (answer = resolve)),
    draw: () => {},
  });
  void live.reset();
  assert.equal(live.state.ready, false);
  answer({ lastUpdateId: 5, bids: [['100', '1']], asks: [['101', '1']] });
  await settle();
  assert.equal(live.state.ready, true);
  live.onDiff(diff(9, [['99', '4']])); // 6..8 are missing
  assert.equal(live.state.ready, true);
  assert.equal(live.state.book.bids.get(100n), 1n);
  live.onDiff(diff(10, [['98', '2']]));
  answer({ lastUpdateId: 8, bids: [['100', '3']], asks: [] });
  await settle();
  assert.deepEqual(
    [...live.state.book.bids],
    [
      [100n, 3n],
      [99n, 4n],
      [98n, 2n],
    ],
    'the diffs held during the resync are applied',
  );
});

test('a failed resync keeps the book and says so; another market starts empty', async () => {
  const { createLiveBook } = await liveBook();
  let fail = false;
  const live = createLiveBook({
    loadSnapshot: async () => {
      if (fail) throw new Error('offline');
      return { lastUpdateId: 1, bids: [['100', '1']], asks: [] };
    },
    draw: () => {},
  });
  await live.reset();
  fail = true;
  await live.resync();
  assert.deepEqual([live.state.ready, live.state.failed, live.state.book.bids.size], [true, true, 1]);
  const next = live.reset();
  assert.deepEqual([live.state.ready, live.state.book.bids.size], [false, 0]);
  await next;
});

test('each side always has the same number of rows, padded away from the spread (XUI-31)', async () => {
  const { createLadderBuilder, emptyLadder, BOOK_ROWS } = await ladder();
  const builder = createLadderBuilder();
  const levels = (n, from, step) => Array.from({ length: n }, (_, i) => [BigInt(from + i * step), 1000n]);
  for (const n of [0, 1, 5, BOOK_ROWS, BOOK_ROWS + 8]) {
    const view = builder.build(levels(n, 10000, -1), levels(n, 10001, 1), scale, 0);
    assert.equal(view.asks.length, BOOK_ROWS, `asks with ${n}`);
    assert.equal(view.bids.length, BOOK_ROWS, `bids with ${n}`);
    assert.equal(new Set(view.asks.map((s) => s.key)).size, BOOK_ROWS, 'keys are unique');
  }
  const view = builder.build(levels(2, 10000, -1), levels(2, 10001, 1), scale, 0);
  assert.deepEqual(
    view.asks.slice(-3).map((s) => s.row?.price ?? null),
    [null, '100.02', '100.01'],
    'the best ask sits just above the spread',
  );
  assert.deepEqual(
    view.bids.slice(0, 3).map((s) => s.row?.price ?? null),
    ['100.00', '99.99', null],
  );
  assert.equal(view.bids[0].key, '100.00', 'a level is keyed by its price');
  assert.equal(emptyLadder().bids.length, BOOK_ROWS);
});

test('numbers keep the market decimals', async () => {
  const { createLadderBuilder } = await ladder();
  const [best] = createLadderBuilder().build([[10000n, 2000n]], [], scale, 0).bids;
  assert.deepEqual([best.row.price, best.row.qty, best.row.total], ['100.00', '2.000', '2.000']);
});

test('only a new or resized level is highlighted, and only for a moment', async () => {
  const { createLadderBuilder, FLASH_MS } = await ladder();
  const builder = createLadderBuilder();
  const flashes = (view) => view.bids.flatMap((s) => (s.row ? [s.row.flash > 0] : []));
  const book = [
    [100n, 1n],
    [99n, 1n],
  ];
  assert.deepEqual(flashes(builder.build(book, [], scale, 0)), [false, false], 'not on the first draw');
  const changed = builder.build(
    [
      [100n, 1n],
      [99n, 2n],
    ],
    [],
    scale,
    10,
  );
  assert.deepEqual(flashes(changed), [false, true]);
  const later = builder.build(
    [
      [100n, 1n],
      [99n, 2n],
    ],
    [],
    scale,
    110,
  );
  assert.equal(later.bids[1].row.flash, changed.bids[1].row.flash, 'the highlight is not restarted');
  assert.deepEqual(
    flashes(
      builder.build(
        [
          [100n, 1n],
          [99n, 2n],
        ],
        [],
        scale,
        10 + FLASH_MS,
      ),
    ),
    [false, false],
  );
  builder.reset();
  assert.deepEqual(flashes(builder.build(book, [], scale, 2000)), [false, false]);
});

test('the depth scale holds still while the book stays near it', async () => {
  const { createLadderBuilder, nextDepthScale } = await ladder();
  assert.equal(nextDepthScale(0n, 100n), 125n);
  assert.equal(nextDepthScale(125n, 125n), 125n);
  assert.equal(nextDepthScale(125n, 50n), 125n);
  assert.equal(nextDepthScale(125n, 49n), 61n);
  assert.equal(nextDepthScale(125n, 126n), 157n);
  const builder = createLadderBuilder();
  const bar = (qty) => builder.build([[100n, 80n]], [[101n, qty]], scale, 0).bids[0].row.depth;
  assert.equal(bar(100n), 0.64);
  assert.equal(bar(90n), 0.64, 'a change elsewhere does not move this bar');
  assert.equal(bar(120n), 0.64);
});

test('recent trades keep the newest first without doubles', async () => {
  const { mergeTrades, MAX_TRADES } = await trades();
  const t = (id) => ({ id, price: '1', qty: '1', takerSide: 'buy' });
  assert.deepEqual(
    mergeTrades([t(2), t(1)], [t(2), t(3), t(4)]).map((x) => x.id),
    [4, 3, 2, 1],
  );
  // a snapshot that answers after a live trade goes under it
  assert.deepEqual(
    mergeTrades([t(3)], [t(1), t(2), t(3)]).map((x) => x.id),
    [3, 2, 1],
  );
  const many = Array.from({ length: MAX_TRADES + 5 }, (_, i) => t(i));
  assert.equal(mergeTrades([], many).length, MAX_TRADES);
});
