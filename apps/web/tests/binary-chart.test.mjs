// OXB-15.54: the binary chart is zoomed to the round length (XUI-3).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { barsFromLast, recentView } from '../app/features/chart/chart-zoom.ts';

const read = (path) => readFileSync(new URL(`../app/${path}`, import.meta.url), 'utf8');

test('a phone shows 40 wide candles, a desktop up to 60', () => {
  const phone = recentView(290);
  assert.equal(phone.rightOffset, 6);
  assert.equal(phone.barSpacing, 290 / 46);
  assert.equal(recentView(1200).barSpacing, 1200 / 66);
});

test('a time line sits on the open edge of its candle, also past the newest one', () => {
  assert.equal(barsFromLast(1000, 1000, 15), -0.5);
  assert.equal(barsFromLast(1060, 1000, 15), 3.5);
});

test('the binary screen asks for 15s candles on 1m rounds and 1m candles on 5m rounds', () => {
  const view = read('views/app/trade/binary/[symbol]/view.vue');
  assert.match(view, /length\.value === 1 \? '15s' : '1m'/);
  assert.match(view, /\brecent\b/);
});
