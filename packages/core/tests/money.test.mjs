// TS money helpers against the Rust `oxb_kernel_money` vectors (EXC-10, EXC-11, EXC-12).
// Run: pnpm --filter @repo/core test   (node:test, TypeScript stripped by Node 24)
import assert from 'node:assert/strict';
import { test } from 'node:test';

import {
  MONEY_MAX_SCALE,
  Rounding,
  formatMinor,
  fromDisplay,
  isOnTick,
  parseMinor,
  toDisplay,
} from '../src/lib/money.ts';

const I128_MAX = 2n ** 127n - 1n;
const I128_MIN = -(2n ** 127n);

test('display shapes match the Rust vectors', () => {
  assert.equal(toDisplay(1_500_000n, 6), '1.500000');
  assert.equal(toDisplay(1n, 6), '0.000001');
  assert.equal(toDisplay(-1n, 6), '-0.000001');
  assert.equal(toDisplay(42n, 0), '42');
  assert.equal(toDisplay(0n, 18), '0.000000000000000000');
  assert.equal(toDisplay(10n ** 18n, 18), '1.000000000000000000');
});

test('display round-trips at every scale for edge amounts', () => {
  const samples = [
    0n,
    1n,
    -1n,
    9n,
    10n,
    999_999n,
    1_500_000n,
    -1_500_000n,
    I128_MAX,
    I128_MIN,
    10n ** 30n,
    -(10n ** 30n) - 7n,
  ];
  for (let scale = 0; scale <= MONEY_MAX_SCALE; scale++) {
    for (const m of samples) {
      assert.equal(fromDisplay(toDisplay(m, scale), scale), m, `scale ${scale} minor ${m}`);
    }
  }
});

test('JSON minor units are exact strings', () => {
  assert.equal(formatMinor(I128_MAX), I128_MAX.toString());
  assert.equal(parseMinor(formatMinor(I128_MIN)), I128_MIN);
  assert.equal(parseMinor('-1500000'), -1_500_000n);
  for (const bad of ['', '-', '1.5', '1e3', '+1', ' 1', '0x10']) {
    assert.throws(() => parseMinor(bad), SyntaxError, bad);
  }
});

test('from display refuses bad text and extra precision', () => {
  for (const bad of ['', '.', '1.', '.5', '-', '+1', '1e3', '1,5', '--1', '1.2.3', '0x10']) {
    assert.throws(() => fromDisplay(bad, 6), SyntaxError, bad);
  }
  assert.throws(() => fromDisplay('0.0000001', 6), RangeError);
  // trailing zeros past the scale are not precision
  assert.equal(fromDisplay('1.50000000', 6), 1_500_000n);
  assert.equal(fromDisplay('1', 6), 1_000_000n);
  assert.equal(fromDisplay('-0', 6), 0n);
});

test('scale bounds', () => {
  assert.throws(() => toDisplay(1n, MONEY_MAX_SCALE + 1), RangeError);
  assert.throws(() => toDisplay(1n, -1), RangeError);
  assert.throws(() => toDisplay(1n, 1.5), RangeError);
  assert.throws(() => fromDisplay('1', MONEY_MAX_SCALE + 1), RangeError);
  assert.equal(toDisplay(1n, MONEY_MAX_SCALE).length, 2 + MONEY_MAX_SCALE);
});

test('rounding names the direction for positives and negatives', () => {
  assert.equal(Rounding.Up, 'up');
  assert.equal(Rounding.Down, 'down');
  // same vectors as the Rust from_major test at scale 6
  assert.equal(fromDisplay('0.0000011', 6, Rounding.Up), 2n);
  assert.equal(fromDisplay('0.0000011', 6, Rounding.Down), 1n);
  assert.equal(fromDisplay('-0.0000011', 6, Rounding.Down), -2n);
  assert.equal(fromDisplay('-0.0000011', 6, Rounding.Up), -1n);
  // an exact value is untouched whichever way
  assert.equal(fromDisplay('1.5', 6, Rounding.Up), 1_500_000n);
  assert.equal(fromDisplay('1.5', 6, Rounding.Down), 1_500_000n);
});

test('rounded value is never on the wrong side of the exact one', () => {
  for (const text of ['0.0000001', '0.9999999', '12.3456789', '-0.0000001', '-12.3456789']) {
    const up = fromDisplay(text, 6, Rounding.Up);
    const down = fromDisplay(text, 6, Rounding.Down);
    assert.equal(up - down, 1n, text);
  }
});

test('isOnTick', () => {
  assert.equal(isOnTick('100.25', '0.01'), true);
  assert.equal(isOnTick('100.255', '0.01'), false);
  assert.equal(isOnTick('0', '0.01'), false);
  assert.equal(isOnTick('-1', '0.01'), false);
  assert.equal(isOnTick('1', '0'), false);
  assert.equal(isOnTick('65000.10', '0.5'), false);
  assert.equal(isOnTick('65000.50', '0.5'), true);
});
